# chore/nightly-gate

- What changed: T4 of the dev flow: the `nightly` workflow runs `just q-check` on `main` every night (01:17 UTC) and on
  request, with pinned actions and cargo tool versions. The Atlas model, `needs.yaml` (context `ci`) and README say so.
- Security: `serde_json` 1.0.154 to 1.0.157 (RUSTSEC-2026-0649 and RUSTSEC-2026-0650 made `cargo deny` red on
  `main`). Taken inside the 7-day cooldown as an urgent fix, for this crate only.
- Tests: the workflow hardening tests now cover the nightly too; `just q-check`.
- Skipped: CI on pushes and pull requests stays a draft; no secrets.
