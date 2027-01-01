# Using ommascore

What comes after the [Quick start](../README.md#quick-start-): the policy, the output forms, the importers,
the bindings and the badge. The rules themselves are in the [specification](spec.md).

The commands use the installed programs ([install](../README.md#install-)). This page follows `main`, which can be ahead
of the latest release: 0.4.0 has no `propose-required` command, no `--format html` and refuses an `[areas]` table. From a clone,
`cargo run -q -p ommascore --` in place of `ommascore` runs the code of `main`.

## Install options

`scripts/install.sh` installs `ommascore`, `ommascore-sarif` and `ommascore-import` on Linux (x86_64, arm64) and macOS
(Apple Silicon; Intel from 0.5.0) into `~/.local/bin`. Windows: take the archive from the
[releases page](https://github.com/evocaslab/ommascore/releases). Pin a version with
`... | bash -s -- v0.4.0`, and set `OMMASCORE_INSTALL_DIR` for another folder. Each archive has a signed build provenance
attestation; the script checks it with `gh` when that is signed in, and says so when it checked the SHA-256 only. By
hand:

```bash
gh attestation verify ommascore-v0.4.0-x86_64-unknown-linux-musl.tar.gz --repo evocaslab/ommascore
```

With Rust instead: `cargo install --locked ommascore ommascore-sarif ommascore-import`.

## Commands and exit codes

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

## In CI

The [action](../action.yml) downloads the release binary (Linux x64 and arm64, macOS, Windows x64), checks its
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
`required_members = "any"`. Details: [docs/spec.md](spec.md#policies).

To change a few values of a built-in policy without copying it, a file can extend it; the report names the base and
each change, and whether it is looser ([rules](spec.md#a-policy-that-extends-a-built-in-one)):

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
echo '{"subject":"r","check":"c","outcome":"fail","weight":80,"confidence":100}' | ommascore verdict --json
```

It holds `verdict` (`accept` or `reject`), `subject`, `today`, the `policy` (name, version, SHA-256, looser than
default), `health`, `health_uncapped`, `coverage`, `partial`, `cap`, `suppressed_count` and `suppressed_weight_share` (the share of the
weight that active suppressions leave out of health: suppressing findings raises health, this shows it), every rule in
`rules`, and in `failed` each rule that did not hold with the records behind it. A policy may add
`max_suppressed_share = N` to `[accept]` to reject above that share, `min_checker_health = N` to ask that health of each
checker on its own, and `[score.suppression_days]` to end suppressions of serious findings sooner than 90 days
([docs/spec.md](spec.md#policies)). Unknown health or coverage is `null`, never 0 or 100. Nothing is printed
when it cannot decide (exit 2). Schema: [schema/verdict-report-1.schema.json](../schema/verdict-report-1.schema.json).

## Explain, SARIF, Markdown and badge

The same verdict in other forms, with the same exit code (`verdict --format line|json|explain|markdown|sarif|badge|html`):

```bash
ommascore explain results.jsonl                  # why, the records behind it, what would change it
ommascore verdict --format markdown results.jsonl  # a pull request comment
ommascore verdict --format sarif results.jsonl     # SARIF 2.1.0 of the failures, for code scanning
ommascore verdict --format badge results.jsonl     # a shields.io endpoint, e.g. "accept 92"
ommascore verdict --format html results.jsonl > report.html  # a page for a person
```

`explain` is `verdict --format explain`; on a reject it ends with the minimal fix, the records to make pass for an
accept. The SARIF log holds one result per record behind each failed rule and the
verdict in the run properties; an accept has no results, so read `properties.verdict`, never an empty list alone. The
badge is grey when health is unknown, never green; under `--by subject` its `label` names the subject. They are pure
functions of the report in `ommascore_core::render`. `--json` equals `--format json`; `diff` takes only a line or `--json`.

### A page for a person

`--format html` prints one file that opens offline, on a phone, in light and dark, with no script. It says first whether
the subject is accepted, why, and which checks to fix. A check that did not run or could not tell stands under "No
answer", never under "Passed". It takes one subject, so not with `--by`. How it is built: [crates/page](../crates/page/README.md).

## Conformance kit

A third party checks an implementation against the golden cases with `conformance/run.py` and an adapter, see
[docs/conformance.md](conformance.md):

```bash
cargo build -p ommascore
conformance/run.py --adapter "conformance/adapter_cli.py target/debug/ommascore"   # conformance: 43/43 golden cases pass
```

## Per part and per subject

A record may name its `part` (a crate, a package, a directory, a service, a file):

```bash
ommascore verdict --by part results.jsonl
```

prints the verdict line, then the health and coverage of each part; with `--json` they are in `parts`. The other formats
show no parts and refuse `--by part` (exit 2). The verdict stays one for the whole subject. `verdict --by subject` takes a file with several subjects and judges each one (one line, or
with `--json` one report per line; with `--format sarif` one log with a run per subject); it exits 1 when any of them is
rejected.

## Health per area

One total can hide a weak area. A policy file may name the area of a check or a checker; the output then lists health
and coverage per area and names the weakest ([rules](spec.md#health-per-area)):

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
ommascore verdict --policy-file project.toml results.jsonl
```

Records the table does not name are counted under "no area given". With `--json` the report has `areas` and
`weakest_area`. The areas change no verdict.

## What changed since the last run

Known debt should not block a pipeline, and anything new should. Keep the records of a good run as the baseline:

```bash
ommascore diff baseline.jsonl results.jsonl
```

It prints the new failures and warnings, how many old findings are fixed, and the health and coverage of both runs, and
exits 0 (nothing new), 1 (a new failure, or something that is no longer checked) or 2 (undecidable: no new records, two
subjects, bad input). `--json` prints a `diff-report/1` object
([schema](../schema/diff-report-1.schema.json)). A finding is matched by `check` and `part`, not by its evidence. A finding
that is gone is fixed only if something states a pass, and `gone` if its check ran again without one; else it is
`unverified` and rejects. A `gone` failure of a tool that also reports passes rejects too, as do a check that passed
before and has no record now (`missing_checks`) and a result that turned into `n-a` or `info` without a reason
(`no_longer_checked`). The full rules:
[specification](spec.md#comparing-two-runs-diff-report1).

## Example: test-selection quality

A repo that skips tests can report each week how the skips turned out, one record per skip: a confirmed miss caps
health at 49, an unaudited skip lowers coverage. Records and the mapping:
[examples/selection-quality/](../examples/selection-quality/README.md).

## Import from SARIF

Most code scanners write SARIF. `ommascore-sarif` turns such a log into records; a run that did not finish or found
nothing is never read as a pass:

```bash
ommascore-sarif --subject r crates/sarif/tests/fixtures/ruff.sarif | ommascore verdict
```

The mapping and the options: [crates/sarif/README.md](../crates/sarif/README.md).

### Other formats

`ommascore-import --format junit|clippy-json|semgrep-json|cargo-deny` does the same for JUnit XML, `cargo clippy
--message-format=json`, `semgrep --json` and `cargo deny --format json check`:

```bash
ommascore-import --format junit --subject r crates/import/tests/fixtures/junit.xml | ommascore verdict
```

The mapping: [crates/import/README.md](../crates/import/README.md).

## Suppressions

`suppression` holds `who`, `why`, `added`, `until`, `where` (`file:<path>`, `inline:<path:line>` or
`baseline:<file>`) and `state` (`active`, `expired`, `unused`, `no-reason`), all optional. A suppressed record leaves
health and the verdict only while the suppression holds:

- it has a non-blank `why` and an `added` date that is not after `today`;
- `today` is on or before the earlier of `until` (if present) and `added` plus the policy's duration cap. The
  default policy, `strict@2`, caps critical findings at 7 days, high at 30, medium at 60, and low and info at 90;
- its `state` is absent or `active`. A stored `active` never overrides the dates.

Otherwise the record counts as its outcome, and a bad one fails the `suppressions` rule of `strict@2`.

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

[`bindings/python/ommascore.py`](../bindings/python/ommascore.py) is the standard in one file: standard library only,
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

[`bindings/vue/`](../bindings/vue/README.md) is a Vue 3 component, `OmmaVerdict`, that shows the verdict, health,
coverage and rules of one `verdict-report/1` (WCAG 2.2 AA). It is not published to a registry yet.

```vue
<OmmaVerdict :report="report" />
```

## Use with AI agents

[`skills/ommascore/SKILL.md`](../skills/ommascore/SKILL.md) tells a coding agent how to write records, run `verdict` and
read the result. It runs no scripts and needs the `ommascore` command (0.1.0 or newer) on `PATH`.

```bash
npx skills add evocaslab/ommascore
```

Or copy the folder `skills/ommascore/` into your agent's skills folder (Claude Code: `.claude/skills/`).

The machine-readable contract is the record schema ([schema/check-result-1.schema.json](../schema/check-result-1.schema.json),
also `ommascore schema`; version 2, with `finding`, `location`, `fix` and
`url`: [schema/check-result-2.schema.json](../schema/check-result-2.schema.json)), the [report schema](../schema/verdict-report-1.schema.json) of `verdict --json`, and the exit
codes of `verdict`: 0 accept, 1 reject, 2 undecidable.

## Badge

A project that uses the record format, the severity bands or the verdict rules may show it:

![uses OmmaScore](../brand/badges/uses-ommascore.svg)

```markdown
[![uses OmmaScore](https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/badges/uses-ommascore.svg)](https://docs.evocaslab.com/ommascore/)
```

## Crates and bindings

This repository is the standard as a Rust library: the `check-result/1` record and its JSON Schema, health 0-100 with
coverage and the critical-cap rule, and accept/reject verdicts from named, versioned policies (`strict@2`, `strict@1`,
`standard@1`). Pure code, no IO, no clock (`today` is an argument). The golden cases in `golden/` are the contract
every implementation must reproduce: the Rust crate and the [Python binding](#use-from-python). The
[Vue binding](#show-a-report-in-vue) shows a report; it computes nothing.

Crates: `crates/core` (`ommascore-core`, the library), `crates/app` (`ommascore`, a small CLI),
[`crates/sarif`](../crates/sarif/README.md) (`ommascore-sarif`, SARIF 2.1.0 logs to records) and
[`crates/import`](../crates/import/README.md) (`ommascore-import`, JUnit, clippy, semgrep and cargo-deny output to records).
To write a checker: [`crates/rules`](../crates/rules/README.md) (`ommascore-rules`) has the rule
catalogue, skips with reasons, records and fixes. For a page a person can read:
[`crates/page`](../crates/page/README.md) (`ommascore-page`).

## Upgrading

`v0.1.1` is the first public tag; pin a tag, not a `rev`. See [CHANGELOG.md](../CHANGELOG.md): `weight` replaces `severity`
(still read as an alias, never written).
