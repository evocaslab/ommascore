# claude/drop-copied-scripts

Part of `B-261223-drop-copied-scripts-ommascore` (HQ backlog).

## What changed

- Deleted the copied HQ scripts nothing needs: session launch (`scripts/claude/`), `backlog.py` with its hook,
  test and priority table, `questions.sh` and `actions.sh`. `pydantic` went with the test.
- Recipe names stay: `cc-*` and the backlog ones print `n/a`; questions and actions call `gh` directly.
- The backlog page no longer describes item files.
- Kept: `scripts/docs/chores.py`, called by `just docs-chores` with `docs/CHORES.md`.

## Tests

The CI gate; the scanner is unchanged.
