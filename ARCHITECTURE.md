# Architecture

Not yet reviewed.

`ommascore` is a library: other tools (scanners) pass it `check-result/1` records and get
a health number and an accept/reject verdict back. It has no IO, no clock and no state. A Python checker vendors
`bindings/python/ommascore.py`, the same rules in one file. A Vue app shows a report with `bindings/vue/`, which
computes nothing.

## Context

```mermaid
flowchart LR
    accTitle: Context
    accDescr: Scanners produce records; the library turns them into health and a verdict; the CLI wraps it for shells.
    scanner["Scanner or checker [service]"] -->|"calls [Rust crate]"| core["ommascore-core [library]"]
    checker["Python checker [service]"] -->|"calls [vendored file]"| binding["ommascore.py [library]"]
    cli["ommascore CLI [binary]"] -->|"calls [Rust crate]"| core
    user(["User [person]"]) -->|"runs [CLI]"| cli
    user -->|"tries records on [browser]"| page["Docs page [static files]"]
    log["SARIF log [file]"] -->|"is read by [file or stdin]"| sarif["ommascore-sarif [binary]"]
    sarif -->|"builds records with [Rust crate]"| core
    output["Tool output [file]"] -->|"is read by [file or stdin]"| import["ommascore-import [binary]"]
    import -->|"builds records with [Rust crate]"| core
    scanner -->|"keeps its rules with [Rust crate]"| rules["ommascore-rules [library]"]
    rules -->|"builds records with [Rust crate]"| core
    app["Vue app [service]"] -->|"shows a report with [package]"| vue["ommascore-vue [library]"]
    classDef person fill:#F2E6ED,stroke:#A8558A,stroke-width:2px,color:#1B1F24
    classDef service fill:#D9EAF3,stroke:#0072B2,stroke-width:2px,color:#1B1F24
    class user person
    class scanner,core,cli,sarif,log,import,output,page,checker,binding,app,vue,rules service
```

## Containers

| Container | What |
| --- | --- |
| `crates/core` (`ommascore-core`) | the library: pure domain, no IO, no clock, no async |
| `crates/app` (`ommascore`) | the CLI: reads JSON lines, prints a verdict or diff (line or `--json`), exit 0, 1 or 2 |
| `crates/sarif` (`ommascore-sarif`) | the converter: a SARIF 2.1.0 log in, `check-result/1` JSON lines out; does not judge |
| `crates/import` (`ommascore-import`) | the converter for JUnit XML, clippy, semgrep and cargo-deny output: text in, `check-result/1` JSON lines out; does not judge |
| `crates/rules` (`ommascore-rules`) | a library for checkers: rule catalogue, policy, skips, records, fixes; only `Change::write` does IO |
| `crates/page` (`ommascore-page`) | a library: records and a policy in, one offline HTML page out; its shell and parts templates are for other reports too |
| `crates/core/policies/*.toml` | the built-in policies, compiled into the core crate |
| `bindings/python/ommascore.py` | the standard in pure Python (standard library only), one file to vendor; embeds the built-in policies byte for byte |
| `bindings/vue/` | the Vue 3 package: `OmmaVerdict` shows one `verdict-report/1`; types only mirror the schema, no verdict logic |
| `action.yml`, `scripts/action/` | the GitHub Action: downloads the attested release binaries (built by `release.yml`) and judges a records file |
| `golden/`, `schema/` | the contract: golden cases and the committed JSON Schema |
| `docs/site/` | the docs site (published to GitHub Pages): committed static pages written by `scripts/docs/site.py` from `docs/site-src/`, the README, `docs/method.md` and `docs/spec.md`; "Try it" has its own JavaScript verdict (`ommascore.js`), held to the golden cases by `docs/site-test/`; `scripts/docs/a11y/` runs axe on every page; a diagram is its SVG in a sandboxed (`allow-scripts`) frame, shaped by the generated `diagrams.css` |

## Codemap

- `crates/core/src/record.rs`: `CheckResult` and its parts, validation, derived polarity and severity label.
- `crates/core/src/health.rs`: `aggregate()`, health, coverage, critical-cap, the one-subject check; per part and per area.
- `crates/core/src/date.rs`: strict `YYYY-MM-DD` and the day count behind the suppression cap.
- `crates/core/src/verdict.rs`: `Policy` (parse, built-ins, hash), `verdict()`, the one-line report.
- `crates/core/src/report.rs`: `report()`, the verdict as data (`verdict-report/1`) with the records behind it.
- `crates/core/src/diff.rs`: `diff()`, what changed between two runs (`diff-report/1`).
- `crates/app/src/input.rs`: the CLI's options, policy, day and record files; `cli.rs` runs the commands.
- `crates/core/src/bands.rs`: score levels, severity aliases (`data/severity-aliases.toml`).
- `crates/sarif/src/convert.rs`: the SARIF mapping; `tests/convert.rs` holds its rules and golden logs of three tools.
- `crates/import/src/{junit,clippy,semgrep,deny}.rs`: one adapter per format; `tests/import.rs` runs a fixture of each.
- `crates/rules/src/`: `catalogue.rs` (entries), `config.rs` and `policy.rs` (what counts), `render.rs` and `export.rs`
  (outputs), `records.rs`, `fix.rs`, `examples.rs` (the test helper); `tests/checker.rs` is a small checker built on it.
- `crates/page/src/lib.rs`: which group a record stands in and the next step; `templates/` the layout, `texts/` the
  wording; `tests/page.rs` runs the golden cases and the hostile texts.
- `crates/core/tests/golden.rs`: runs `golden/**/*.json` and checks the schema files are current.
- `bindings/python/ommascore.py`: record, health, policy, verdict and report in Python; `tests/test_ommascore.py` runs
  the golden cases on it, `tests/test_ommascore_parity.py` compares it with the command byte for byte.

## Invariants

- The core does no IO and reads no clock: `today` is an argument.
- Integer math only in health, so every binding gets the same number.
- A `severity` label exists only on bad results; `severity` as an input key is read, never written.
- Health and a verdict are about one subject: `aggregate()` and `verdict()` refuse a mixed set, they never pool it.
- A suppression fails closed: no reason, no `added` date or a bad date means it does not hold; none outlives 90 days.
- The schema and the record type (parse, then `validate()`) accept the same records, except the two differences
  stated in `golden/README.md`; `tests/golden.rs` compares them.
- A change to a record or a rule changes `golden/` and `schema/` in the same commit (`just q-schema`).
