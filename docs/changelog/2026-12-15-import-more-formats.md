# feat/import-more-formats

- New crate `ommascore-import` and binary of the same name: `--format junit|clippy-json|semgrep-json|cargo-deny` turns
  the output of a tool into `check-result/1` records (see [crates/import/README.md](../../crates/import/README.md)).
  A run that did not finish is an `error`, a run that found nothing is one `unknown` (a `pass` only with
  `--clean-pass`), and input that is not the format is refused with exit 2.
- Each reader has a fixture from a real run and a golden test. The release workflow builds and packs the new binary.
