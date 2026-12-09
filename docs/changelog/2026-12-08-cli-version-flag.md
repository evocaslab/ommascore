# 2026-12-08: `claude/fill-261208-cli-version-flag`

- `ommascore --version` prints `ommascore X.Y.Z (sha[-dirty])`; `crates/app/build.rs` stamps the commit (`unknown`
  without a git checkout).
- Test: `version_prints_the_crate_version_and_the_commit`.
- Backlog: `B-261208-cli-version-flag`.
