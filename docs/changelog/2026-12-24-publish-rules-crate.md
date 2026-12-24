# 2026-12-24: `claude/publish-rules-crate`

- `ommascore-rules` may be uploaded to crates.io: no `publish = false`, both licence texts, no tests in the package.
- The `publish` job skips a crate whose version is already on crates.io, uploads only crates that exist there and names
  a new crate in a warning with the commands of its first upload. A registry that does not answer fails the job
  (`scripts/release/crates-plan.sh`).
- Added [RELEASING.md](../RELEASING.md): how a release is cut, and the first upload of a new crate.
- `CHANGELOG.md`: the entries of `ommascore-rules` moved into 0.4.0, which is not tagged yet.
