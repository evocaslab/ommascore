# Does a verdict or a health number predict later trouble? Result

Date: 2026-12-28. Item: `B-261225-does-a-verdict-predict-trouble`. The protocol, fixed before any data was read, is in
[the study plan](261225-verdict-and-trouble-plan.md). The numbers below are in
[result.json](data/261225-verdict/result.json).

## Short answer

On merged pull requests (PRs) of popular public repositories, **this study does not show that OmmaScore adds anything
worth having over a plain exit code** for predicting reverts.

| Question | Result | 97.5 % interval | Reading by the plan's rule |
| --- | --- | --- | --- |
| A. Given the exit code, does a `strict@2` reject go with more reverts? | odds ratio 1.34 | 1.00 to 1.76 | **inconclusive** |
| B. Among PRs with a red exit code, does lower health go with more reverts? | AUC 0.50 (0.5 is chance) | 0.43 to 0.55 | **adds nothing useful** |

- **A** leans to a small association: the lower limit is just above 1.0. The plan asked for an estimate of 1.5 or more
  before calling it "predicts something extra", and the interval allows both "nothing useful" and "something".
- **B** found no order in health among red PRs.
- Both speak about **reverts, not trouble**: of 50 audited reverts, only 20 (40 %) named a problem with the change,
  below the plan's 70 %.

## Sample

- 312 repositories; PRs merged from 2026-05-15 to 2026-11-15; reverts read until 2026-12-15.
- 2,353 case candidates, 1,280 cases drawn (at most 20 per repository), all 1,280 matched sets kept: 7,680 PRs.
- A: 1,402 PRs in 146 repositories had exit code 0 and a `strict@2` reject.
- B: 155 red cases and 653 red controls; 61 repositories had a red pair.
- 441 PRs had no check at all, 724 had their checks fetched through REST, none were unavailable. 706 revert links could
  not be resolved to a PR.

| Exit code, verdict | Cases (1,280) | Controls (6,400) |
| --- | --- | --- |
| 0, accept | 872 | 4,598 |
| 0, reject | 253 | 1,149 |
| 1, accept | 2 | 14 |
| 1, reject | 153 | 639 |

These are counts in a case-control sample, so they give no absolute risk.

## Other readings

Point estimates without intervals; none of them decides anything.

| Reading | Odds ratio (A) | AUC inside red (B) |
| --- | --- | --- |
| main | 1.34 | 0.50 |
| uniform weight 60 | 1.37 | 0.50 |
| `strict@1` | 1.40 | 0.50 |
| `standard@1` | 1.52 | 0.50 |
| cancelled counts as red | 1.34 | 0.50 |
| second label (also "caused by" mentions) | 1.35 | 0.49 |
| any red attempt before merge counts as red | 1.41 | 0.54 |
| reverts within 7 days | 1.39 | 0.51 |
| without the five largest repositories | 1.31 | 0.49 |
| without PRs that had no checks | 1.31 | 0.49 |

## What this does not say

- **It is about one mapping of CI data.** CI check runs carry no weight and no confidence; both were our judgment,
  fixed in advance. Records written by real producers were not studied.
- **Only merged PRs are visible.** Bad red PRs are mostly fixed or closed before a merge, and teams often fix forward
  instead of reverting. Both push the answers toward "adds nothing".
- **A pending check may show haste**, not risk from missing evidence, so a positive A would be an association only.
- **Popular repositories only.**

## The label audit

The audit was made by an AI agent, not by a person, on the revert's title and body, before cases and checks were joined.
It saw no check results.

| Mark | Count |
| --- | --- |
| problem with the change | 20 |
| other, with a stated reason (timing, policy, merged by mistake, superseded) | 10 |
| other, no stated reason found | 20 |

For 29 cases with a thin body the agent also searched the comments and reviews of the reverting and reverted PRs.
An unexplained revert counted as "other". Among the 30 with a stated reason, 67 % were problems, still below 70 %. Had
every unexplained revert been a problem, the share would have been 80 %; nothing shows that.

## Policies

No threshold of a built-in policy looks wrong on this evidence, so there is no proposal and no published policy changes.
The study did not break rejects down by the rule that caused them, so it cannot speak for or against a single threshold.

## Order of commits

The snapshot (`8c166d9`), then the exposure counts and label audit (`43657f4`), then this result (`34ad994`) were
committed on the branch `claude/verdict-trouble-data`. That branch stays on GitHub and is not merged: its snapshot was
gzipped, which the repository's privacy check cannot read.

## Rebuild

```bash
uv run --script scripts/research/verdict_trouble.py analyse
```

It reads only the committed [snapshot](data/261225-verdict/meta.json), needs no network and gives the same numbers. A
new `fetch` gives close but not equal data, and stops working once GitHub deletes the old checks.
