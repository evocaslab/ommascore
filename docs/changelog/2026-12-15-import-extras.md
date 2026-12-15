# claude/fill-261215-import-extras

- `ommascore-import`: `--clean-pass` (library `convert_with(.., true)`) turns a finished clippy, semgrep or cargo-deny
  run that found nothing into one `pass` (`clippy.run`, `semgrep.run`, `deny.run`) instead of one `unknown`. Never for
  an unfinished run, a tool error, a semgrep run with no scanned file, or a JUnit report with no test.
- JUnit `flakyFailure` / `flakyError` give a `warn` (weight 25, "passed after a retry"); a report cut off inside an
  element is refused (tested).
- Semgrep severities `HIGH`/`CRITICAL`, `MEDIUM`, `LOW`, `INVENTORY`/`EXPERIMENT` are mapped; an unknown one stays an
  `error` record.
- Golden `*.records.jsonl` files per fixture (`UPDATE_GOLDEN=1` rewrites them), and tests for all of the above.
- Closes `B-261215-import-extras-from-superseded-branch`.
