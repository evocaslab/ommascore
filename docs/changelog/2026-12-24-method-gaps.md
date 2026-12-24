# claude/method-gaps

Works on B-261224-ommascore-method-gaps.

## What changed

- `verdict-report/1` gains `certainty`, the weighted mean confidence of the counted records, and a policy may set
  `[accept] min_certainty`. No built-in policy of version 1 has the rule.
- `diff-report/1` gains `missing_checks`: a check that passed in the old run and has no record in the new one rejects.
- A policy may replace weights in `[score.weights]`; such a policy is looser than default and the report lists the changes.
