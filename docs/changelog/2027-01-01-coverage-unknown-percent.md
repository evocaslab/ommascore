# coverage-unknown-percent

- `explain` and `verdict --format markdown` print `coverage unknown` without a `%` sign when there is no coverage.
- New test: a verdict that cannot be written exits 2, never as an accept.

Closes `B-270101-desk-coverage-unknown-percent-and-write-failure-test` (HQ backlog).
