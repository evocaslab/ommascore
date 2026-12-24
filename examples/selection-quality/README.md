# Example: the quality of test selection

A repo that skips tests can report, each week, how those skips turned out. Write one record per skipped step, all with
the same `subject` (the repo), so a later week compares with `diff`.

| The skip | `outcome` | Effect under the default policy, `strict@2` |
| --- | --- | --- |
| audited: the step passed later, or a suspect turned out not to be a miss | `pass` | counts for health |
| confirmed miss: the step fails on the skipping commit and passes on its parent | `fail` | rejects, health at most 49 |
| not audited, or a suspect not yet settled | `unknown` | lowers coverage, never counted as a pass |

Every record has `weight` 90 and `confidence` 100. One weight for all makes health the share of audited skips that were
right and coverage the share of skips that were audited; 90 lets one confirmed miss trigger the critical cap.

A week without a single skip has no record to judge: do not report it (an empty set has unknown health and rejects).

| File | Verdict | Health | Coverage |
| --- | --- | --- | --- |
| [clean-week.jsonl](clean-week.jsonl) | accept | 100 | 100 |
| [missed-week.jsonl](missed-week.jsonl): one confirmed miss in five | reject | 49 (80 uncapped) | 100 |
| [unaudited-week.jsonl](unaudited-week.jsonl): two skips in five not audited | reject | 100 | 60 |

```bash
cargo run -q -p ommascore -- explain examples/selection-quality/missed-week.jsonl
```
