# 2026-12-24: `claude/publish-rules-crate`

- `ommascore-rules` may be uploaded to crates.io: no `publish = false`, both licence texts, no tests in the package.
- The `publish` job skips a crate whose version is already on crates.io, uploads the others by trusted publishing and
  creates new crates with the temporary secret `CARGO_REGISTRY_TOKEN` of the environment `crates-io`. A new crate
  without that secret, or a registry that does not answer, fails the job before any upload
  (`scripts/release/crates-plan.sh`). Packages are built in a job of their own without
  access to a token.
- The gate has the stage `rust-package`: `cargo publish --dry-run` of the whole workspace.
- Added [RELEASING.md](../RELEASING.md): how a release is cut, and the first upload of a new crate.
- `CHANGELOG.md`: the entries of `ommascore-rules` moved into 0.4.0, which is not tagged yet.
