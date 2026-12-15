# ommascore-import

Reads the output of a tool and writes [OmmaScore](https://github.com/evocaslab/ommascore) `check-result/1` records,
one JSON line each. It never runs a tool and never judges: pipe it into `ommascore verdict`.

```bash
ommascore-import --format junit --subject my-repo results.xml | ommascore verdict
```

From a clone: `cargo run -q -p ommascore-import -- --format junit --subject my-repo results.xml`.

`--format` is `junit`, `clippy-json`, `semgrep-json` or `cargo-deny`; `--subject` is required. Without a file name (or
with `-`) the input is read from stdin. Exit codes: 0 converted; 2 not converted (the input is not that format, bad
usage), with nothing on stdout. As a library: `ommascore_import::convert(format, input, &Options { subject, clean_pass })`.

## Silence is never a pass

| The output says | Record |
| --- | --- |
| a run that did not finish (no `build-finished`, no `summary`, no `results` array) | `error`, check `<format>.run` |
| a tool error (semgrep `errors[]` of level `error`) | `error`, check `<format>.error` |
| a skipped file (semgrep, other levels) | `unknown`, check `<format>.skipped` |
| a run that found nothing | one `unknown`, check `<format>.no-findings` |
| a result that cannot be read (no rule id, unknown severity) | `error` |

`--clean-pass` turns "found nothing" into one `pass`, check `<format>.run`, only for a run that finished and looked at
something. A `pass` otherwise comes only from a JUnit test that passed.

## Formats

| Format | Input | Check | Outcome and weight |
| --- | --- | --- | --- |
| `junit` | JUnit XML, `<testsuites>` or `<testsuite>` (pytest, nextest, Maven, Gradle) | `classname::name` | no result element: pass 50; `failure`: fail 70; `error`: error 70; `skipped`: unknown 40; `flakyFailure`, `flakyError`: warn 25 |
| `clippy-json` | `cargo clippy --message-format=json` | the lint code (`clippy::ptr_arg`), `rustc.error` | error: fail 80; warning: fail 55; the same lint at the same place counts once |
| `semgrep-json` | `semgrep --json` | the rule id | ERROR, HIGH, CRITICAL: fail 80; WARNING, MEDIUM: fail 55; INFO, LOW: warn 25; INVENTORY, EXPERIMENT: info 0 |
| `cargo-deny` | `cargo deny --format json check` | `cargo-deny.<code>` | error: fail 80; warning: fail 55; note: warn 25 |

The part of a record is the file (`path:line`) for clippy and semgrep, the dependency (`name@version`) for cargo-deny,
and the `file` attribute for JUnit when the report has one. Semgrep confidence follows its `confidence` metadata (HIGH
90, MEDIUM 65, LOW 35); a finding the code marks as ignored is still counted, and the evidence says so.

Each reader has a fixture of a real run in `tests/fixtures/` and a golden file next to it (`UPDATE_GOLDEN=1 cargo test
-p ommascore-import` rewrites them; read the diff). Running the tools belongs in the scanner repo, not here.
