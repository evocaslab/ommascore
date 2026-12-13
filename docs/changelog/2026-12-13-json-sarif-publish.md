# feat/json-sarif-publish

- `verdict --json` prints `verdict-report/1`; `schema verdict` prints its schema; golden cases in `golden/report/`.
- `--help` prints the usage and exits 0.
- New crate `ommascore-sarif`: SARIF 2.1.0 logs to `check-result/1` records.
- Built-in policies moved into `crates/core/policies/`.
