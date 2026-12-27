# claude/readable-report

- `ommascore verdict --format html` and the crate `ommascore-page`: one offline page with the verdict, why, and the next
  step ([decision 0009](../decisions/0009-one-page-shell.md)). Backlog: `B-261227-ommascore-readable-report`.
- Tests: `crates/page/tests/page.rs` (golden cases, foreign text never becomes markup) and two CLI tests in
  `crates/app/src/cli.rs`.
- Left: Ommascan's page on the same shell; another language of the texts.
