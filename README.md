# ommascore

OmmaScore is a checking score: an open standard for quality assurance.

Status: beta. Releases are tagged `v0.x`, so a minor version may break the API; changes are listed in
[CHANGELOG.md](CHANGELOG.md).

**[Docs: try it in your browser](https://docs.evocaslab.com/ommascore/)**

This repository is the standard as a Rust library: the `check-result/1` record and its JSON Schema, health 0-100 with
coverage and the critical-cap rule, and accept/reject verdicts from named, versioned policies (`strict@2`, `strict@1`,
`standard@1`). Pure code, no IO, no clock (`today` is an argument). The golden cases in `golden/` are the contract
every implementation must reproduce: the Rust crate and the [Python binding](#use-from-python). The
[Vue binding](#show-a-report-in-vue) shows a report; it computes nothing.

Crates: `crates/core` (`ommascore-core`, the library), `crates/app` (`ommascore`, a small CLI) and
[`crates/sarif`](crates/sarif/README.md) (`ommascore-sarif`, SARIF 2.1.0 logs to records) and
[`crates/import`](crates/import/README.md) (`ommascore-import`, JUnit, clippy, semgrep and cargo-deny output to records).
To write a checker: [`crates/rules`](crates/rules/README.md) (`ommascore-rules`) has the rule
catalogue, skips with reasons, records and fixes.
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
go unnoticed ([name them](#name-what-must-run); releases up to 0.4.0 do not print it yet). `explain` in place of `verdict` also says what would change the answer. Other commands:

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

## Name what must run

A scanner that was dropped sends no record, so a policy file can name what must be there, in `[accept]`. This reads the
hook and CI files of a repository (pre-commit, lefthook, husky, GitHub, GitLab and CircleCI) and prints such a file, with
what it could not recognise as comments:

```bash
ommascore propose-required . > ommascore.toml   # then check each name and: verdict --policy-file ommascore.toml
```

The names must equal the `checker` field of your records, so check them before use. By hand:

```toml
required_checkers = ["ruff", "gitleaks"]  # compared without a trailing version
required_checks = ["tests"]               # check ids
```

`required_members` then rejects when one of them has no `pass`, `good`, `warn` or `fail` record, also with
`required_members = "any"`. Details: [docs/spec.md](docs/spec.md#policies).

To change a few values of a built-in policy without copying it, a file can extend it; the report names the base and
each change, and whether it is looser ([rules](docs/spec.md#a-policy-that-extends-a-built-in-one)):

```toml
name = "project"
version = 1
extends = "strict@2"

[accept]
required_checkers = ["ruff", "gitleaks"]
```

## Machine-readable output

`verdict --json` prints one JSON object (`verdict-report/1`) instead of the line, with the same exit code:

```bash
echo '{"subject":"r","check":"c","outcome":"fail","weight":80,"confidence":100}' | cargo run -q -p ommascore -- verdict --json
```

It holds `verdict` (`accept` or `reject`), `subject`, `today`, the `policy` (name, version, SHA-256, looser than
default), `health`, `health_uncapped`, `coverage`, `partial`, `cap`, `suppressed_count` and `suppressed_weight_share` (the share of the
weight that active suppressions leave out of health: suppressing findings raises health, this shows it), every rule in
`rules`, and in `failed` each rule that did not hold with the records behind it. A policy may add
`max_suppressed_share = N` to `[accept]` to reject above that share, `min_checker_health = N` to ask that health of each
checker on its own, and `[score.suppression_days]` to end suppressions of serious findings sooner than 90 days
([docs/spec.md](docs/spec.md#policies)). Unknown health or coverage is `null`, never 0 or 100. Nothing is printed
when it cannot decide (exit 2). Schema: [schema/verdict-report-1.schema.json](schema/verdict-report-1.schema.json).

## Explain, SARIF, Markdown and badge

The same verdict in other forms, with the same exit code (`verdict --format line|json|explain|markdown|sarif|badge`):

```bash
cargo run -q -p ommascore -- explain results.jsonl                  # why, the records behind it, what would change it
cargo run -q -p ommascore -- verdict --format markdown results.jsonl  # a pull request comment
cargo run -q -p ommascore -- verdict --format sarif results.jsonl     # SARIF 2.1.0 of the failures, for code scanning
cargo run -q -p ommascore -- verdict --format badge results.jsonl     # a shields.io endpoint, e.g. "accept 92"
```

`explain` is `verdict --format explain`; on a reject it ends with the minimal fix, the records to make pass for an
accept. The SARIF log holds one result per record behind each failed rule and the
verdict in the run properties; an accept has no results, so read `properties.verdict`, never an empty list alone. The
badge is grey when health is unknown, never green. They are pure functions of the report in
`ommascore_core::render`. `--json` equals `--format json`; `diff` takes only a line or `--json`.

## Conformance kit

A third party checks an implementation against the golden cases with `conformance/run.py` and an adapter, see
[docs/conformance.md](docs/conformance.md):

```bash
cargo build -p ommascore
conformance/run.py --adapter "conformance/adapter_cli.py target/debug/ommascore"   # conformance: 42/42 golden cases pass
```

## Per part and per subject

A record may name its `part` (a crate, a package, a directory, a service, a file):

```bash
cargo run -q -p ommascore -- verdict --by part results.jsonl
```

prints the verdict line, then the health and coverage of each part; with `--json` they are in `parts`. The verdict stays
one for the whole subject. `verdict --by subject` takes a file with several subjects and judges each one (one line, or
with `--json` one report per line); it exits 1 when any of them is rejected.

## Health per area

One total can hide a weak area. A policy file may name the area of a check or a checker; the output then lists health
and coverage per area and names the weakest ([rules](docs/spec.md#health-per-area)):

```toml
name = "project"
version = 1
extends = "strict@2"

[areas.checkers]
"ruff" = "style"
"pytest" = "tests"
"gitleaks" = "security"
```

```bash
cargo run -q -p ommascore -- verdict --policy-file project.toml results.jsonl
```

Records the table does not name are counted under "no area given". With `--json` the report has `areas` and
`weakest_area`. The areas change no verdict.

## What changed since the last run

Known debt should not block a pipeline, and anything new should. Keep the records of a good run as the baseline:

```bash
cargo run -q -p ommascore -- diff baseline.jsonl results.jsonl
```

It prints the new failures and warnings, how many old findings are fixed, and the health and coverage of both runs, and
exits 0 (nothing new), 1 (a new failure, or something that is no longer checked) or 2 (undecidable: no new records, two
subjects, bad input). `--json` prints a `diff-report/1` object
([schema](schema/diff-report-1.schema.json)). A finding is matched by `check` and `part`, not by its evidence. A finding
that is gone is fixed only if something states a pass, and `gone` if its check ran again without one; else it is
`unverified` and rejects. A `gone` failure of a tool that also reports passes rejects too, as do a check that passed
before and has no record now (`missing_checks`) and a result that turned into `n-a` or `info` without a reason
(`no_longer_checked`). The full rules:
[specification](docs/spec.md#comparing-two-runs-diff-report1).

## Example: test-selection quality

A repo that skips tests can report each week how the skips turned out, one record per skip: a confirmed miss caps
health at 49, an unaudited skip lowers coverage. Records and the mapping:
[examples/selection-quality/](examples/selection-quality/README.md).

## Import from SARIF

Most code scanners write SARIF. `ommascore-sarif` turns such a log into records; a run that did not finish or found
nothing is never read as a pass:

```bash
cargo run -q -p ommascore-sarif -- --subject r crates/sarif/tests/fixtures/ruff.sarif | cargo run -q -p ommascore -- verdict
```

The mapping and the options: [crates/sarif/README.md](crates/sarif/README.md).

### Other formats

`ommascore-import --format junit|clippy-json|semgrep-json|cargo-deny` does the same for JUnit XML, `cargo clippy
--message-format=json`, `semgrep --json` and `cargo deny --format json check`:

```bash
cargo run -q -p ommascore-import -- --format junit --subject r crates/import/tests/fixtures/junit.xml | cargo run -q -p ommascore -- verdict
```

The mapping: [crates/import/README.md](crates/import/README.md).

## Suppressions

`suppression` holds `who`, `why`, `added`, `until`, `where` (`file:<path>`, `inline:<path:line>` or
`baseline:<file>`) and `state` (`active`, `expired`, `unused`, `no-reason`), all optional. A suppressed record leaves
health and the verdict only while the suppression holds:

- it has a non-blank `why` and an `added` date that is not after `today`;
- `today` is not after `until`, and not more than 90 days after `added` (a missing or later `until` is cut to that);
- its `state` is absent or `active`. A stored `active` never overrides the dates.

Otherwise the record counts as its outcome, and a bad one fails the `suppressions` rule of `strict@1`.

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

With Rust instead: `cargo install --locked ommascore`.

## Use as a dependency

By git tag:

```toml
ommascore-core = { git = "https://github.com/evocaslab/ommascore", tag = "v0.4.0" }
```

The command:

```bash
cargo install --locked --git https://github.com/evocaslab/ommascore ommascore
```

## Use from Python

[`bindings/python/ommascore.py`](bindings/python/ommascore.py) is the standard in one file: standard library only,
Python 3.14+, no compiled code. Copy it into your checker (vendor it) and keep the licence note in its docstring. It
gives the numbers, the report and the refusals of the Rust crate; the tests compare the two.

```python
from ommascore import OmmaScoreError, Outcome, Policy, Record, report

record = Record(subject="repo", check="readme", outcome=Outcome.FAIL, weight=80, confidence=100)
print(record.to_json_line())  # validated; the input of `ommascore verdict`
result = report([record], Policy.builtin(), today="2026-12-06")  # strict@2; a `verdict-report/1` dict
print(result["verdict"], result["health"])  # reject 0
```

Read records with `parse_records(text)`, get a `Verdict` with `verdict(records, policy, today)` (`str()` is the line
the command prints) and read a policy file with `Policy.parse(path.read_bytes().decode())`. Everything it cannot
decide raises `OmmaScoreError`. It refuses a few inputs that the Rust types also read; its docstring lists them.

## Show a report in Vue

[`bindings/vue/`](bindings/vue/README.md) is a Vue 3 component, `OmmaVerdict`, that shows the verdict, health,
coverage and rules of one `verdict-report/1` (WCAG 2.2 AA). It is not published to a registry yet.

```vue
<OmmaVerdict :report="report" />
```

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

## Use with AI agents

[`skills/ommascore/SKILL.md`](skills/ommascore/SKILL.md) tells a coding agent how to write records, run `verdict` and
read the result. It runs no scripts and needs the `ommascore` command (0.1.0 or newer) on `PATH`.

```bash
npx skills add evocaslab/ommascore
```

Or copy the folder `skills/ommascore/` into your agent's skills folder (Claude Code: `.claude/skills/`).

The machine-readable contract is the record schema ([schema/check-result-1.schema.json](schema/check-result-1.schema.json),
also `ommascore schema`; version 2, with `finding`, `location`, `fix` and
`url`: [schema/check-result-2.schema.json](schema/check-result-2.schema.json)), the [report schema](schema/verdict-report-1.schema.json) of `verdict --json`, and the exit
codes of `verdict`: 0 accept, 1 reject, 2 undecidable.

## Badge

A project that uses the record format, the severity bands or the verdict rules may show it:

![uses OmmaScore](brand/badges/uses-ommascore.svg)

```markdown
[![uses OmmaScore](https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/badges/uses-ommascore.svg)](https://docs.evocaslab.com/ommascore/)
```

## Upgrading

`v0.1.1` is the first public tag; pin a tag, not a `rev`. See [CHANGELOG.md](CHANGELOG.md): `weight` replaces `severity`
(still read as an alias, never written).

## Develop

```bash
just q-fast      # edit loop: fmt, clippy, ruff, ty on changed files
just q-schema    # rewrite the files in schema/ after a record, report or catalogue change
just q-check     # full gate: fmt, clippy -D warnings, doc, nextest + doc tests, cargo-deny, packaging, script checks, Vue
just q-clippy    # clippy only; q-test runs the tests, q-deny the supply-chain check (network)
just docs-site   # rewrite the docs site after a change to its sources, this README or the specification
just docs-site-diagrams  # redraw its diagram after a change in docs/architecture/score/ (needs evocaslab-atlas)
just docs-site-check     # the site is current and axe finds no WCAG 2.2 AA fault (Node, Chrome or Chromium)
just release-check   # on a clean main: the tag equals the `version` in Cargo.toml
just release 0.4.0   # tag v0.4.0 locally (maintainer's step); add `push` to push main and the tag
```

`just release` needs a clean `main`, that version in `Cargo.toml`, a `## [0.4.0]` section in `CHANGELOG.md` and a gate
pass for the tree (`just q-check`). With `push` it also pushes the tag.

In a new worktree, run the maintainer's `repos-prepare <worktree path>` before the first commit, where you have it:
it fetches the hooks and dependencies and compiles the workspace (`dev-flow.toml`), so the commit hooks need no
network. Hook revisions are updated by hand (`just setup-upgrade`), never by a commit.

Workflows, all on GitHub-hosted runners with actions pinned by commit SHA: `ci` runs `just q-check` on pushes to `main`
and on pull requests; `dev-flow` checks the development-flow rules (`tierline check`) on the same events; `scan` runs a static scan on pushes to `main` and on pull requests (it skips with a
notice while the hosted runner has no scanner); `nightly` runs `just q-check` on `main` every night at 01:17 UTC (`gh workflow run nightly.yml` starts it by
hand); `release` turns a pushed `vX.Y.Z` tag into a GitHub release with the attested binaries the action downloads and, once the maintainer has set up trusted
publishing, uploads the crates to crates.io ([releasing](docs/RELEASING.md), with the first upload of a new crate);
`release-build` is its build, one archive per platform, and runs alone as a dry run on a pull request that touches it.

Security reports: [SECURITY.md](SECURITY.md).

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
| `crates.io` (network) | release | required | the release asks which crates are there, then uploads (docs/RELEASING.md) |
<!-- needs:end -->

New code goes into the crates above; add an adapter crate per outside system. Lints are in the root `Cargo.toml`.

## License

Dual licensed under either the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or the MIT license
([LICENSE-MIT](LICENSE-MIT)), at your option. SPDX: `MIT OR Apache-2.0`. Documentation text is CC BY 4.0. The name is
not licensed: [TRADEMARKS.md](TRADEMARKS.md). How to contribute: [CONTRIBUTING.md](CONTRIBUTING.md).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
