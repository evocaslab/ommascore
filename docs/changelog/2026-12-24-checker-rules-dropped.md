# 2026-12-24: `claude/checker-rules-dropped`

- `ommascore-rules`: `Judged` has `dropped`, the findings of a rule that is off or limited to other paths, each with
  the reason, so a tool can name them (HQ `B-261224-shared-checker-rules-crate`).
- `ommascore-rules`: `Records::quiet` with a path counts only the records about that file. Before, a finding in
  another file left the rule without a record for this one.
