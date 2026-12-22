# chore/monthly-chores

## What changed

- `Cargo.lock`: `cargo update` within the 7-day cooldown (9 packages; `r-efi` 6 to 7 is a transitive UEFI binding).
- `uv.lock`: pytest-xdist 3.9.0; its floor in `pyproject.toml` raised.
- Hook pins: uv-pre-commit 0.13.15.
- Checked, nothing to do: `uv audit`, `cargo deny`, Rust toolchain (1.100.1 is current), answered questions, backlog,
  merged branches.

## Skipped

- Upgrading uv and the uv tools themselves (machine-wide, not this repo's files).
- Changelog fold: December is not over.
