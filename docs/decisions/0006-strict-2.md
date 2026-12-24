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
| `min_checker_health` | 90 | each checker reaches the "good" band that `min_health` asks of the whole |
| `max_suppressed_share` | 10 | suppressions cannot move more than the 10 points `min_health` leaves |
| suppression days, critical | 7 | looked at again at the next weekly review |
| suppression days, high | 30 | looked at again within a month |
| suppression days, medium | 60 | two months to schedule it |
| suppression days, low and info | 90 | the limit of the standard |

## Consequences

- `strict@1` is now marked looser than default.
- A producer whose confidence is below 70 on most records is rejected until its checks are better or a project sets
  its own minimum.
- `required_checkers` cannot be built in; each project sets it.
- No study shows that any of these numbers predicts defects.
