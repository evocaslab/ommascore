# 2026-12-08: `fix/release-gate-readable`

- `scripts/release/release.sh` calls the gate check as `just q-passed` (the same check as before), the form the
  `repos-dev-flow-proof` tool can read; the proof reported `release unknown` for this repo.
- Tests: none added, one line; the landing gate runs on the merge.
