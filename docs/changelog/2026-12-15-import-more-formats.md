# claude/fill-261213-import-more-formats

- `ommascore-import` (new crate and binary): JUnit XML, `cargo clippy --message-format=json`, `semgrep --json` and
  `cargo deny --format json check` become `check-result/1` records. Input that is not the format is refused (exit 2,
  nothing on stdout); a run that did not finish is an `error` record and a run that found nothing an `unknown` one.
  Each format has a fixture and a test (`crates/import/tests/import.rs`). Ships in the release archives.
- Closes `B-261213-import-more-formats`.
