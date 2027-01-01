# OmmaScore specification

OmmaScore is an open standard for a checking score: tools write one record per check, and anyone can compute from those
records the same health number, coverage and accept or reject verdict. This page is the whole rule set, in no
programming language. The Rust crate in this repository is one implementation of it.

Version: `check-result/1` and `check-result/2` records, `verdict-report/1` reports, policies `strict@2`, `strict@1` and `standard@1`. Where this page
and a [golden case](../golden/README.md) disagree, it is a bug: report it.

## Terms

- **Subject**: the one thing that is judged (a repository, a scan, a service).
- **Record**: one result of one check on one subject.
- **Health**: 0 to 100, "how well is this held", or unknown.
- **Coverage**: 0 to 100, the share of the weight that was really checked, or unknown.
- **Verdict**: accept or reject under a named policy. A third answer, **undecidable**, means the input was refused:
  there is no health, no coverage and no verdict.

Unknown is never written as 0 or 100, and undecidable is never an accept.

## The record: `check-result/1`

A record is a JSON object. A set of records is usually written as JSON Lines: one record per line, blank lines
ignored. The machine-readable form of this section is
[check-result-1.schema.json](../schema/check-result-1.schema.json).

| Field | Required | Meaning |
| --- | --- | --- |
| `subject` | yes | what was checked; text with at least one character that is not white space |
| `check` | yes | the check id; same rule |
| `outcome` | yes | what happened, see below |
| `weight` | yes | integer 0 to 100: how much the check counts, pass or fail |
| `confidence` | yes | integer 0 to 100: how sure the checker is of the outcome |
| `checker` | no | the tool and version that ran the check |
| `evidence` | no | why, in one line |
| `part` | no | the piece of the subject: `kind` (`component`, `package`, `directory`, `service`, `dependency`, `file`), `id`, optional `parent` |
| `suppression` | no | a decision to look away, see [Suppressions](#suppressions) |

A new field therefore needs a new schema id ([decision 0007](decisions/0007-record-versioning.md)).
An optional field may be left out or be `null`. An unknown key is refused, in the record, in `part` and in
`suppression`. A producer never writes a key twice; a reader may refuse one that is (the Rust crate does).
`severity` is the old name of `weight`: a reader accepts it instead of `weight` (never beside it) for one minor
release, and a writer writes `weight`.

| `outcome` | Meaning | In health | In coverage |
| --- | --- | --- | --- |
| `pass` | a required check ran and found no problem | yes, full credit | checked |
| `good` | an optional good practice was found | yes, full credit | checked |
| `warn` | a minor or advisory problem | yes, `warn_credit` | checked |
| `fail` | a problem was found | yes, no credit | checked |
| `unknown` | the check ran but could not decide | no | not checked |
| `error` | the checker itself broke (crash, timeout) | no | not checked |
| `info` | an observation with no judgment | no | no |
| `n-a` | the check does not apply | no | no |

A severity label exists only for `fail` and `warn`, and is read from `weight`: 0 info, 1 to 39 low, 40 to 69 medium,
70 to 89 high, 90 to 100 critical.

## Version 2: `check-result/2`

A version 2 record is a version 1 record that says `"schema": "check-result/2"` and may hold more; its schema is
[check-result-2.schema.json](../schema/check-result-2.schema.json).

| Field | Required | Meaning |
| --- | --- | --- |
| `schema` | yes | `check-result/2`; a record without it is `check-result/1` |
| `finding` | no | which finding of the check this is: text with at least one character that is not white space, stable when lines move; part of the identity in [`diff`](#comparing-two-runs-diff-report1) |
| `location` | no | where in the part, such as `path:line`; not part of the identity, so write the part as the file |
| `fix` | no | how to fix it |
| `url` | no | the page of the rule or of the finding |

It also allows one more kind of `suppression.where`: `flag:<name>`, a skip given to one run by a command flag.

- A reader of version 2 accepts both versions, also mixed in one set. A record without `schema` that holds `finding`,
  `location`, `fix`, `url` or a `flag:` skip is refused, as is any other `schema`.
- A reader of version 1 refuses a version 2 record for its unknown key, so the set is undecidable: nothing is dropped
  unseen. Release readers before producers.
- A producer writes version 1 unless it needs a new field. The new fields change no number: health, coverage and the
  verdict are the same as without them.
- A report holds a record as it was read, its version 2 fields included, so a consumer that validates a
  `verdict-report/1` or `diff-report/1` against an older copy of the schema refuses a report of version 2 records.

## Producers: weight and confidence

This section is guidance; a reader accepts any value from 0 to 100. Both numbers are **judgments** of whoever writes
the checker, not measurements. `confidence = 70` does not mean that 7 of 10 such findings are real: nothing was counted
unless the checker's author counted it. Give the same kind of finding the same numbers, and write down why.

`weight` answers "how much does it matter if this check fails?". A passing check carries the weight its failure would
have, so passes and fails of one check count the same.

| `weight` | Band | Anchor |
| --- | --- | --- |
| 0 | info | worth knowing, decides nothing |
| 1 to 39 | low | style or convention; nobody is hurt if it ships |
| 40 to 69 | medium | a defect or a gap that costs time or quality and should be fixed |
| 70 to 89 | high | likely to break a build, a release or users; fix before shipping |
| 90 to 100 | critical | a leaked secret, an exploitable hole, lost data; one is enough to stop |

`confidence` answers "how sure is this outcome, pass or fail?".

| `confidence` | Anchor |
| --- | --- |
| 90 to 100 | the fact was observed: a test ran and failed, a file is missing, a compiler refused |
| 70 to 89 | a precise rule that is rarely wrong; `strict` counts it as sure enough to cap health |
| 40 to 69 | a heuristic with known false results; a person should look |
| 0 to 39 | a guess or a hint |

Check both directions: a pass from a heuristic that can miss things is not confidence 100. A checker that could not
decide writes `unknown`, not a `pass` or `fail` with low confidence.

## Before judging

The whole set is refused (undecidable) when any of these holds:

- a line is not a valid record;
- the records name more than one `subject` (compared as written; suppressed and uncounted records included);
- the day of judging, `today`, or a record's `suppression.added` or `suppression.until`, is not a real calendar date
  written `YYYY-MM-DD`;
- `suppression.where` is not `file:<path>`, `inline:<path:line>` or `baseline:<file>` (or, in a version 2 record,
  `flag:<name>`) with something after the colon;
- the policy is unknown or invalid.

`today` is an input, so the same records and the same day always give the same answer.

## Suppressions

`suppression` holds `who`, `why`, `added`, `until`, `where` and `state` (`active`, `expired`, `unused`, `no-reason`),
all optional. A suppression is **active** on `today` only when all of these hold:

1. `why` has at least one character that is not white space;
2. `state` is absent or `active` (any other state ends it; `active` never overrides the dates);
3. `added` is present and `today` is not before it;
4. `today` is not after the last day, which is the earlier of `until` (when present) and `added` plus 90 days.

A policy may shorten the 90 days by severity, so that a serious finding has to be looked at again sooner:

```text
[score.suppression_days]   # optional; every key is optional, a whole number 0 to 90
critical = 14              # weight 90 to 100
high = 14                  # weight 70 to 89
medium = 30                # weight 40 to 69
low = 90                   # weight 1 to 39
info = 90                  # weight 0
```

The number for the band of the record's `weight` takes the place of 90 in rule 4, whatever the outcome; a level left
out keeps 90. A number above 90 or an unknown key makes the policy invalid. The table sits under `[score]` because it
decides what enters health, so it applies to the parts and to `diff` too. A suppression past it counts as expired. It
only tightens. A lifetime longer than the default's, or none where `strict@2` sets one, makes the policy looser than
default.

A record with an active suppression is left out of health and coverage and cannot fail `no_fail_at`, `min_health` or
`min_coverage`. With any other suppression the record counts as its outcome.

Because that raises health, a report also counts what is left out (the counter-metric): `suppressed_count`, the number
of records with an active suppression, and `suppressed_weight_share`, the share of the weight of **all** records,
suppressed or not, that is suppressed:

```text
m      = max(weight, 1) * 100 for a counted or an unchecked record, 0 for info and n-a
suppressed_weight_share = round(100 * sum(m of suppressed records) / sum(m of all records))
```

A suppressed record weighs at confidence 100, whatever it claims: a finding nobody judges must not shrink by calling
itself unsure. The other records weigh as in health. It is an integer from 0 to 100, rounded half up, and 0 when the
sum is 0. Both fields are always written; a report of 0.3.0 has neither, and the schema accepts it.

## Health and coverage

Take the records without an active suppression. For each **counted** record (`pass`, `good`, `warn`, `fail`):

```text
w      = max(weight, 1) * confidence      (confidence is 100 when confidence_weighting is false)
credit = 1000 for pass and good, round(1000 * warn_credit) for warn, 0 for fail
health = round(100 * sum(w * credit) / sum(w * 1000))
```

For each **unchecked** record (`unknown`, `error`), whatever its confidence:

```text
u        = max(weight, 1) * 100
coverage = round(100 * sum(w) / (sum(w) + sum(u)))
```

All arithmetic is on integers and `round` is half up, so every machine gets the same number. Health is unknown when
`sum(w)` is 0 (no counted record, or only records of confidence 0). Coverage is unknown when `sum(w) + sum(u)` is 0.
Coverage under 50 is marked **partial**.

**Certainty.** Health and coverage can be 100 while every outcome is a guess, so a report also says how sure the
checkers were. Over the same counted records without an active suppression:

```text
certainty = round(100 * sum(max(weight, 1) * confidence) / sum(max(weight, 1) * 100))
```

It is the weighted mean `confidence`. It always reads `confidence`, also when `confidence_weighting` is false. It is
unknown (`null`) when there is no counted record. It is not coverage: coverage is the share of the weight that was
checked at all, certainty is how sure the checkers were about what they did check. Like health it is a mean, so many
sure records can hide a few unsure ones.

**Critical cap.** When the policy has `critical_cap`, and at least one counted `fail` has `weight >= min_severity` and
`confidence >= min_confidence`, and health is above `health_max`, health becomes `health_max`. The number before the
cap is reported as uncapped health.

### Example

```json
{
  "name": "three passes of weight 60 and one fail of weight 40",
  "policy": "strict@1",
  "today": "2026-12-06",
  "results": [
    { "subject": "repo:x", "check": "a", "outcome": "pass", "weight": 60, "confidence": 100 },
    { "subject": "repo:x", "check": "b", "outcome": "pass", "weight": 60, "confidence": 100 },
    { "subject": "repo:x", "check": "c", "outcome": "pass", "weight": 60, "confidence": 100 },
    { "subject": "repo:x", "check": "d", "outcome": "fail", "weight": 40, "confidence": 100 }
  ],
  "expect": {
    "health": 82, "uncapped": 82, "coverage": 100, "capped": false, "accept": false,
    "failed_rules": ["no_fail_at", "min_health"]
  }
}
```

The three passes give 18000, the fail adds 4000 to the total: 18000 / 22000 = 81.8, so health is 82.

## Health per area

One number can hide a weak area behind a strong one. A policy may say which **area** (a free name such as `security`,
`tests` or `style`) each record belongs to, in an optional `[areas]` table:

```text
[areas.checks]             # optional; check id, matched as written
"leaked-key" = "security"
[areas.checkers]           # optional; checker name, compared without a trailing version
"linter" = "style"
```

A record whose `check` is named is in that area; else one whose `checker` is named is in that one; else it is given no
area. Nothing is inferred from a name, a `part` or an outcome: `part` says where in the subject a record is, not what
it is about. A blank key or area, or two checker keys that name one checker, make the file invalid. The built-in
policies have no `[areas]`. The table changes no number of the whole set, no rule and no verdict, so it never makes a
policy looser than default, and it is not listed in the `changes` of a file that extends another
([decision 0008](decisions/0008-areas-in-policy.md)).

With a non-empty table the report has `areas`, one entry per area in the order of first appearance:

- `area`: the name, or `null` for the records given no area;
- `health`, `coverage` and `partial`: computed from the area's records as the whole set's are, with the same `[score]`
  table (weights, suppressions and critical cap included);
- `records`: how many records are in the area, counted or not. Every record is in exactly one entry.

`weakest_area` names the area held worst. Ranked are the named areas with a known health or coverage: unknown health
first, as unknown is never green, then the lowest health, then the lowest coverage, then the first to appear. An area
with nothing to weigh (only `info`, `n-a` or suppressed records) and the records given no area are not ranked. With
nothing to rank `weakest_area` is left out, and without `[areas]` both keys are. A command that prints text names the
weakest area.

## Policies

A policy is a TOML file with a name, a version, a `[score]` table (how health is computed), an `[accept]` table
(rules that must all hold) and, optionally, [`[areas]`](#health-per-area). A policy is named `name@version`; a published version never changes. A verdict records the
name, the version and the SHA-256 of the file text, so an old result can be judged again and compared. An unknown key,
a `warn_credit` outside 0 to 1 or a threshold above 100 makes the file invalid.

| Rule | Does not hold when |
| --- | --- |
| `no_fail_at` | a `fail` without an active suppression has `weight >= min_severity` and `confidence >= min_confidence`; no table, no rule |
| `min_health` | health is known and below the number (unknown health is left to `unknown_health`) |
| `min_coverage` | coverage is below the number; unknown coverage counts as 0 |
| `required_members` | `all-ran` and some record has outcome `error`, suppressed or not (`any` ignores errors); or, under either, a required checker or check is missing |
| `suppressions` | `unexpired` and a `fail` or `warn` record has a suppression that is not active; `ignore` never fails. The `detail` is `V valid, B expired or without a reason`, followed when some of the `B` have a reason but no `added` by `; N of them without an added date, so it cannot hold` |
| `unknown_health` | `reject` and health is unknown; `accept` never fails |

One more rule is optional: `max_suppressed_share = N` in `[accept]` (0 to 100; a larger number makes the file invalid).
It is set by `strict@2` and absent from `strict@1` and `standard@1`; a policy without it has no such rule. When set, a rule `max_suppressed_share` is added at the end of `rules`; it does not hold when
`suppressed_weight_share > N`, and its records in `failed` are those with an active suppression.

Another optional rule is `min_checker_health = N` in `[accept]` (0 to 100; a larger number makes the file invalid),
against dilution: hundreds of easy passes of one checker can lift the pooled health over `min_health` and hide the
findings of another. Records are grouped by `checker`, compared without a trailing version (as below); the records that
name none are one group. Each group's health is computed as the whole set's is, with the same `[score]` table (critical
cap and suppressions included). A group is below the floor when it has a counted `fail` (no active suppression) and its
health is below `N`, or when it has an `unknown` or `error` without an active suppression and no counted record at all:
that checker checked nothing, and its passing neighbours say nothing about it. Warnings and info alone never put a group
below the floor. So one `fail` of a checker that writes only findings is below the floor, however small its weight;
[decision 0006](decisions/0006-strict-2.md#the-floor-per-checker) says why and how to skip it. It follows `max_suppressed_share` in `rules`, its `detail` is
`K checker(s) below health N`, followed when `K > 0` by `: name health, ...` in the order the checkers first appear
(`(no checker)` for the unnamed group; `unknown` for a health that is unknown), and its records in `failed` are the
`fail`, `warn`, `unknown` and `error` records without an active suppression of those groups. Without it there is no such rule. There is no weight cap, see
[decision 0004](decisions/0004-checker-floor-not-weight-cap.md).

Another optional rule is `min_certainty = N` in `[accept]` (0 to 100; a larger number makes the file invalid): the
`certainty` of the set must reach `N`, and so must that of each checker's own records, grouped as for the floor, with
their warnings left out: sure passes of one tool do not carry an unsure one, and an unsure warning alone does not
reject. Unknown certainty is left to the other rules, as unknown health is by `min_health`. It follows
`min_checker_health` in `rules`; its `detail` is `certainty C >= N`, followed when `K > 0` checkers are below by
`; K checker(s) below: name certainty, ...`, or `certainty unknown, see unknown_health`, and its records in `failed` are the counted records without an active
suppression whose `confidence` is below `N`. Without it there is no such rule.

**Weights.** A producer sets `weight`, but only the consumer knows what matters to it. A policy may replace weights:

```text
[score.weights.checks]     # optional; check id, matched as written
"secrets" = 100
[score.weights.checkers]   # optional; checker name, compared without a trailing version
"linter" = 10
```

A record whose `check` is named takes that weight; else one whose `checker` is named takes that one; else it keeps the
producer's. The replaced weight is used everywhere a weight is read: health, coverage, the suppressed share, the
critical cap, `no_fail_at`, the suppression lifetime and the minimal fix. The records in a report stay as they were
produced, and the report lists what was changed in `replaced_weights` (`check`, `checker`, `from`, `to`; each once, in
input order; absent when nothing changed). A weight is 0 to 100; a blank key, or two checker keys that name one checker,
make the file invalid. A lower weight can hide a finding and a higher one on a passing check can dilute another, and a
policy cannot know which without the records, so **any** non-empty table makes the policy looser than default.

A checker that was dropped sends no record at all, so `[accept]` can name what must be there, in two optional lists,
both empty when left out:

- `required_checkers`: checker names, matched against a record's `checker`. Both are compared without a trailing
  version (the last space-separated word, when it starts with a digit after any `v`): `tool`, `tool 1.2.0` and
  `tool v2` are one checker.
- `required_checks`: check ids, matched against a record's `check` as written.

An entry is satisfied when at least one record of it has a counted outcome (`pass`, `good`, `warn`, `fail`); a record
under an active suppression still ran. With only `info`, `n-a`, `unknown` or `error` records, or none, it is missing.
The `detail` of `required_members` then ends in `; missing required: checker X, check Y` (policy order, checkers
first). Adding to the lists never makes a policy looser than default.

The verdict is **accept** when every rule holds, otherwise **reject**. `strict@2` is the default: an implementation
that is told no policy uses it. A policy is **looser than default** when it can accept, or score higher, what
`strict@2` would not (a rule off, lower or more forgiving, more credit for a warn, no confidence weighting, a weaker
critical cap, a suppression that holds longer, any replaced weight), and its verdict says so. `strict@1`, which was the
default before, is therefore looser than default: it lacks the three optional rules and holds a suppression for 90 days
at every severity. `required_checkers` and `required_checks` are never looser, as no built-in policy sets them.

A verdict made with a policy that names nothing in either list says so: its line holds `no required checks listed`, so
do its text forms, and the report has `required_listed: false`. The statement changes no rule and no verdict.

Each accept rule, with why it is there, an example that passes and one that fails and how to change it, is in
[the rule entries](../crates/core/rules.md); `ommascore explain-rule <id>` prints one.

### A policy that extends a built-in one

A policy file may change single values of a built-in policy instead of copying it:

```text
name = "project"
version = 1
extends = "strict@2"

[accept]
min_certainty = 50
required_checkers = ["ruff", "gitleaks"]

[score]
suppression_days = { high = 14 }
```

- `extends` names a built-in policy, never a file. The file needs its own `name` and `version`; everything else is
  optional and takes the base's value. Unknown keys and values out of range are refused as in any policy.
- Tables are merged key by key, at any depth (`suppression_days = { high = 14 }` keeps the other levels); any other
  value, a list included, replaces the base's. A key cannot be removed: an optional rule of the base is turned off in
  practice with `max_suppressed_share = 100`, `min_checker_health = 0` or `min_certainty = 0`.
- The `hash` is the SHA-256 of the base's text followed by the file's, so it covers both. The base's version never
  changes; a changed file is a changed hash.
- The report's `policy` gains `base` and `changes`: each key of `[score]` and `[accept]` whose value differs from the
  base, in key order, with `key` (`accept.min_certainty`), `from` (`null` when the base does not set it), `to` and
  `looser`, which says whether that change **by itself** is looser than the base. Both are left out when empty.
- `looser_than_default` is unchanged: the merged policy is compared with `strict@2`.

### `strict@2`

The default. It is `strict@1` with three optional rules on and suppressions that end sooner for heavier findings. The
numbers are **judgments, not measurements** ([decision 0006](decisions/0006-strict-2.md)). It cannot know which checkers
a project must run: **set `required_checkers` (or `required_checks`) in a policy file of your own**, else a checker that
is removed goes unnoticed by a single verdict. The SHA-256 of this text, with a final newline, is the `policy.hash` of
[`golden/report/06-strict-2.json`](../golden/report/06-strict-2.json):

```toml
# strict@2: the default when no policy is named (the strictest policy is the default).
name = "strict"
version = 2

[score]                       # how health is computed
warn_credit = 0.5
confidence_weighting = true
critical_cap = { health_max = 49, min_severity = 90, min_confidence = 70 }
# The longest a suppression holds, by severity: the more it hides, the sooner a person looks again.
suppression_days = { critical = 7, high = 30, medium = 60, low = 90, info = 90 }

[accept]                      # every rule must hold for accept
no_fail_at = { min_severity = 40, min_confidence = 0 }    # no active fail from medium up, however sure
min_health = 90               # the "good" band
min_coverage = 80             # percent of the weight that was really checked
required_members = "all-ran"  # a checker that did not run (error) rejects: fail closed
suppressions = "unexpired"    # an expired or reasonless suppression counts as an active fail
unknown_health = "reject"     # no counted result: no evidence, so no accept
max_suppressed_share = 10     # suppressions cannot move more than the 10 points min_health allows
min_checker_health = 90       # each checker by itself is in the "good" band
min_certainty = 70            # the weighted mean confidence is "sure", as the critical cap asks
```

### `strict@1`

The default until `strict@2`; now opt-in and looser than default. Its text never changes, so its first line still
calls it the default. SHA-256 `fb43f2247082e8f7b38a05d21bf2bf088e1d51f07eddc8f2ec4559da13a0adf5` of this text, with a
final newline:

```toml
# strict@1: the default when no policy is named (the strictest policy is the default).
name = "strict"
version = 1

[score]                       # how health is computed (same in every built-in policy)
warn_credit = 0.5
confidence_weighting = true
critical_cap = { health_max = 49, min_severity = 90, min_confidence = 70 }

[accept]                      # every rule must hold for accept
no_fail_at = { min_severity = 40, min_confidence = 0 }    # no active fail from medium up, however sure
min_health = 90               # the "good" band
min_coverage = 80             # percent of the weight that was really checked
required_members = "all-ran"  # a checker that did not run (error) rejects: fail closed
suppressions = "unexpired"    # an expired or reasonless suppression counts as an active fail
unknown_health = "reject"     # no counted result: no evidence, so no accept
```

### `standard@1`

Opt-in, looser than `strict@1` on three rules. SHA-256
`8a88a048cb65962a6741b25ffa9738fe15095cc2d763ccda819fa49ebe2148e9`:

```toml
# standard@1: opt-in. A first scan of an old repo, a lab target. Looser than strict@1 on three rules.
name = "standard"
version = 1

[score]
warn_credit = 0.5
confidence_weighting = true
critical_cap = { health_max = 49, min_severity = 90, min_confidence = 70 }

[accept]
no_fail_at = { min_severity = 90, min_confidence = 70 }   # only a sure critical fail rejects
min_health = 50
min_coverage = 50
required_members = "all-ran"
suppressions = "unexpired"
unknown_health = "reject"
```

## The report: `verdict-report/1`

The verdict as data, described by [verdict-report-1.schema.json](../schema/verdict-report-1.schema.json): `schema`,
`verdict` (`accept` or `reject`), `subject` (`null` for an empty set), `today`, `policy` (`name`, `version`, `hash`,
`looser_than_default`), `health`, `health_uncapped`, `coverage`, `partial`, `certainty`, `cap` (`null`, or the rule, the number of
critical fails and `health_max`), `suppressed_count`, `suppressed_weight_share`, `required_listed` (whether the
policy names a check or checker that must run; absent in a report of 0.4.0 or older), `rules` (every rule in the order of
the table above, each with `ok` and a `detail` text for people) and `failed`.

`failed` lists the rules that did not hold, each with the records behind it, in input order:

| Rule | Records |
| --- | --- |
| `no_fail_at` | the fails that meet the bound |
| `min_health` | every `fail` and `warn` without an active suppression |
| `min_coverage` | every `unknown` and `error` without an active suppression |
| `required_members` | every `error`, and every record of a missing required checker or check (none when it sent nothing) |
| `suppressions` | every `fail` and `warn` whose suppression is not active |
| `unknown_health` | every record |
| `max_suppressed_share` | every record with an active suppression |
| `min_checker_health` | every `fail`, `warn`, `unknown` and `error` without an active suppression of the checkers below the floor |
| `min_certainty` | every counted record without an active suppression whose `confidence` is below the number |

A list may be empty when a rule fails for want of records. An undecidable set has no report.

A command that implements the verdict exits 0 for accept, 1 for reject and 2 for undecidable.

With a policy that has `[areas]` it also holds `areas` and, when an area can be ranked, `weakest_area`
([Health per area](#health-per-area)).

A report may also hold `parts`, only when asked for: health, coverage and `partial` of the records of each part (`kind`
and `id`, in the order they first appear; `null` for both for the records without a part). `parent` rolls nothing up
([decision 0005](decisions/0005-no-part-parent-rollup.md)), and the parts do not change the verdict.

## Minimal fix

For a rejected set an implementation may say which records to fix. Fixing a record means reading it as a `pass`
without a suppression, weight and confidence kept; only `fail`, `warn`, `unknown` and `error` records can be fixed.

1. A set that is accepted needs nothing: the fix is empty.
2. Fix every fixable record. If that is still rejected and the policy has `min_certainty`, take out of the fix the
   `warn`, `unknown`, `error` and actively suppressed `fail` records whose `confidence` is below it, as such a record
   turned into a `pass` lowers certainty. Take them out one at a time until the set is accepted, every `warn` first,
   then every `unknown`, then `error` and suppressed `fail` in the same group. Within each group, take the lowest
   `confidence` first and, for equal `confidence`, the later record first. If the set is never
   accepted (a required checker or check sent nothing, no records), there is no fix. Not every subset is tried.
3. Give records back one at a time, ordered by `impact` from the smallest, and of equal impact the later record first;
   a record stays given back when the set is still accepted. Repeat this step until a pass gives nothing back.
   Giving a record back can change certainty or the suppressed share and free an earlier record.

```text
impact = max(weight, 1) * c * (1000 - credit)
c      = confidence, or 100 for unknown and error and when confidence_weighting is false
credit = round(1000 * warn_credit) for a warn without an active suppression, else 0
```

No record of the result can be left out. When `min_health` is the only rule that fails it is also the smallest such
set; in general the smallest is not promised, as finding it is a search over every subset. The `explain` output of the
command appends this list to a reject; the report `verdict-report/1` does not hold it.

## Comparing two runs: `diff-report/1`

`diff` answers "did this run add anything bad?" about the records of an old and a new run of one subject, described by
[diff-report-1.schema.json](../schema/diff-report-1.schema.json). Two subjects, or a new run without any record, are
undecidable.

A finding is a `fail` or `warn`. Its identity is its `check`, its part (`kind` and `id`) and, when it has one, its
`finding` id (version 2); evidence and `location` are not part of it, as line numbers move. Two records with different
`finding` ids are two findings, so one fixed and another added is seen; a record without an id can be any finding of its
check and part, so a version 1 baseline still compares. Old findings under an active suppression are set aside. Each new
finding takes at most one old finding, the unsuppressed new ones first, in these passes: the same `finding` id and
outcome, the same id, the same outcome and evidence, the same outcome, then any. New findings under an active
suppression are not reported.

| List | Holds | Rejects |
| --- | --- | --- |
| `new_failures` | a `fail` with no partner, or whose partner was a `warn` | yes |
| `new_warnings` | a `warn` with no partner | no |
| `fixed` | an old finding with no partner whose check now passes | no |
| `gone` | an old finding with no partner whose check ran again without stating a pass, and an old `unknown` or `error` with no record now | for a `fail` of a checker that also reports passes |
| `unverified` | any other old finding with no partner | yes |
| `unchecked` | an `unknown` or `error` the old run did not have without an active suppression (same check, part and outcome) | yes |
| `missing_checks` | an old `pass` or `good` whose check has no record at all in the new run | yes |
| `no_longer_checked` | an `n-a` or `info` that is all the new run says about an old `pass`, `good`, `fail`, `warn`, `unknown` or `error`, without an active suppression | yes |

`gone` and `no_longer_checked` are written only when they hold something. A report of 0.3.0 has no `missing_checks`
either, and the schema accepts it.

A check ran again when the new run has a `pass`, `good`, `warn`, `fail`, `info` or `n-a` record of it, or of the same
`checker` (compared without a trailing version), and no `unknown` or `error` of it for the same part or for no part.

**Fixed or gone.** A check passes now when the new run has a `pass` or `good` of it for the same part (a record without
a part speaks about every part). A tool that reports only findings has no such record. It says that its run finished
with a `pass` of a check whose id ends in `.run`, as the importers write with `--clean-pass`; that states a missing
finding fixed for a checker whose old run had no other pass. So a failing test that was deleted is `gone`, not `fixed`.

A `gone` `fail` rejects when the old run also had a `pass` or `good` of its checker, other than a `.run` one (records
without a checker are one group): such a checker states each result, so a failure that only disappears was removed, not
repaired. To accept it, report the check as `n-a` with a suppression and a reason, or replace the old run after a review.
For a checker that reports only findings, `gone` is listed and never rejects.

**No longer checked.** A check that passed, failed, warned or could not run, and now only says it does not apply or
informs, was switched off as far as the run can tell. Such an old finding is not also listed in `fixed` or `gone`. To accept that, suppress the new `n-a` or `info` record with a reason.

**Missing checks.** A checker that is removed, or that stops asking one question, sends nothing, and nothing is not a
pass. An old `pass` or `good` without an active suppression is missing when the new run has no record of its `check`, of
any outcome, that speaks about its part: a record with the same part or with no part, and for an old record without a
part any record of the check. Each check and part is listed once, and one already in `unverified` is not listed again.
Old findings are not listed here, as `fixed`, `gone` and `unverified` already judge them; so a tool that reports only findings
can drop a fixed one. A renamed check or part is one removed and one added: nothing guesses a rename, so `diff` rejects
until a person replaces the old run. So does removing a component or file that had passing records.

`health` and `coverage` give the `old` and `new` numbers, computed with the policy's `[score]` table; the accept rules
of the policy are not applied. A command exits 0 for accept, 1 for reject and 2 for undecidable.

## Conformance

An implementation conforms when it gives the expected answer for every file in [golden/](../golden/README.md). Each
file names its records, policy, day and numbers:

| Case | Shows |
| --- | --- |
| `01-all-pass.json` | health 100, accept |
| `02-medium-fail-strict.json` | a medium fail rejects under `strict@1` |
| `03-medium-fail-standard.json` | the same set accepted under `standard@1` |
| `04-critical-cap-strict.json` | the critical cap |
| `05-unknown-lowers-coverage.json` | unknown lowers coverage, never raises health |
| `06-checker-did-not-run.json` | an `error` rejects |
| `07-nothing-counted.json` | no evidence is no accept |
| `08-expired-suppression.json` | an expired suppression counts as a fail |
| `09-valid-suppression.json` | an active suppression leaves the record out |
| `10-warn-half-credit.json` | a warn earns half |
| `11-legacy-severity-key.json` | the old `severity` key |
| `12-unsure-critical-fail.json` | an unsure critical fail neither caps nor rejects |
| `13-suppression-past-the-90-day-cap.json` | the 90-day limit |
| `14-invalid-date.json` | an impossible date refuses the set |
| `15-mixed-subjects.json` | two subjects refuse the set |
| `16-enum-written-as-an-object.json` | an enum is its name: an object refuses the set |
| `17-required-checkers-ran.json` | every required checker and check ran: accept |
| `18-required-checker-missing.json` | a required checker that sent nothing rejects |
| `19-required-check-only-unknown.json` | an `unknown` is not a run, also under `any` |
| `20-suppression-past-the-severity-ttl.json` | a policy's shorter lifetime for high findings |
| `21-suppression-within-the-severity-ttl.json` | the same suppression on its last day |
| `22-checker-below-its-floor.json` | many passes of one checker do not hide another's warning |
| `23-passes-that-are-guesses.json` | under `strict@1` passes at confidence 1 accept; `certainty` is 1 |
| `24-certainty-below-the-minimum.json` | the same passes rejected by `min_certainty` |
| `25-certainty-without-confidence-weighting.json` | certainty reads `confidence` even when health does not; coverage is 100 |
| `26-weights-make-a-finding-count.json` | a policy weight for a checker makes findings count that passes had hidden |
| `27-strict-2-rejects-guesses.json` | `strict@2` rejects passes at confidence 1 |
| `28-strict-2-rejects-a-diluted-checker.json` | `strict@2` judges each checker by itself |
| `29-strict-2-rejects-mostly-suppressed.json` | `strict@2` limits the suppressed share |
| `30-strict-2-shortens-suppressions.json` | under `strict@2` a high finding cannot stay suppressed for 40 days |
| `31-strict-2-checker-that-only-could-not-run.json` | a checker with nothing but `unknown` records fails the floor |
| `32-strict-2-one-warning.json` | one warning of a findings-only tool does not reject |
| `33-strict-2-ten-warnings.json` | warnings alone never fail the floor |
| `34-strict-2-one-low-fail.json` | one low fail of a findings-only tool fails the floor |
| `35-strict-2-one-medium-fail.json` | one medium fail fails `no_fail_at` too |
| `36-strict-2-suppressed-unsure-criticals.json` | suppressed records weigh at confidence 100 |
| `37-strict-2-unsure-pass-of-one-tool.json` | the minimum certainty holds for each checker |
| `38-strict-2-one-unsure-warning.json` | an unsure warning alone does not fail the minimum certainty |
| `39-record-version-2.json` | a version 2 record is read, and a `flag:` skip holds |
| `40-version-2-field-in-version-1.json` | a version 2 field without `schema` refuses the set |
| `41-flag-suppression-in-version-1.json` | a `flag:` skip is version 2 only |
| `42-unknown-record-version.json` | an unknown record version refuses the set |
| `43-a-zero-checker-floor-never-rejects.json` | `min_checker_health = 0` never rejects |
| `fix/01-the-blocking-fail.json` | the minimal fix of a blocking fail |
| `fix/02-the-heaviest-warnings.json` | the heaviest warnings, to reach `min_health` |
| `fix/03-nothing-to-fix.json` | no fix when a required checker sent nothing |
| `fix/04-the-broken-checker.json` | an `error` must be fixed, an `unknown` may stay |
| `fix/05-an-unsure-warn-stays.json` | an unsure `warn` is left out, as fixed it would fail `min_certainty` |
| `fix/06-given-back-on-a-second-pass.json` | giving back an unsure `unknown` frees a `warn` |
| `fix/07-only-the-error-is-fixed.json` | only the unsure `warn` is left out: the unsure `error` must be fixed |
| `fix/08-the-warn-leaves-before-the-error.json` | a `warn` is left out before an `error` of lower confidence |
| `fix/09-a-suppressed-unsure-fail.json` | an unsure suppressed `fail` is left as it is |
| `fix/10-suppressed-share-second-pass.json` | restoring an `unknown` lowers the suppressed share |
| `report/01-accept.json` | a whole accepting report |
| `report/02-reject.json` | a whole rejecting report |
| `report/03-unknown.json` | a report with unknown health |
| `report/04-suppressed-share.json` | a suppressed fail keeps health at 100 but shows in `suppressed_weight_share` |
| `report/05-replaced-weights.json` | a lowered weight is listed in the report and marks the policy looser |
| `report/06-strict-2.json` | the default policy's rules, in order |
| `report/07-extends.json` | a file that extends `strict@2`: base, changes and which of them are looser |
| `report/08-undated-suppression.json` | a skip without an `added` date does not hold, and the detail says so |
| `report/09-record-version-2.json` | a failed rule's records keep the version 2 fields |
| `report/10-areas.json` | health per area, the records given no area among them, and the weakest area |
| `report/11-areas-not-run.json` | an area whose checks did not run is unknown and ranks as the weakest |
| `diff/01-old-debt-does-not-block.json` | a known fail does not reject a diff |
| `diff/02-new-and-fixed.json` | a warn that became a fail rejects; a fixed finding and a new warning |
| `diff/03-checker-did-not-run.json` | a finding whose check errored is unverified, not fixed |
| `diff/04-check-that-vanished.json` | a check that passed and has no record now rejects |
| `diff/05-parts-and-finding-only.json` | a part that is gone is missing; a finding that vanished without a pass or a finished run is gone |
| `diff/06-second-finding-of-one-rule.json` | a second finding with the same check and part is new: each old finding is taken once |
| `diff/07-pass-turned-not-applicable.json` | a check that passed and now says `n-a` rejects |
| `diff/08-not-applicable-with-a-reason.json` | the same with a suppression and a reason accepts |
| `diff/09-failing-test-removed.json` | a failing test that was removed is `gone` and rejects |
| `diff/10-finding-gone-with-a-finished-run.json` | a finished run of a findings-only tool states a missing finding fixed |
| `diff/11-unknown-that-vanished.json` | an `unknown` with no record now is `gone` |
| `diff/12-finding-gone-of-a-findings-only-tool.json` | a `gone` fail of a findings-only tool is listed only |
| `diff/13-finding-turned-not-applicable.json` | a `fail` that now says `n-a` rejects |
| `diff/14-unknown-turned-info.json` | an `unknown` that now says `info` rejects |
| `diff/15-swapped-finding.json` | one finding fixed and another added is seen by the `finding` id |
| `diff/16-finding-that-moved.json` | the same `finding` id on another line is one finding |
| `diff/17-finding-id-new-since-the-baseline.json` | a baseline without ids pairs with a finding that has one |
| `diff/18-suppressed-unknown-hides-nothing.json` | an `unknown` suppressed in the old run is new without the suppression |
