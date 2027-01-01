<img alt="ommascore" src="https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/generated/banner.svg" width="96">

# ommascore-import

Turns the output of four tools into [OmmaScore](https://github.com/evocaslab/ommascore) `check-result/1` records, one
JSON line each. (SARIF has its own crate, `ommascore-sarif`.) The tool is run elsewhere: this crate only reads text.

```bash
ommascore-import --format junit --subject my-repo report.xml | ommascore verdict
cargo clippy --message-format=json 2>/dev/null | ommascore-import --format clippy-json --subject my-repo | ommascore verdict
```

From a clone: `cargo run -q -p ommascore-import -- --format junit --subject r report.xml`.

`--format` is `junit`, `clippy-json`, `semgrep-json` or `cargo-deny`; `--subject` is required. Without a file name
(or with `-`) the input is read from stdin. Exit codes: 0 converted; 2 not converted (not that format, bad usage),
with nothing on stdout, so `ommascore verdict` then rejects an empty input. The converter does not judge.

As a library: `ommascore_import::convert(Format::Junit, text, "my-repo")`.

`--record 2` (library: `convert_2`) writes [`check-result/2`](https://github.com/evocaslab/ommascore/blob/main/docs/spec.md#version-2-check-result2) records: the
line goes to `location` and the part is the file, so `diff` keeps a finding when lines move; `finding`, `fix` and
`url` are filled where the tool states them (clippy `help`, semgrep `extra.fix`, `extra.fingerprint` and
`metadata.source`, cargo-deny `advisory`, JUnit `line`). Use it only when every reader of the records knows version 2
(an older one refuses the whole input), and write the baseline again when you switch.

## Silence is never a pass

| Format | The input says | Record |
| --- | --- | --- |
| all | not the format, or a line that is not JSON | refused, no records |
| junit | no `testcase` | one `unknown`, check `junit.no-tests` |
| junit | a test case without a name | `error`, check `junit.unreadable-testcase` |
| junit | a suite reports more errors and failures than its test cases carry, also with no test case | `error`, check `junit.suite-error` |
| clippy-json | no `build-finished` line | `error`, check `clippy.run` |
| clippy-json | `build-finished` with `success: false` | `error`, check `clippy.run` |
| clippy-json | no finding | one `unknown`, check `clippy.no-findings` |
| semgrep-json | each entry of `errors` | `error`, check `semgrep.error` |
| semgrep-json | no result and no error | one `unknown`, check `semgrep.no-results` |
| semgrep-json | a result without `check_id` or with an unknown severity | `error` |
| cargo-deny | no `summary` line | `error`, check `deny.run` |
| cargo-deny | no diagnostic | one `unknown`, check `deny.no-findings` |

A tool that found nothing cannot tell which checks it ran, so by default only a JUnit test case that ran and passed is
a `pass`. When you know the run is a real gate, `--clean-pass` (library: `convert_with(.., true)`) turns a finished run
that found nothing into one `pass` (check `clippy.run`, `semgrep.run` or `deny.run`), and writes the same `pass` next to
the findings of a finished run, so `diff` can call a finding that is later missing fixed. It never applies to a run that
did not finish, a tool error, a semgrep run whose `paths.scanned` is empty, or a JUnit report with no test.

## Mapping

| Format | check | outcome and weight | part |
| --- | --- | --- | --- |
| junit | `classname.name` (or `name`) | `failure` fail, `error` error, `skipped` unknown (did not run), `flakyFailure` / `flakyError` warn 25 (passed after a retry), else pass; weight 60, confidence 100 | `file` attribute |
| clippy-json | the lint code (`clippy::needless_return`) | With a code, `error` gives fail 80 and `warning` gives fail 55. Without a code, `error` gives `clippy.compile` (error 80) and `warning` gives `clippy.warning` (fail 55). Notes, help and "N warnings emitted" are skipped. Confidence 90 | primary span `file:line` |
| semgrep-json | `check_id` | `ERROR`/`HIGH`/`CRITICAL` fail 80, `WARNING`/`MEDIUM` fail 55, `INFO`/`LOW` warn 25, `INVENTORY`/`EXPERIMENT` info 0; confidence from `metadata.confidence` (HIGH 80, MEDIUM 65, LOW 35, else 70) | `path:line` |
| cargo-deny | diagnostic `code` (`vulnerability`, `banned`, ...) | `error` fail 80, `warning` warn 40, `note` info 0; `help` is skipped; confidence 90 | the first graph's crate, `name version` |

`checker` is `junit-xml`, `clippy`, `semgrep <version>` or `cargo-deny`. `evidence` is the first line of the message,
cut to 200 characters.
