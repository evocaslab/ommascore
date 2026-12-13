# claude/dev-flow-wiring

## What changed

- The development flow is checked: a `dev-flow` prek hook and a `dev-flow` workflow run `tierline check` (0.3.0).
- `dev-flow.toml` names the checker version and the command of each tier; `AGENTS.md` and the dev-flow model say the
  same.

## Tests

- `tierline check`, `tests/test_repo_hygiene.py` (the new workflow is held to the same hardening rules).
