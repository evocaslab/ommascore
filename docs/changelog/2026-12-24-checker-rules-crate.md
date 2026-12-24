# 2026-12-24: `claude/checker-rules-crate`

- Added the crate `ommascore-rules` (`publish = false`): rule catalogue, policy and skips, records, fixes and a test
  helper for checkers ([README](../../crates/rules/README.md); HQ `B-261224-shared-checker-rules-crate`, criterion 1).
- Added `schema/rule-catalogue-1.schema.json`; `just q-schema` writes it too.
- New dependencies of that crate only: `similar` (diffs) and `tempfile` (atomic write).
- Listed the code of docker-checks and tierline it would replace
  ([fit](../research/261224-shared-rules-fit.md)). No tool uses it yet.
