# Does a verdict or a health number predict later trouble? Study plan

Status: proposal, written 2026-12-24, before any check result was compared with any later trouble.
Item: `B-261225-does-a-verdict-predict-trouble`. Labels: **strong** (read or measured directly, or arithmetic),
**moderate** (one source or a small probe), **weak** (estimate or judgment).

## Short answer

Run a matched case-control study. Cases are merged pull requests (PRs) that were reverted within 30 days. Controls are
five PRs of the same repo merged at about the same time and not reverted. For each PR, rebuild what its checks said **at
the moment of merge**, judge those records with `strict@2`, and compare with a plain exit code.

- **Question A (verdict):** given the exit code, does a `strict@2` reject still go with more reverts?
- **Question B (health):** among PRs merged with a red exit code, does a lower health go with more reverts?
- Save the raw check data first. GitHub has announced a shorter retention, so it may not be there later.

## Facts that shape the design

### What the score can and cannot add

1. **A fail of weight 40 or more always rejects under `strict@2`** (`no_fail_at`). With one uniform weight of 40+, the
   verdict differs from "any check failed" only where something did not finish, was cancelled, or never ran.
   (strong: `docs/spec.md`) So this study mostly tests the "missing is not a pass" idea, not the thresholds.
2. **With uniform weight and confidence, health is the pass share**: passes / (passes + fails), apart from warnings and
   the critical cap. (strong: arithmetic)
3. **Health cannot improve an overall AUC (ranking score, 0.5 = chance) by much.** A green PR has health 100 either
   way, so health only adds order inside the red PRs. The largest gain is 0.5 x (red share of cases) x (red share of
   controls). With 15 % and 8.5 % that is 0.006. (strong as arithmetic; the 15 % is an assumption) An overall AUC
   comparison would therefore report "no gain" whatever the truth, so B looks inside the red PRs only.
4. CI check runs carry no weight and no confidence. Every mapping below is **our judgment**, fixed in advance. A null
   result speaks about this mapping of CI data, not about records written by real producers. (strong)

### Data availability, probed 2026-12-24

| Fact | Value | Label |
| --- | --- | --- |
| Check runs on default-branch commits of 4 repos (ruff, cargo, pandas, vite) | present in all 4 on 2026-04-20; 0 in all 4 on 2026-04-01 and earlier | strong for these 4 |
| Same probe, isolated gaps | cargo had 0 on 2026-08-20 and 2026-09-28 | strong; a commit without checks is normal |
| GitHub changelog, 2026-10-01 | checks, runs and statuses follow the artifact and log retention setting; public maximum 90 days. The page carries a "Retired" mark | moderate: read through a summarizer |
| GitHub REST guide today | data is permanently deleted after the configured retention period | moderate, same reason |
| Conflict between the two | about 250 days were still served, so the 90-day limit was not enforced on these repos yet | strong as an observation; cause unknown |
| Older attempts of rerun checks | GraphQL `checkRuns(filterBy: {checkType: ALL})` returned more runs than `LATEST` on 60 of 339 PRs | moderate: some may be the same name run by two events |

### Marginal counts from the probe

These are counts of checks alone and of reverts alone. They were never joined.

- Of the 1000 most-starred repos (34,871 stars or more), 351 had 300+ PRs merged from 2026-05-15 to 2026-11-15:
  834,894 PRs, of which 3,844 have "revert" in the title (0.46 %). Five repos hold 1,231 of those, so a cap per repo is
  needed. Capped at 20 per repo, 1,913 remain. (strong)
- 738 PRs from 60 of these repos, merged 2026-08-10 to 08-16: 63 (8.5 %) had a failed check that finished before the
  merge. They cluster: 27 of the 63 are in two repos. Their pass share was mostly 82 to 97 %. (strong for the probe)
- 339 PRs by people from 50 repos, same week: 75 (22 %) had no red check but had a check still running or cancelled, or
  no finished run. They come from 24 of 43 repos. (moderate; not all of them will be rejects, see the mapping)

### Literature

- Yu et al. 2016 studied this question on GitHub PRs with Travis CI: CI failures are only weakly correlated with
  eventual failures. (moderate: abstract only) A small or null effect is the reasonable expectation.
- Shimagaki et al. 2016: 1 to 5 % of commits reverted in six projects; the median time to revert was 1 to 12 days in
  the four open-source ones, so 30 days should catch most reverts. (moderate)
- SZZ (tracing a fix back to the commit that caused it) has precision and recall of about 0.40 to 0.60 on Linux kernel
  data. (moderate: search summary of arXiv 2308.05060) Too noisy for the main label.
- 3.2 % of builds in 1,960 Java projects were rerun, and 67.73 % of the rerun ones were flaky. (moderate) A final green
  can hide an earlier red, so attempts are handled explicitly.
- Wild cluster bootstrap methods are reported to do poorly below about 11 clusters. (weak: search summary) We expect 100+
  repos.

## Options

| | Option | For | Against |
| --- | --- | --- | --- |
| 1 | **Matched case-control on reverts** (recommended) | about 6,600 PRs give about 1,100 cases; each repo is compared with itself; precise label | no absolute risk; reverts are only part of trouble |
| 2 | Random cohort of merged PRs | gives absolute risk directly | at 0.46 %, 1,100 cases need about 240,000 PRs of check data; not possible today |
| 3 | SZZ or "fix" keywords as the label | many more events | label noise about as large as the signal; needs clones of every repo |
| 4 | Existing data sets (TravisTorrent, GHALogs) | fixed, citable | GHALogs is built from workflow runs and logs; neither was checked for third-party checks or state at merge |

## Recommended protocol

### 1. Sample

1. **Repos.** GraphQL search `stars:>=5000 archived:false fork:false sort:stars-desc`, first 1000. Keep a repo that has
   a primary language and 300 or more PRs merged in the window. Drop owner `evocaslab`. Save the list; never refresh it.
2. **Window.** PRs merged into the default branch from 2026-05-15 to 2026-11-15 (UTC). Reverts are read until
   2026-12-15, so each PR has its full 30 days.
3. **Excluded PRs, cases and controls alike.** Author type `Bot`; title matching
   `(?i)^\s*(\[[^\]]*\]\s*)?(revert|reapply|re-?land)\b`.
4. **Cases.** At most 20 per repo, those with the lowest `sha256("ommascore-1:" + repo + "#" + number)`.
5. **Controls.** Five per case. Seeded by the case, draw days without replacement within 14 days either side of the
   case's merge and inside the window. On each day take the eligible PR with the lowest hash. Go to the next day if
   there is none. A PR is used once. Keep a set with at least two controls.

Expected: about 1,100 cases (plausible range 900 to 1,300) and 5,500 controls from 150+ repos. (weak: 1,913 capped
titles, less reapplies, late reverts, bots and links that do not resolve)

### 2. Trouble

**Main label: reverted within 30 days.** A PR is a case when a later change on the default branch, landed 0 to 30 days
after its merge, names it by one of these rules:

```text
R1  PR body         (?im)^\s*Reverts\s+(?:([\w.-]+/[\w.-]+))?#(\d+)\b
R2  commit or body  (?i)\bThis reverts commit ([0-9a-f]{7,40})\b
R3  PR title        (?i)^\s*revert\b.*\(#(\d+)\)"?\s*(?:\(#\d+\))?\s*$
```

- R1 and R3 give a PR number; an `owner/repo` other than this one is ignored. R2 gives a commit, matched to the PR whose
  `mergeCommit` it is, else through `associatedPullRequests`.
- A revert whose own title matches `(?i)^\s*revert\s+"?(revert|reapply)` is not a case.
- Sources: PR search `revert in:title`, and commit search for `"This reverts commit"`, per repo. An unresolved link is
  counted and reported.
- A reverted PR can never be a control.

**Second label, reported but never decisive:** the main label, or a later PR within 30 days whose title or body matches
`(?i)\b(regression|broken|broke|introduced|caused)\b[^.\n]{0,40}\b(by|in|from|since)\s+#(\d+)\b`.

**Label audit.** Before the join, read 50 random cases without their checks. Mark each "problem with the change" or
"other" (timing, policy, mistake). Report the share. Below 70 %, the result is described as "predicts reverts", not
"predicts trouble".

### 3. From checks to records

Use the checks on the PR's **last head commit, as they stood at `mergedAt`**. That is when a gate decides. The checks on
the squash commit run after the merge, and a red one can itself cause the revert, so they are not used.

- Take all attempts. Drop runs with `startedAt` after `mergedAt`. For each (app, workflow, check name) keep the last
  one started.
- `subject` = `repo#number`; `check` = check name; `checker` = workflow name, else app slug.
- Commit statuses: `SUCCESS` pass, `FAILURE` fail, `ERROR` error, `PENDING` and `EXPECTED` unknown; checker
  `status:<context>`; ignore those created after the merge.

| State at merge | Outcome | Confidence | Exit code |
| --- | --- | --- | --- |
| `SUCCESS` | pass | 100 | 0 |
| `FAILURE` | fail | 100 | 1 |
| `TIMED_OUT`, `STARTUP_FAILURE` | error | 100 | 1 |
| `CANCELLED`, `STALE`, `ACTION_REQUIRED` | error | 100 | 0 |
| started, not finished at merge | unknown | 100 | 0 |
| `NEUTRAL` | info | 100 | 0 |
| `SKIPPED` | n-a | 100 | 0 |
| no check at all | no record, so `strict@2` rejects (`unknown_health`) | | 0 |

**Exit code (baseline):** 1 when any kept check has a 1 above, else 0. This is the glue script `why-ommascore.md`
describes. Second baseline: `CANCELLED` also counts as 1.

**Weights.** First match wins, on `workflow + " / " + check`, case-insensitive:

| Order | Regex | Weight |
| --- | --- | --- |
| 1 | `codeql\|secur\|secret\|vuln\|audit\|snyk\|trivy\|gitleaks\|semgrep` | 80 |
| 2 | `\bdocs?\b\|documentation\|spell\|typo\|link.?check\|changelog\|label\|\bcla\b\|\bdco\b\|semantic\|title\|stale\|welcome\|codecov\|coverage\|preview\|vercel\|netlify` | 20 |
| 3 | `lint\|format\|fmt\|style\|prettier\|eslint\|ruff\|clippy\|pre-commit` | 40 |
| 4 | `test\|build\|compile\|e2e\|integration\|check\|\bci\b` | 70 |
| 5 | anything else | 60 |

No weight reaches 90, so the critical cap never acts and `standard@1` can reject only through health, coverage, an error
or an empty set. Records are judged by `bindings/python/ommascore.py` from this repo at the plan's commit.

### 4. Statistics

**A, verdict.** Conditional logistic regression, one stratum per matched set:
`reverted ~ exit_red + strict2_reject + log(1 + additions + deletions)`. The estimate is the odds ratio (OR) of
`strict2_reject`. PR size is included because large PRs may both fail more and be reverted more.

**B, health.** Among exit-red PRs, the share of same-repo (case, control) pairs in which the case has the lower health;
a tie counts one half. This is a within-repo AUC. Repos are weighted by `n1*n0/(n1+n0+1)`.

**Uncertainty.** Resample whole repos, 10,000 times, seed 20261225, percentile intervals. Two main questions, so each
gets a 97.5 % interval.

| Verdict of the study | A: odds ratio | B: AUC inside red |
| --- | --- | --- |
| **Predicts something extra** | lower limit above 1.0 and estimate 1.5 or more | lower limit above 0.50 and estimate 0.60 or more |
| **Adds nothing useful** | upper limit below 1.5 | upper limit below 0.65 |
| **Points the wrong way** | upper limit below 1.0 | upper limit below 0.50 |
| **Inconclusive** | anything else | anything else |

"Wrong way" is checked first. The limits 1.5 and 0.65 are judgments. (weak) A is inconclusive without a fit if fewer than
400 cases remain, or fewer than 60 PRs or 20 repos have exit code 0 with a `strict@2` reject. B is inconclusive if fewer
than 60 red cases or 20 repos with a red pair remain. Check these counts **before** the join, on checks alone.

**Power.** Simulated with 5 controls per case, 6 cases per repo, uneven exposure between repos and an effect that varies
by repo (sd 0.4 on the log scale). (moderate for the arithmetic, weak for the inputs)

| Case | Result |
| --- | --- |
| A, 150 repos, 900 cases, 10 % exposed | finds OR 2.0 in 99 % and OR 1.5 in 73 % of runs; if the truth is 1.0, says "adds nothing" in 58 % |
| A, 200 repos, 1,200 cases, 10 % exposed | 100 %, 87 % and 66 % |
| A, 200 repos, 1,200 cases, 5 % exposed | 96 %, 57 % and 42 % |
| B, 120 red cases and 510 red controls | standard error about 0.04; can find an AUC of about 0.63 or more |

The power runs tested only "interval excludes 1.0", without the extra "estimate 1.5 or more" rule, so the chance of a
full "predicts" at a true OR of 1.5 is lower, near one half. B is the weaker half: a true AUC of 0.55 to 0.60 will
probably end as inconclusive.

**Reported next to the main results, never deciding:** uniform weight 60; `strict@1` and `standard@1`; the second
baseline; the second label; any red attempt before merge counted as red; reverts within 7 days; without the five largest
repos; without PRs that had no checks; a plain table of exit code x verdict for cases and controls.

### 5. Order of work

1. Commit the plan and the scripts, with tests on made-up data. Push. That commit is the registration.
2. Fetch and freeze: repo list, reverts, cases, controls, checks. Commit the snapshot with its SHA-256.
3. Count exposures and do the label audit, both without the join. Commit.
4. Run the analysis once. Commit its output whatever it says.
5. Any later change goes in a "Deviations" section with its reason and is marked exploratory.

### 6. Files and rebuild

- `docs/research/261225-verdict-and-trouble-plan.md`, and later a result page beside it.
- `scripts/research/verdict_trouble.py`, a uv script with pinned versions and the subcommands `select`, `fetch`, `audit`,
  `analyse`. `analyse` reads only the snapshot and needs no network.
- Snapshot: gzip JSON Lines with repo, PR number, merge time, size, label source, and check name, workflow, app,
  conclusion and times. No logins, titles or message text. Estimated 2 to 4 MB. (weak) Above 5 MB, replace repeated
  names with a lookup table.
- **Same numbers:** exact from the snapshot. A new `fetch` gives close but not equal data, and stops working once GitHub
  deletes the checks. The result page must say so.

Check data cost about 0.8 GraphQL points per PR in the probe, so about 5,300 points for 6,600 PRs, plus about 1,100 for
controls: at least two hourly budgets. About 7 % of the probed PRs came back with empty check suites; fetch those again
one by one through REST, and report any still missing. No code from the sampled repos is run.

## Clarifications, added before any data was fetched

Choices the script (`scripts/research/`) makes where the text above is silent or ambiguous. None saw a result.

- **Counts before the join.** The red-case and red-pair thresholds of question B need the case labels, so they cannot
  be checked on checks alone. `audit` writes label-free counts; `analyse` checks those two thresholds before it
  estimates anything.
- **Sample.** The control day order is a sort by `sha256("ommascore-1:<case>:<date>")`, the case's own day included,
  cases in hash order. A dropped set releases its controls. A deleted author is not a bot. A PR whose checks cannot be
  read is dropped, not counted as "no check"; its set goes too when it was the case or fewer than two controls remain.
- **Labels.** A revert of a revert links nothing. A link to the reverting PR itself, or to a change that landed before
  its target, is ignored. `R3` takes the last `(#N)` of a title, as its regex says.
- **Checks.** A run with no `startedAt` counts only if it completed before the merge. A check with no workflow has an
  empty workflow in the weight match, and its app is the checker. Commit status history comes from REST.
- **Decision table.** The rows of B can overlap: wrong way is read first, then predicts, then adds nothing. Red PRs
  whose health is unknown are left out of B and counted.
- **Secondary results** are point estimates without intervals. "Five largest repos" is by merged-PR count; the 7-day
  variant keeps the sets whose case was reverted within 7 days.
- **Binding.** Records are judged by the binding of commit `5343496`, not by today's.

## Deviations

- **One repository left out of the sample** (2026-12-25, before any revert or check result was read). The local privacy
  check of this repository flags its public name, so it cannot be committed: 312 repositories instead of the 313 that
  `select` kept. The frozen `repos.json` is the sample; a new `select` would include the repository again.
- **How the label audit was read** (2026-12-28, before the join). An AI agent marked the 50 cases. Where the revert's
  title and body gave little, it also searched the comments and reviews of both PRs (29 cases). A case with no stated
  reason counts as "other": the plan did not say what to do with it.
- **The snapshot is plain text, not gzip** (2026-12-28, after the analysis, so that the repository's privacy check can
  read it). Names are numbers into `names.json` and check times are seconds relative to the merge; 19 MB instead of the
  estimated 2 to 4 MB. The entries are identical to the gzip snapshot the analysis read.

## Proposals about policies

Results of this study may support a written proposal, never a change to a published policy. It can speak about
`required_members`, `min_coverage` and the floor for checkers that did not run. It cannot judge `min_certainty`,
suppression days or `max_suppressed_share`, because CI data has no real confidence or suppressions.

## Risks

- **Only merged PRs are visible.** Bad red PRs were mostly fixed or never merged, and a red PR that was merged often has
  a known, harmless failure. This pushes both answers toward "adds nothing". The result is about merged PRs only.
- **A revert is not every kind of trouble.** Many teams fix forward, so some controls had trouble too. This also weakens
  any effect.
- **A pending check may show haste, not risk from missing evidence.** Auto-merge after the required checks also leaves
  others running. A positive A is an association, not a cause.
- **Popular repos only.** Results may not hold for small or private projects.
- **Weights by check name are crude.** The uniform-weight run shows how much they matter.
- **Retention.** If data disappears during the fetch, move the window start forward to the first complete week, before
  any join, and record it as a deviation.
- **The plan's author saw the marginal counts above.** They set the sample size and the limits; no association was seen.

## Studied and not taken

- Overall AUC of health against exit code as the main measure: its largest possible gain is about 0.006.
- Checks on the merge commit: they come after the decision and can trigger the revert.
- `isRequired` as the baseline: the field exists, but it was not tested, and whether it reflects the rules at merge time
  is unknown.
- Learning the weights from the data: it would test a fitted model, not OmmaScore.
- Running tools on the sampled repos to get real records: it means running untrusted code. It is the natural next study,
  in a sandbox, if this one is inconclusive.
- Treating a check that a repo usually runs but this PR lacks as `unknown`: path filters make it unreliable.

## Not verified

- Yu et al.: full text not read (the PDF could not be extracted). SZZ figures: not checked in the paper.
- How many reverts resolve to a PR; whether commit search returns all of them.
- The share of PRs with exit code 0 and a `strict@2` reject; 22 % is an upper guide, as one pending check beside passes
  of the same workflow can still be accepted.

## Sources, read 2026-12-24

- OmmaScore `docs/why-ommascore.md`, `docs/method.md`, `docs/spec.md`, decisions 0004 and 0006, `crates/import/README.md`.
- GitHub changelog 2026-10-01: <https://blog.github.com/changelog/2026-10-01-actions-retention-now-covers-checks-runs-and-statuses/>
- GitHub REST guide to checks: <https://docs.github.com/en/rest/guides/using-the-rest-api-to-interact-with-checks>
- Yu et al. 2016, abstract: <https://arxiv.org/abs/1606.00521>
- Shimagaki et al. 2016, abstract: <https://swag.uwaterloo.ca/publications/why-are-commits-being-reverted-a-comparative-study-of-industrial-and-open-source-projects.html>
- Flaky builds in GitHub Actions, abstract: <https://arxiv.org/abs/2602.02307>
- Search summaries only: SZZ on the Linux kernel <https://arxiv.org/html/2308.05060v2>; GHALogs
  <https://www.eurecom.edu/en/node/4899917>; cluster bootstrap <https://ar5iv.arxiv.org/html/2301.04527>
- GitHub GraphQL and REST APIs, probed with `gh`.
