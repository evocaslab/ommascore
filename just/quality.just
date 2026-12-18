# Rust service: lint, types, tests and the full quality gate.

# Fast edit loop: fixers, cargo fmt and clippy, ruff checks, ty on changed files
[group('quality')]
q-fast:
    scripts/quality/gate.sh fast

# Full gate before claiming done: fixers, then fmt, clippy, doc, nextest, cargo-deny and the script checks; records a pass for a clean tree
[group('quality')]
q-check:
    scripts/quality/gate.sh full

# Rust tests only (cargo nextest, then the doc tests nextest skips) and the script tests; no fixers; exit code = test result
[group('quality')]
q-test *args:
    cargo nextest run --workspace --all-features --locked {{ args }}
    cargo test --doc --workspace --all-features --locked
    uv run pytest

# The Vue binding (bindings/vue/): eslint with accessibility rules, vue-tsc, and vitest with axe on every golden report case
[group('quality')]
q-vue:
    scripts/vue/check.sh

# Regenerate schema/check-result-1.schema.json from the record type (the gate's test fails when it is stale)
[group('quality')]
q-schema:
    UPDATE_SCHEMA=1 cargo test --locked -p ommascore-core --test golden the_committed_schema_is_current

# Clippy over the workspace, every target, warnings are errors
[group('quality')]
q-clippy:
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# Advisories, licenses, bans and sources of the dependencies (cargo-deny; fetches the advisory database, needs the network)
[group('quality')]
q-deny:
    cargo deny check

# Exit 0 if the current clean tree passed `just q-check` (in any worktree)
[group('quality')]
q-passed:
    scripts/quality/gate.sh passed

# Did the work land? Per commit or branch: ancestor of origin's default branch; also the primary checkout is clean and level
[group('quality')]
[positional-arguments]
q-landed *args:
    scripts/quality/landed-check.sh "$@"

# Format and lint: cargo fmt and clippy, ruff with UNSAFE fixes (the gate uses safe fixes only; review `git diff`), then the type-hatch check
[group('quality')]
q-lint:
    cargo fmt --all
    cargo clippy --workspace --all-targets --all-features --locked --fix --allow-dirty --allow-staged -- -D warnings
    uv run ruff format .
    uv run ruff check . --fix --unsafe-fixes
    uv run --script scripts/quality/check_type_hatches.py

# Fail on a type-checker suppression or cast without a reason comment (also a gate stage)
[group('quality')]
q-type-hatches:
    uv run --script scripts/quality/check_type_hatches.py

# Check ARCHITECTURE.md: review date, accTitle/accDescr, palette classDefs, classed boxes (also a gate stage)
[group('quality')]
q-architecture:
    uv run --script scripts/docs/check_architecture.py

# Authoritative type check: the compiler via clippy, and basedpyright for the repo scripts
[group('quality')]
q-types:
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    uv run basedpyright

# Run all pre-commit hooks on all files
[group('quality')]
q-pre-commit-all:
    uv run prek run --all-files

# Flag a branch diff that weakens a gate (skipped tests, fewer assertions, --no-verify, raised timeouts, bare suppressions) unless a Gate-change: line records why
[group('quality')]
q-integrity base='':
    scripts/quality/check_gate_integrity.py {{ base }}

# Scan the whole git history for leaked secrets (gitleaks; monthly and when adopting)
[group('quality')]
q-secrets:
    prek run gitleaks-history --hook-stage manual --all-files

# Run this repo's gate for a background job: output plus a final EXIT=<code> line in the log (start it with run_in_background)
[group('quality')]
q-gate-bg log='':
    scripts/quality/gate-bg.sh run {{ log }}

# One-line result of a background gate: PASS, FAIL with the failed hooks, or RUNNING
[group('quality')]
q-gate-result log='':
    scripts/quality/gate-bg.sh result {{ log }}
