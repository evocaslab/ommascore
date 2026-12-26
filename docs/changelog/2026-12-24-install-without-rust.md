# 2026-12-24: `feat/install-without-rust`

Closes `B-261225-install-without-rust-and-notice-missing-checks`.

- `scripts/install.sh`: install a release on Linux or macOS with `curl`, no Rust.
- The build moved to `release-build.yml`, which `release.yml` calls: an Intel Mac binary; a pull request that touches
  the build runs it as a dry run (build and pack, no upload, no signature); each platform uploads on its own.
- `ommascore propose-required` proposes `required_checkers` from hook and CI files.
- A verdict with no list of required checks says so (`required_listed`); accept and reject are unchanged.
