# claude/b-261219-ommascore-required-checkers

Closes B-261219-ommascore-required-checkers.

## What changed

- `[accept] required_checkers` and `required_checks` in a policy: a scanner that sends nothing now rejects.
  Rust crate, Python binding and the docs page's `ommascore.js` give the same answer.
- Golden cases 17 to 19, with their own policy as `policy_text`; the conformance adapter passes it by
  `--policy-file`.
- `AcceptRules` is no longer `Copy` (public API change).

## Tests

Unit tests in `verdict.rs`, the golden cases, and generated required lists in the Python parity test.
