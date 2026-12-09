# shellcheck shell=bash
# Rust checks of `just setup-check`, sourced by setup-check.sh (uses its `tool` and `row`).
echo "== rust"
tool need cargo "install rustup (https://rustup.rs); rust-toolchain.toml pins the compiler"
tool need cargo-nextest "cargo install --locked cargo-nextest"
tool need cargo-deny "cargo install --locked cargo-deny"
