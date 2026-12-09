# Rust library and CLI: run, build and release (this file replaces the template's `dev` stubs; apply-variant.sh imports it).

# Run the binary (cargo run); arguments go to the program
[group('dev')]
[positional-arguments]
dev-run *args:
    cargo run --locked -p ommascore -- "$@"

# Build what the repo ships (the binary, release profile)
[group('dev')]
dev-build *args:
    cargo build --release --locked --workspace {{ args }}

# Cut a release: tag v<version> = Cargo.toml, recorded gate pass, CHANGELOG section; `push` also pushes it
[group('release')]
[positional-arguments]
release version *push:
    scripts/release/release.sh "$@"
