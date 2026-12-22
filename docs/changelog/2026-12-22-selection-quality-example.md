# claude/fill-261222-selection-quality-records-example

Closes B-261222-selection-quality-records-example.

## What changed

- `examples/selection-quality/`: how a repo reports the quality of its test selection per week, one record per skip
  (audited ok `pass`, confirmed miss `fail`, not audited or open suspect `unknown`). No code or format change.

## Tests

`crates/core/tests/examples.rs` scores the three example files under `strict@1`.
