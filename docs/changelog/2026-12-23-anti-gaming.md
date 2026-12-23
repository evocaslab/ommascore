# claude/b-261219-anti-gaming

Closes B-261219-ommascore-anti-gaming-and-completeness.

## What changed

- `[accept] min_checker_health`: each checker's own health must reach it, so another checker's passes cannot dilute
  its findings. A weight cap was declined ([decision 0004](../decisions/0004-checker-floor-not-weight-cap.md)).
- `[score.suppression_days]`: shorter suppression lifetimes by severity.
- `explain` lists the minimal fix of a reject (`minimal_fix` in the crate and the Python binding, golden `fix/`).
- A rollup along `part.parent` was declined ([decision 0005](../decisions/0005-no-part-parent-rollup.md)).
- Public API of `ommascore-core`: new fields in `ScoreParams` and `AcceptRules`, a new `PolicyError` variant.
- A policy without the new keys gives the same health, verdict and report as before.

## Tests

Golden cases 20 to 22 and `golden/fix/`, unit tests in `verdict.rs` and `fix.rs`, generated policies in the Python
parity test.
