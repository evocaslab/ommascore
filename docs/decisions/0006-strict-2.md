---
id: 0006-strict-2
status: accepted
date: 2026-12-24
reopen_when: real records show one of the numbers rejecting good work or accepting bad work, or a study measures them
---

# strict@2 is the default

## Status

accepted

## Context

`strict@1` accepted sets a person would not: passes at confidence 1 (health 100, coverage 100), one checker's findings
behind another's passes, and one small pass with ten suppressed critical fails. The rules against these existed or were
added, but no built-in policy switched them on. The maintainer decided that the strictest policy is the default and that
it stays configurable.

## Considered options

| Option | Fits | Cost | Hard to undo |
| --- | --- | --- | --- |
| **`strict@2` as the default** (chosen) | the default holds what is known to be needed | breaking: an old accept can become a reject | no, `--policy strict@1` |
| `strict@2` opt-in | nobody's result changes | the holes stay open for everyone who names no policy | no |
| Change `strict@1` | one name | a published version would change meaning; old results cannot be compared | yes |

## Decision

A new version, `strict@2`, is the default. `strict@1` and `standard@1` keep their text and hash. The numbers are
judgments, not measurements:

| Setting | Value | Reason |
| --- | --- | --- |
| `min_certainty` | 70 | the "sure" bound of the critical cap; the confidence a SARIF result without precision gets |
| `min_checker_health` | 90 | a checker with a fail reaches the "good" band that `min_health` asks of the whole |
| `max_suppressed_share` | 10 | suppressions cannot move more than the 10 points `min_health` leaves |
| suppression days, critical | 7 | looked at again at the next weekly review |
| suppression days, high | 30 | looked at again within a month |
| suppression days, medium | 60 | two months to schedule it |
| suppression days, low and info | 90 | the limit of the standard |

## The floor per checker

The floor looks at a checker only when it has a counted `fail`, or when it has `unknown` or `error` records and nothing
counted. The first version judged every checker by its health. A tool that writes only findings has no pass records, so
one harmless warning gave it health 50 and rejected the project.

Judged next to 100 passing tests (weight 60), one findings-only tool gives:

| Its findings | Verdict | Fails |
| --- | --- | --- |
| 1 warning (weight 40) | accept | |
| 10 warnings | accept | |
| 1 low fail (weight 30) | **reject** | `min_checker_health` |
| 6 low fails | **reject** | `min_checker_health` |
| 1 medium fail (weight 55) | **reject** | `no_fail_at`, `min_checker_health` |

**One low fail alone rejects.** A tool with no passes has health 0 as soon as it has a fail, and a `<tool>.run` pass
next to it does not lift that to 90. Letting one through needs a second number (how many fails, or how much weight),
and such a number lets a tool's findings hide in small portions. To skip one, give its record a reason and a start,
`"suppression": {"why": "...", "added": "YYYY-MM-DD"}`; a project that wants low fails to pass sets
`min_checker_health = 0` in a policy file that extends `strict@2`, which is marked looser than default.

A checker that does report passes is judged by its own share of them: a low fail among many passes of the same tool
stays above 90.

Skipping with a reason is not free in a small project: the skipped record still counts for `max_suppressed_share`. Two
tests of weight 60 and a suppressed fail of weight 20 have 14 % of their weight suppressed, over the 10 that `strict@2`
allows, so the set is still rejected.

## Consequences

- `strict@1` is now marked looser than default.
- A producer whose confidence is below 70 on most passes and fails is rejected until its checks are better or a project
  sets its own minimum. Warnings are left out of the minimum per checker, so an unsure warning alone does not reject.
- `required_checkers` cannot be built in; each project sets it.
- No study shows that any of these numbers predicts defects.
