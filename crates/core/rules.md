# Accept rules

One entry for each rule of the `[accept]` table. `ommascore explain-rule <id>` prints an entry; `ommascore explain-rule`
lists the ids. The numbers shown are those of `strict@2`. Each example is judged under `strict@2` on 2026-12-06 by a
test, for that rule alone. To change one value of a built-in policy, write a file with `extends = "strict@2"` and the
key in `[accept]`, then name it with `--policy-file` ([specification](../../docs/spec.md#a-policy-that-extends-a-built-in-one)).

## `no_fail_at`

No active failure from a set weight and confidence up.

**Checks:** Without a suppression, no `fail` has `weight >= min_severity` and `confidence >= min_confidence`.

**Why:** Health is an average: one serious failure among many passes can still leave it high.

**Passes:**

```json
{"subject": "r", "check": "style", "outcome": "fail", "weight": 20, "confidence": 100}
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "types", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "lint", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "audit", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "docs", "outcome": "pass", "weight": 80, "confidence": 100}
```

**Fails:**

```json
{"subject": "r", "check": "audit", "outcome": "fail", "weight": 80, "confidence": 100}
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
```

**Change it:** `no_fail_at = { min_severity = 40, min_confidence = 0 }` in `[accept]`. A higher bound is looser; a policy of its own that leaves the table out has no such rule.

## `min_health`

Health reaches a minimum.

**Checks:** Health, after the critical cap, is at least the number. Unknown health is left to `unknown_health`.

**Why:** Many small failures matter even when none is serious enough for `no_fail_at`.

**Passes:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
```

**Fails:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 50, "confidence": 100}
{"subject": "r", "check": "style", "outcome": "fail", "weight": 30, "confidence": 100}
```

**Change it:** `min_health = 90` in `[accept]`, 0 to 100. A lower number is looser.

## `min_coverage`

Enough of the weight was really checked.

**Checks:** Coverage, the percent of the weight with a counted outcome, is at least the number. Unknown coverage is 0.

**Why:** A check that could not answer (`unknown`, `error`) must not leave a good health standing on a few passes.

**Passes:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
```

**Fails:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 50, "confidence": 100}
{"subject": "r", "check": "audit", "outcome": "unknown", "weight": 50, "confidence": 100}
```

**Change it:** `min_coverage = 80` in `[accept]`, 0 to 100. A lower number is looser.

## `required_members`

Every checker ran, and the required ones are there.

**Checks:** With `all-ran`, no record has outcome `error`. Every name in `required_checkers` and every id in `required_checks` has a counted record.

**Why:** A tool that crashed or was dropped looks like a tool that found nothing.

**Passes:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
```

**Fails:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "audit", "outcome": "error", "weight": 80, "confidence": 100}
```

**Change it:** `required_members = "all-ran"` or `"any"` (looser) in `[accept]`. Set `required_checkers = ["ruff"]` or `required_checks = ["tests"]` for your project: no built-in policy can know them, and without them a dropped checker goes unnoticed.

## `suppressions`

Every suppression is still valid.

**Checks:** No `fail` or `warn` record has an expired, reasonless or too long suppression.

**Why:** A decision to look away from a finding has to end, so that somebody looks again.

**Passes:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "tls", "outcome": "fail", "weight": 10, "confidence": 100, "suppression": {"why": "fix planned", "added": "2026-11-25", "until": "2027-01-01"}}
```

**Fails:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "tls", "outcome": "fail", "weight": 10, "confidence": 100, "suppression": {"why": "fix planned", "added": "2026-10-01", "until": "2026-11-01"}}
```

**Change it:** `suppressions = "unexpired"` or `"ignore"` (looser) in `[accept]`. The longest lifetime is `suppression_days` by severity in `[score]`.

## `unknown_health`

No evidence is not an accept.

**Checks:** With `reject`, at least one record has a counted outcome.

**Why:** An empty run, or one where nothing could be checked, says nothing about the subject.

**Passes:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
```

**Fails:**

```json
{"subject": "r", "check": "tests", "outcome": "unknown", "weight": 80, "confidence": 100}
```

**Change it:** `unknown_health = "reject"` or `"accept"` (looser) in `[accept]`.

## `max_suppressed_share`

Suppressions hide only a limited part.

**Checks:** The suppressed weight is at most this percent of the whole weight.

**Why:** Suppressed records leave health untouched, so enough of them make any set look good.

**Passes:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "types", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "lint", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "docs", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "audit", "outcome": "pass", "weight": 80, "confidence": 100}
{"subject": "r", "check": "tls", "outcome": "fail", "weight": 10, "confidence": 100, "suppression": {"why": "fix planned", "added": "2026-11-25", "until": "2027-01-01"}}
```

**Fails:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 10, "confidence": 100}
{"subject": "r", "check": "tls", "outcome": "fail", "weight": 80, "confidence": 100, "suppression": {"why": "fix planned", "added": "2026-11-25", "until": "2027-01-01"}}
```

**Change it:** `max_suppressed_share = 10` in `[accept]`, 0 to 100. A higher number is looser; 100 never rejects. Set by `strict@2`.

## `min_checker_health`

Each checker is healthy by itself.

**Checks:** The health of each checker's own records is at least the number, for a checker that has a counted `fail`;
a checker with an `unknown` or `error` and nothing counted fails too. Warnings alone never fail it. Records without a
`checker` form one group. One `fail` of a tool that writes only findings is enough: fix it, or skip it with a reason,
`"suppression": {"why": "...", "added": "YYYY-MM-DD"}`.

**Why:** Hundreds of easy passes of one tool can lift the pooled health and hide the findings of another.

**Passes:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "lint", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "ruff"}
```

**Fails:**

```json
{"subject": "r", "check": "lint", "outcome": "fail", "weight": 30, "confidence": 100, "checker": "ruff"}
{"subject": "r", "check": "test-0", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "test-1", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "test-2", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "test-3", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "test-4", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "test-5", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "test-6", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "test-7", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
{"subject": "r", "check": "test-8", "outcome": "pass", "weight": 80, "confidence": 100, "checker": "pytest"}
```

**Change it:** `min_checker_health = 90` in `[accept]`, 0 to 100. A lower number is looser; 0 never rejects. Set by `strict@2`.

## `min_certainty`

The checkers are sure enough.

**Checks:** Certainty, the weighted mean `confidence` of the counted records, is at least the number, for all records and
for each checker's own records without its warnings. Unknown certainty is left to `unknown_health`.

**Why:** Passes that are mostly guesses give full health and coverage.

**Passes:**

```json
{"subject": "r", "check": "tests", "outcome": "pass", "weight": 80, "confidence": 100}
```

**Fails:**

```json
{"subject": "r", "check": "review", "outcome": "pass", "weight": 80, "confidence": 30}
```

**Change it:** `min_certainty = 70` in `[accept]`, 0 to 100. A lower number is looser; 0 never rejects. Set by `strict@2`.
