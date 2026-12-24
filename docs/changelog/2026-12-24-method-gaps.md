# claude/method-gaps

Works on B-261224-ommascore-method-gaps.

## What changed

- **Breaking:** `strict@2` is built in and is the default. Migration: name `strict@1` to keep the old verdict.
- Every accept rule has a documented entry, printed by `ommascore explain-rule`.
- A policy file may `extends` a built-in one; the report lists the base and each change.
- Decisions 0006 (`strict@2`) and 0007 (how the record will be versioned).
- The specification says which `weight` and `confidence` a producer should give, per band, and that both are judgments.
- `verdict-report/1` gains `certainty`, the weighted mean confidence of the counted records, and a policy may set
  `[accept] min_certainty`. No built-in policy of version 1 has the rule.
- `diff-report/1` gains `missing_checks`: a check that passed in the old run and has no record in the new one rejects.
- A policy may replace weights in `[score.weights]`; such a policy is looser than default and the report lists the changes.
- After review: the floor per checker is for checkers with a fail or with nothing checked; certainty is per checker too;
  suppressed records weigh at confidence 100; `diff` lists `gone` and `no_longer_checked`, and rejects a removed failure
  of a tool that reports passes and any result that turned into `n-a` or `info`.
