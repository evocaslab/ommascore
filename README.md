<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/generated/banner-dark.svg">
  <img alt="ommascore" src="brand/generated/banner.svg" width="96">
</picture>

# ommascore

OmmaScore is a checking score: an open standard for quality assurance.

<!-- dossier:readme-badges:start -->

[![CI](https://github.com/evocaslab/ommascore/actions/workflows/ci.yml/badge.svg)](https://github.com/evocaslab/ommascore/actions/workflows/ci.yml) [![Release](https://img.shields.io/github/v/tag/evocaslab/ommascore?sort=semver&label=release)](https://github.com/evocaslab/ommascore/tags) [![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/evocaslab/ommascore/blob/HEAD/LICENSE) ![MSRV 1.100](https://img.shields.io/badge/MSRV-1.100-blue) [![Docs](https://img.shields.io/badge/docs-site-blue)](https://docs.evocaslab.com/ommascore/)

<!-- dossier:readme-badges:end -->

In practice: `ommascore` is a command that reads the results of your tests, linters and scanners and answers
**accept** or **reject**, by the same rules on every machine. It is for people who run several checks and want one
answer in which a check that did not run does not count as passed. [Try it](#quick-start); first see
[when not to use it](#do-not-use-it-if).

Status: beta. Releases are tagged `v0.x`, so a minor version may break the API; changes are listed in
[CHANGELOG.md](CHANGELOG.md).

**[Docs: try it in your browser](https://docs.evocaslab.com/ommascore/)**

This repository is the standard as a Rust library: the `check-result/1` record and its JSON Schema, health 0-100 with
coverage and the critical-cap rule, and accept/reject verdicts from named, versioned policies (`strict@2`, `strict@1`,
`standard@1`). Pure code, no IO, no clock (`today` is an argument). The golden cases in `golden/` are the contract
every implementation must reproduce: the Rust crate and the [Python binding](docs/usage.md#use-from-python). The
[Vue binding](docs/usage.md#show-a-report-in-vue) shows a report; it computes nothing.

Crates: `crates/core` (`ommascore-core`, the library), `crates/app` (`ommascore`, a small CLI) and
[`crates/sarif`](crates/sarif/README.md) (`ommascore-sarif`, SARIF 2.1.0 logs to records) and
[`crates/import`](crates/import/README.md) (`ommascore-import`, JUnit, clippy, semgrep and cargo-deny output to records).
To write a checker: [`crates/rules`](crates/rules/README.md) (`ommascore-rules`) has the rule
catalogue, skips with reasons, records and fixes. For a page a person can read:
[`crates/page`](crates/page/README.md) (`ommascore-page`).
The standard itself, independent of any code: **[specification](docs/spec.md)**.
Design: [ARCHITECTURE.md](ARCHITECTURE.md), [user stories](docs/user-stories.md).
Why it is so: [why OmmaScore](docs/why-ommascore.md), [decision records](docs/decisions/).
Name and mark: [brand](docs/brand.md) ([source](brand/brand.yaml)).
The docs site is [docs/site/](docs/site/index.html): try records and see the verdict live, how a verdict is made, the
specification. The `Pages` workflow publishes it on a merge to `main`. To open it from a clone:
`python -m http.server -d docs/site` (any static file server works), then <http://localhost:8000/>.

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

## Quick start

Linux or macOS, no Rust needed. The script downloads the latest release into `~/.local/bin`, checks its SHA-256 and,
where an authenticated `gh` is present, its build provenance ([install options](#install)):

```bash
curl -fsSL https://raw.githubusercontent.com/evocaslab/ommascore/main/scripts/install.sh | bash
```

A record says how one check of one subject went. A passing one:

```bash
echo '{"subject":"r","check":"tests","outcome":"pass","weight":80,"confidence":100}' | ommascore verdict
```

```text
verdict: accept (policy strict@2; health 100; coverage 100 %; no required checks listed)
```

The same check failing (exit code 1):

```bash
echo '{"subject":"r","check":"tests","outcome":"fail","weight":80,"confidence":100}' | ommascore verdict
```

```text
verdict: reject (policy strict@2; failed: no_fail_at - 1 active fail at weight >= 40 and confidence >= 0 [check tests]; min_health - health 0 >= 90; min_checker_health - 1 checker(s) below health 90: (no checker) 0; health 0; coverage 100 %; no required checks listed)
```

`no required checks listed` says that the policy names nothing that must run, so a scanner that was dropped would
go unnoticed ([name them](docs/usage.md#name-what-must-run); releases up to 0.4.0 do not print it yet). `explain` in place of `verdict` also says what would change the answer. Other commands:

```bash
ommascore explain-rule min_certainty  # one accept rule: why, examples, how to change it
ommascore schema     # JSON Schema of one record
ommascore schema verdict  # JSON Schema of the report `verdict --json` prints (or: schema diff)
ommascore --version  # ommascore X.Y.Z (commit[-dirty])
```

`verdict` prints one line and exits 0 (accept), 1 (reject) or 2 (undecidable). It takes at most one input file.
All records must have the same `subject`: health is one number per subject, so a mixed set is refused (exit 2), never
pooled; `--by subject` judges each subject on its own. `--today`, `suppression.added` and `suppression.until` must be real
`YYYY-MM-DD` dates, else the exit code is 2. A policy file with any looser `[accept]` or `[score]` setting than
`strict@2` (the default) is marked "looser than default".

## Try it on a linter's output

`ommascore-sarif` turns a SARIF log, which many linters and scanners can write, into records. Here the linter is
[ruff](https://docs.astral.sh/ruff/), run through [uv](https://docs.astral.sh/uv/), in a folder whose only file,
`app.py`, has an unused `import os`:

```bash
uvx ruff@0.14.0 check --output-format sarif . > ruff.sarif
ommascore-sarif --subject demo ruff.sarif > results.jsonl
ommascore verdict results.jsonl
```

```text
verdict: reject (policy strict@2; failed: no_fail_at - 1 active fail at weight >= 40 and confidence >= 0 [check F401]; min_health - health 0 >= 90; min_checker_health - 1 checker(s) below health 90: ruff 0; health 0; coverage 100 %; no required checks listed)
```

The `ruff` command exits 1 because it found something; in a `set -e` script, allow that. `ommascore explain
results.jsonl` lists the file and line of each finding and what would turn the answer to accept.

**A run with no findings is rejected too.** A SARIF log with no results does not say that anything was checked, so
`ommascore-sarif` writes one `unknown` record, and `strict@2` rejects it (coverage 0 %). Where you know the tool did
check your files, write the pass yourself from its exit code:

```bash
uvx ruff@0.14.0 check . && echo '{"subject":"demo","check":"lint","outcome":"pass","weight":55,"confidence":100}' > results.jsonl
ommascore verdict results.jsonl
```

```text
verdict: accept (policy strict@2; health 100; coverage 100 %; no required checks listed)
```

## Do not use it if

- You have one tool and one question. Its exit code already answers it.
- Failing the CI job when any tool fails is enough for you. That is the usual alternative, it needs nothing new, and it
  is the better choice until you need weights, suppressions that expire or "did not run" told apart from "passed".
- You want a server that analyses the code itself and keeps dashboards: look at SonarQube and its quality gates.
  `ommascore` analyses nothing; it only judges records that other tools produce.
- You cannot trust whoever writes the records: each record names its own weight and confidence.

Other tools and when to pick one instead: [WHY.md](WHY.md). Scoring systems, sources and weaknesses:
[why OmmaScore](docs/why-ommascore.md).

## Install

`scripts/install.sh` installs `ommascore`, `ommascore-sarif` and `ommascore-import` on Linux (x86_64, arm64) and macOS
(Apple Silicon; Intel from 0.5.0). Windows: take the archive from the
[releases page](https://github.com/evocaslab/ommascore/releases). Pin a version with
`... | bash -s -- v0.4.0`, and set `OMMASCORE_INSTALL_DIR` for another folder. Each archive has a signed build provenance
attestation; the script checks it with `gh` when that is signed in, and says so when it checked the SHA-256 only. By
hand:

```bash
gh attestation verify ommascore-v0.4.0-x86_64-unknown-linux-musl.tar.gz --repo evocaslab/ommascore
```

With Rust instead: `cargo install --locked ommascore ommascore-sarif ommascore-import`.

## In CI

The [action](action.yml) downloads the release binary (Linux x64 and arm64, macOS, Windows x64), checks its
build provenance and judges a records file; no Rust toolchain. The job fails on reject and on undecidable:

```yaml
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - run: ./my-checker > results.jsonl
      - uses: evocaslab/ommascore@<full commit SHA> # v0.4.0
        with:
          records: results.jsonl
          # baseline: baseline.jsonl  # then only what is new rejects
```

Other inputs: `policy`, `policy-file`, `by`, `today`, `version`. Outputs: `verdict` (`accept`, `reject`,
`undecidable`) and `exit-code`. The line also goes to the job summary, and `ommascore` and `ommascore-sarif` stay on
`PATH` for later steps.

## Everything else

In [docs/usage.md](docs/usage.md):

- [naming what must run](docs/usage.md#name-what-must-run) and extending a built-in policy;
- [JSON](docs/usage.md#machine-readable-output), [explain, SARIF, Markdown and badge](docs/usage.md#explain-sarif-markdown-and-badge)
  output, verdicts [per part](docs/usage.md#per-part-and-per-subject) and [per area](docs/usage.md#health-per-area);
- [what changed since the last run](docs/usage.md#what-changed-since-the-last-run) and
  [suppressions](docs/usage.md#suppressions);
- [import from SARIF](docs/usage.md#import-from-sarif), JUnit, clippy, semgrep and cargo-deny;
- use [from Rust](docs/usage.md#use-as-a-dependency), [Python](docs/usage.md#use-from-python),
  [Vue](docs/usage.md#show-a-report-in-vue) or [AI agents](docs/usage.md#use-with-ai-agents);
- the [conformance kit](docs/usage.md#conformance-kit), the [badge](docs/usage.md#badge) and
  [upgrading](docs/usage.md#upgrading).

## Use with AI agents

[`skills/ommascore/SKILL.md`](skills/ommascore/SKILL.md) tells a coding agent how to write records, run `verdict` and
read the result. It needs the `ommascore` command (0.1.0 or newer) on `PATH`.

```bash
npx skills add evocaslab/ommascore
```

The `--json` report, the record schemas and the exit codes: [docs/usage.md](docs/usage.md#use-with-ai-agents).

## How this is built

Most of this code and documentation is written by AI coding agents (Claude Code and others) under the maintainer's
direction. Changes pass the repository's automated checks before they land: tests, lints, secret and dependency scans.
Not every line is reviewed by a person. The working rules are in [AGENTS.md](AGENTS.md).

## Develop

`just q-check` is the full gate. The other recipes, releases and the CI workflows:
[CONTRIBUTING.md](CONTRIBUTING.md#develop). Security reports: [SECURITY.md](SECURITY.md).

## Needs

Generated from `needs.yaml` (`needs render`).

<!-- needs:begin (generated by scripts/needs.py render; do not edit) -->
| Need | Contexts | Level | Why |
| --- | --- | --- | --- |
| `git` (tool) | develop, ci, release | required | version control and worktrees |
| `uv` (tool) | develop, test, ci | required | runs the Python tools, helper scripts and the hooks |
| `python` (tool) | develop, test, ci | required | the interpreter uv installs for the packages and scripts |
| `just` (tool) | develop, test, ci, release | required | every command is a recipe |
| `prek` (tool) | develop | required | runs the gate hooks (.pre-commit-config.yaml) |
| `gh` (tool) | develop, release | required | pull requests, issues and the template clones |
| `node` (tool) | develop, ci | required | the docs page tests, the Vue binding and the markdownlint hook run on Node |
| `pnpm` (tool) | develop, test, ci | required | installs and checks the Vue binding (the gate's vue stage) |
| `chromium` (tool) | develop, test, ci | required | the accessibility check of the docs site runs in Google Chrome or Chromium (CHROME_BIN names another) |
| `evocaslab-atlas` (tool) | develop | optional | renders the diagrams of the docs site (just docs-site-diagrams) |
| `tmux` (tool) | develop | optional | hosts the Claude Code sessions (just cc-1) |
| `claude` (tool) | develop | optional | Claude Code is the agent that works in this repo |
| `cargo` (tool) | develop, test, ci, release | required | builds and checks the Rust workspace |
| `cargo-nextest` (tool) | develop, test, ci | required | runs the Rust tests (just q-test) |
| `cargo-deny` (tool) | develop, ci, release | required | advisories, licenses, bans and sources of the Rust dependencies (just q-deny) |
| `pypi.org,files.pythonhosted.org,github.com,index.crates.io,static.crates.io` (network) | develop, test, ci, release | required | uv sync, cargo fetch, the hook repos and the cargo-deny advisory database are fetched on first use |
| `api.github.com` (network) | develop | optional | the research script fetches public check data (scripts/research/verdict_trouble.py) |
| `crates.io` (network) | release | required | the release asks which crates are there, then uploads (docs/RELEASING.md) |
<!-- needs:end -->

New code goes into the crates above; add an adapter crate per outside system. Lints are in the root `Cargo.toml`.

## License

Dual licensed under either the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or the MIT license
([LICENSE-MIT](LICENSE-MIT)), at your option. SPDX: `MIT OR Apache-2.0`. Documentation text is CC BY 4.0. The name is
not licensed: [TRADEMARKS.md](TRADEMARKS.md). How to contribute: [CONTRIBUTING.md](CONTRIBUTING.md).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
