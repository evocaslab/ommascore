# shellcheck shell=bash
# Rust stages of the gate, sourced by gate.sh (shared practice rust-service-tooling.md).
# The prek hooks of the same purpose run fmt and clippy on commit and the rest on push; the gate runs them itself.
# shellcheck disable=SC2034 # read by gate.sh, which sources this file
prek_skip=(rust-fmt rust-clippy rust-doc rust-test rust-deny)
# shellcheck disable=SC2034 # as above: no Python package here, so no coverage run
pytest_args=()

extra_stages() {
  local heavy="./scripts/quality/heavy.sh" # gate.sh runs from the repo root; one heavy job at a time
  stage fix-rust-fmt "${heavy}" cargo fmt --all
  stage rust-fmt "${heavy}" cargo fmt --all --check
  stage rust-clippy "${heavy}" cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
  if [[ "$1" == "full" ]]; then
    stage rust-doc env RUSTDOCFLAGS="-D warnings" "${heavy}" cargo doc --workspace --no-deps --all-features --locked
    stage rust-test "${heavy}" bash -c 'cargo nextest run --workspace --all-features --locked && cargo test --doc --workspace --all-features --locked'
    stage rust-deny "${heavy}" cargo deny check
    # Every crate packed and built as crates.io would get it; uploads nothing. A release finds no packaging fault.
    stage rust-package "${heavy}" cargo publish --dry-run --locked --workspace --allow-dirty
    stage docs-a11y bash scripts/docs/site-a11y.sh # needs Node and Chrome or Chromium
    stage vue bash -c 'cd bindings/vue && pnpm install --frozen-lockfile && pnpm run check' # needs Node and pnpm
  fi
}
