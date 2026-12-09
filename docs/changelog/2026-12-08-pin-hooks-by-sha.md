# 2026-12-08: `chore/pin-hooks-by-sha`

- Hook repositories are pinned by commit SHA with the release tag in a comment; `prek update` keeps that form.
- The `uv run --script` helpers already resolve under the root `pyproject.toml` cooldown (checked with a cutoff in the
  past: resolution failed). `AGENTS.md` opts in to the `hook-revs-by-sha` and `uv-scripts-cooldown` checks.
