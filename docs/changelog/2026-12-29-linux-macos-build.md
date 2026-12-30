# chore/linux-macos-build: macOS release binaries are built on Linux (R-2612280904-e0e4)

## What changed

`release-build.yml` builds `aarch64-apple-darwin` and `x86_64-apple-darwin` on `ubuntu-24.04` with `cargo-zigbuild`
and Zig (pinned by hash in `.github/zigbuild/requirements.txt`), so a release does not wait for a hosted macOS runner.
Targets and archive names stay; the minimum macOS stays 11.0 (Apple Silicon) and 10.12 (Intel). The hygiene test no
longer allows a macOS runner label.

## Skipped

The macOS binaries are not started in the job (the arm64 one is checked for its code signature).
