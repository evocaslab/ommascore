# Why ommascore

Several tests, linters and scanners leave you with different log formats and different ideas of "pass". A check that
crashed or never ran can look like a check that found nothing. `ommascore` reads one record per check and gives one
answer, `accept` or `reject`, with health and coverage, by a named and versioned policy.

## In plain words

OmmaScore turns the results of many separate checks into one honest answer: "good enough to accept, or not".

Think of the checklist before a long car trip. Someone looks at the tyres, the oil and the lights, and for each item
writes down "fine", "broken" or "did not look". Some items matter more than others: a flat tyre matters more than a
dirty window. A "did not look" is never counted as "fine"; it only tells you how much of the car was really looked at.
You then say: go if nothing important is broken and enough of the car was checked. Anyone who gets the same checklist
on the same day must reach the same answer.

A tiny example, with three checks: the tests passed (weight 60), the linter found a problem (weight 40), and the
security scan did not run (weight 60). Health is the credit of the checks that ran: 60 of 100, because the passed
checks bring 60 and the failed one brings none. Coverage is how much of the weight was really checked: 63 %, because
the scan that did not run is not counted as a pass. The default policy rejects this: there is a failure, health is
under 90 and coverage is under 80.

Where the analogy breaks:

- Whoever writes a record also picks its weight and confidence. OmmaScore does not know what really matters; it only
  makes the arithmetic fair and the same everywhere.
- A check that is dropped from the pipeline and writes no record at all leaves no trace in a single run. `diff`
  against an earlier run rejects it (`missing_checks`); a lone `verdict` can only when the policy names what must run
  (`required_checkers`), which no built-in policy can do for you.
- One number hides where the problem is. The report names the failed rules and records; read them, not only the number.

Why OmmaScore, its trade-offs, and comparison with other scoring systems: [docs/why-ommascore.md](docs/why-ommascore.md).

## When not to use it

- You have one tool and one question. Its exit code already answers it.
- Failing the CI job when any tool fails is enough for you. That is the usual alternative, it needs nothing new, and it
  is the better choice until you need weights, suppressions that expire or "did not run" told apart from "passed".
- You want a tool or server that analyses the code, runs your linters, comments on pull requests or keeps dashboards:
  look at SonarQube and its quality gates. `ommascore` analyses nothing; it only judges records that other tools produce.
- You cannot trust whoever writes the records: each record names its own weight and confidence.

## Compared with

Checked on 2026-12-31.

| Alternative | Best at | Pick it instead when |
| --- | --- | --- |
| [Conftest](https://github.com/open-policy-agent/conftest) | Your own rules, in Rego, over structured configuration data | The question is about the content of files, and you want to write the rules yourself |
| [sarif-tools](https://github.com/microsoft/sarif-tools) | Summaries, diffs, trends and an exit code by severity (`--check`) for SARIF files | All your checks write SARIF and a severity limit is enough. A SARIF file without results passes |
| [reviewdog](https://github.com/reviewdog/reviewdog) | Posting linter findings on the changed lines of a pull request; `-fail-level` sets the exit code | You want review comments, not one verdict over all checks |
| [Gavel](https://github.com/gavelcode/gavel) | A quality gate for Bazel monorepos: it runs analyzers and blocks on new findings and coverage drops (alpha) | Your repository builds with Bazel and you want one tool to run the analyzers and judge them |
| [Allure Report 3 quality gate](https://allurereport.org/docs/quality-gate/) | Limits on failed tests, test count and success rate next to a test report | Only test results decide, and you want to read them in a report |
| [SonarQube quality gates](https://docs.sonarsource.com/sonarqube-server/quality-standards-administration/managing-quality-gates/introduction-to-quality-gates) | A server that analyses code and passes or fails it by conditions | You want the analysis itself, with dashboards, and can run a server |

Running every check and failing the job on any non-zero exit needs no extra tool. Do that while it is enough.

Two parts are why `ommascore` exists: a check that could not decide is never a pass and lowers coverage, and the verdict
is a pure calculation, so the same records, policy and day give the same answer. The tools above work well before it:
their output can become records, as SARIF or through a small adapter.

A comparison with other scoring systems, and the weak points of this one, are in
[docs/why-ommascore.md](docs/why-ommascore.md).

## What stays out

It judges records and compares two runs, as text or `--json`, and converts SARIF, JUnit, clippy, semgrep and cargo-deny
output into records. Analysing code, running the checks, posting review comments and hosting a dashboard belong to other
tools.

## Sources

Opened on 2026-12-31:

- Conftest: its [README](https://github.com/open-policy-agent/conftest) and
  [parser list](https://github.com/open-policy-agent/conftest/tree/master/parser).
- sarif-tools: its [README](https://github.com/microsoft/sarif-tools) and the
  [code of `--check`](https://github.com/microsoft/sarif-tools/blob/main/sarif/cmdline/main.py), which counts issues
  only, so no results means exit 0.
- reviewdog: its [README](https://github.com/reviewdog/reviewdog), "Exit codes".
- Gavel: its [README](https://github.com/gavelcode/gavel).
- Allure Report 3: [Quality Gate](https://allurereport.org/docs/quality-gate/).
- SonarQube: [Understanding quality gates](https://docs.sonarsource.com/sonarqube-server/quality-standards-administration/managing-quality-gates/introduction-to-quality-gates).

The candidates came from web research and from GitHub repository searches for "quality gate sarif", "quality-gate junit sarif", "sarif gate"
and "test results quality gate cli". Only pages that were opened are
listed. Other tools may exist.
