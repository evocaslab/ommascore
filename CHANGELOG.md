# Changelog

All notable changes to this project are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Changed

- The macOS release binaries are cross-built on Linux with cargo-zigbuild; no macOS runner is needed.

### Added

- `verdict --format html` and the crate `ommascore-page`: one offline page that says accepted or not, why, and what to
  fix next. A check without an answer is never shown as passed.

### Fixed

- `explain` and `verdict --format markdown` print `coverage unknown` without a `%` sign when there is no coverage.
- **Verdict change: `min_checker_health = 0` no longer rejects** a checker that has only `unknown` or `error` records,
  as the rules say of a floor of 0 (Rust, Python and the "Try it" page).
- **A policy that drops a required check or checker, or a weight table, of its base is now reported as looser** (Rust
  and Python). No verdict changes.
- The minimal fix (`explain`, Rust and Python) no longer says there is none when an unsure suppressed `fail` can stay as
  it is.
- `ommascore-sarif`: a run with a result it could not read gets no pass for its listed rules.
- `ommascore-sarif`: a result with a hierarchical `ruleId` (such as `CA1000/1`) finds its rule (`CA1000`) for level,
  security severity and precision, and no longer gives that rule a pass under `--listed-rules-pass`.
- `ommascore-import`: a JUnit failure with a blank `message` keeps the element's text as evidence.
- **`ommascore-import`: a JUnit suite that reports an error outside its test cases is no longer read as all
  passed** (an `<error>` under `testsuite`, or `errors=` / `failures=` that no test case carries).
- `ommascore-import`: a JUnit suite that counts more errors and failures than its test cases carry gets a
  `junit.suite-error`, also when it has no test case (before: `junit.no-tests`).
- `ommascore propose-required`: a `#` comment in a `script:` or `run:` list no longer drops its commands.
- Path patterns with many `*` or `**` no longer take exponential time.
- **`diff` verdict change: an old suppressed `unknown` or `error` no longer hides a new one.** When the old run's record
  was under an active suppression and the new run has it without one, it is now listed in `unchecked` and `diff`
  rejects, where it accepted before (Rust and Python).
- The minimal fix (`explain`, Rust and Python) finds a fix, without a record too many, in cases where `min_certainty`
  and a low `confidence` of a `warn`, `unknown` or `error` made it say there is none. It changes no score or verdict.
- `ommascore-import`: a cargo-deny diagnostic without a `severity` is an `error` record instead of being dropped, so
  the import can now report an error where it passed.
- `ommascore-import --clean-pass`: a cargo-deny or semgrep run with a finding it could not read gets no `.run` pass.
- `verdict --by subject` no longer puts the subject before `--format sarif`, `badge`, `markdown` or `explain` output,
  which broke the JSON and the Markdown; a badge names the subject in its `label`.
- The Vue component shows `unknown`, not `% ()`, for a report without the suppressed numbers.
- The "Try it" page: `isSuppressed` treats a `null` `until` as none, and a bad date as holding nothing.
- `ommascore-import` and `ommascore-sarif`: `--subject` and `--format` now refuse a missing value or another `--`
  option (exit 2, nothing on stdout, stderr names the option) instead of silently taking the next flag as the value.

### Added

- `scripts/install.sh` installs the release binaries on Linux and macOS without Rust.
- Release binaries for Intel Macs (`x86_64-apple-darwin`).
- `ommascore propose-required [DIR]` reads the hook and CI files of a repository and prints a policy file with the
  `required_checkers` they imply, listing what it could not recognise.
- A verdict made with a policy that names no required check or checker says so: `no required checks listed` in the line
  and the text forms, `required_listed` in `verdict-report/1`. No verdict changes. Public API: `Verdict` and `Report`
  gain `required_listed`.

## [0.4.0] - 2026-12-24

### Record version 2

- `check-result/2`: a record that says `"schema": "check-result/2"` may hold `finding`, `location`, `fix`, `url` and a
  `flag:<name>` skip. Version 1 records are read as before; an older reader refuses a version 2 record. `diff` tells two
  findings of one rule in one file apart by `finding`. `ommascore schema record-2` prints the schema.
- `ommascore-import` and `ommascore-sarif` write it with `--record 2`; the default stays version 1.
- Public API: `CheckResult` gains five fields, `RecordError` three variants, `ommascore_sarif::Options` `version_2`.

### Changed

- **Breaking:** `strict@2` is now the default policy, in the command, the GitHub Action, the Rust crate
  (`Policy::strict`) and the Python binding. It adds `min_certainty = 70`, `min_checker_health = 90`,
  `max_suppressed_share = 10` and shorter suppression lifetimes to `strict@1`; a set that was accepted can be rejected.
  `strict@1` is now marked looser than default in every report.
  **Migration:** name `strict@1` (`--policy strict@1`, `policy: strict@1` in the Action,
  `Policy::builtin("strict@1")`) to keep the old verdict of `verdict`; its text and hash are unchanged.
  Under `strict@2` the floor per checker is for a checker with a `fail`, or one with only `unknown` and `error`
  records: one `fail` of a findings-only tool rejects, its warnings do not. The minimum certainty holds for each
  checker too.
- **Breaking:** `diff` calls a finding `fixed` only when something states a pass; a finding whose check ran again
  without one, and an `unknown` that vanished, are listed in `gone`; a `gone` `fail` of a checker that also reports
  passes rejects. A check that passed, failed, warned or could not run and now only says `n-a` or `info` is listed in
  `no_longer_checked` and rejects, unless suppressed with a reason.
- **Breaking:** `diff` rejects a check that passed in the old run and has no record now (`missing_checks`, below).
  `diff` does not read the accept rules, so these rejections apply under every policy, `strict@1` included. To keep the
  old result, stay on 0.3.0, or replace the baseline after a review.
- The share of suppressed weight (`suppressed_weight_share`, new below) counts each suppressed record at confidence 100.
- `ommascore-import --clean-pass` also writes the `<tool>.run` pass next to the findings of a finished run.
- A `verdict-report/1` or `diff-report/1` written by 0.3.0 still validates: the fields added since are optional in the
  schemas. They are always written, except `gone` and `no_longer_checked`, which are left out when empty.
- Public API of `ommascore-core`: `AcceptRules` has two new public fields (required checkers and checks) and is no
  longer `Copy` (clone or borrow it). The Python binding's `AcceptRules` has the same fields, as tuples.

### Added

- New crate `ommascore-rules`: what a checker needs around its own rules. A rule
  catalogue, a policy that is strict by default, skips that need a reason, `check-result/1` records, fixes as a diff or
  an atomic write, and a test helper. The catalogue exports as `rule-catalogue/1`
  (`schema/rule-catalogue-1.schema.json`).
- `docs/rule-shape.md`: a catalogue entry has `autofix`, and an example may be a small file tree.
- The `suppressions` rule says when a skip cannot hold because it has no `added` date.
- `ommascore explain-rule [ID]` prints one accept rule: what it checks, why, a passing and a failing example and how to
  change it, from [crates/core/rules.md](crates/core/rules.md). The crate gains `rules`.
- A policy file may `extends = "strict@2"` (or another built-in) and hold only what it changes; the report's `policy`
  then names the `base` and each of the `changes`, with whether it is looser. `Policy` and `PolicyRef` gain `base` and
  `changes` (public API change).
- `verdict-report/1` gains `certainty`, how sure the checkers were (the weighted mean `confidence` of the counted
  records, `null` when there are none), and a policy may set `[accept] min_certainty = N`. `Health` and `Report` gain a
  field and `AcceptRules` a member (public API change). `strict@1` and `standard@1` do not have the rule.
- `diff` lists `missing_checks`, checks that passed in the old run and have no record at all in the new one, and
  rejects on them. A run that accepted before can reject now: a removed, renamed or silently skipped check is one.
  `Diff` gains a field (public API change).
- A policy may replace the producer's weights per check or per checker, `[score.weights.checks]` and
  `[score.weights.checkers]`; the report lists them in `replaced_weights`, and such a policy is looser than default.
  `ScoreParams` gains `weights` and is no longer `Copy` (public API change).
- A policy may set `[accept] min_checker_health = N`, a health floor per checker, so another checker's passes cannot
  dilute its findings, and `[score.suppression_days]`, shorter suppression lifetimes by severity. Both are absent from
  `strict@1` and `standard@1`. `AcceptRules`, `ScoreParams` and `PolicyError` gain members (public API change).
- `explain` lists the minimal fix of a reject: the records to make pass for an accept (`minimal_fix`).
- `verdict-report/1` gains `suppressed_count` and `suppressed_weight_share` (percent of the weight that active
  suppressions leave out of health), and a policy may set `[accept] max_suppressed_share = N` to reject above it;
  absent from `strict@1` and `standard@1`, so their verdicts do not change.
- The diagram on the docs site's method page is interactive in the page: point at or focus a box to light its
  neighbours, or play the path. Its frames need `frame-src 'self'`, added to the site's content security policy.
- A Vue 3 package in `bindings/vue/`: `OmmaVerdict` shows one `verdict-report/1` (not published to a registry yet).
- An example of weekly test-selection quality as records, in `examples/selection-quality/`: a confirmed miss caps
  health at 49 and an unaudited skip lowers coverage.
- A policy can require checkers and checks: `[accept] required_checkers` and `required_checks` (both empty by default)
  reject when one of them has no `pass`, `good`, `warn` or `fail` record, so a silently dropped scanner no longer
  accepts. Golden cases may carry their own policy as `policy_text`.

### Fixed

- The Rust reader refuses an enum written as an object (`"outcome": {"pass": null}`, also `part.kind`,
  `suppression.state` and the policy rules), as the schema and the Python binding already did.

## [0.3.0] - 2026-12-13

### Added

- A GitHub Action (`uses: evocaslab/ommascore@<sha>`) that judges a records file, or diffs it against a baseline,
  and fails the job on reject or undecidable; releases carry attested binaries for Linux (x64, arm64), macOS (arm64)
  and Windows (x64), so CI needs no Rust toolchain.
- `ommascore diff OLD NEW` compares two runs: new failures and warnings, fixed, unverified and newly unchecked records,
  health and coverage of both, and a "nothing new" verdict (exit 0, 1 or 2), so known debt does not block a pipeline.
  `--json` prints `diff-report/1` (`ommascore schema diff`); golden cases in `golden/diff/`.
- `ommascore verdict --by part` prints the health of each `part` (`parts` in the `--json` report);
  `--by subject` judges each subject of a mixed file instead of refusing it.
- A `scan` workflow runs the ommascan static scan on pushes to `main` and pull requests; it skips with a notice until
  the hosted runner has ommascan.
- A Python binding, `bindings/python/ommascore.py`: one file, standard library only, to vendor into a Python checker;
  the same records, health, policies, verdict and `verdict-report/1` as the Rust crate.

## [0.2.0] - 2026-12-13

### Added

- `ommascore verdict --json` prints a `verdict-report/1` object (verdict, policy, health, coverage, every rule, and each
  failed rule with the records behind it); `ommascore schema verdict` prints its schema
  (`schema/verdict-report-1.schema.json`); golden cases in `golden/report/`.
- `ommascore --help`, `verdict --help` and `schema --help` print the usage and exit 0.
- `ommascore-sarif` (new crate): turns a SARIF 2.1.0 log into `check-result/1` records; a run that did not finish or
  reports nothing is `error` or `unknown`, never a pass.
- [`docs/spec.md`](docs/spec.md): the specification in no programming language (record, health, coverage, policies,
  suppressions, report), tied to the schema, the built-in policies and the golden cases by tests.
- A docs page (`docs/site/`, not published yet): paste records and see the verdict, health and coverage; it computes in
  the browser and is tested against every golden case.

### Changed

- The built-in policy files moved to `crates/core/policies/`, inside the crate that compiles them in.
- The crates carry the metadata crates.io needs and are no longer marked `publish = false`.
- Rust 1.100 or newer is required (the latest stable).

## [0.1.1] - 2026-12-09

First public tag. `0.1.0` was tagged before publication and is not part of this repository.

### Added

- `check-result/1` record types and the committed JSON Schema (`schema/check-result-1.schema.json`).
- `aggregate()`: health 0-100 with coverage and the critical-cap rule, integer math.
- `verdict()` with the built-in policies `strict@1` (default) and `standard@1`, policy files (TOML), policy hash.
- `bands`: score levels and the alias table for foreign severity labels (moved here from a scanner).
- Golden cases in `golden/` and a CLI (`ommascore verdict`, `ommascore schema`).
- `ommascore --version` prints the version and the commit it was built from.
- An agent skill (`skills/ommascore/SKILL.md`), user stories, a brand book and a security policy.
- CI and release workflows on GitHub-hosted runners.
- The `MIT OR Apache-2.0` licence; the name is reserved (`TRADEMARKS.md`).

### Changed

- `severity` is renamed `weight`; a stored `severity` is still read as an alias and never written.
- Suppressions follow the design's section 12; new public items `SuppressionState`, `MAX_SUPPRESSION_DAYS`,
  `Suppression::state()` and `MixedSubjects`.

### Fixed

- A suppression date or `--today` that is not a real `YYYY-MM-DD` date is an error (CLI exit 2) and never keeps a
  suppression active; before, text such as `never` held forever.
- A suppression without an expiry date no longer holds forever.
- The JSON Schema and the record type agree on the legacy `severity` key, blank texts and impossible dates.
- Records of different subjects are no longer pooled into one health value.
- The CLI refuses a second input file instead of silently reading only the last one.
- A loosened `[score]` table is marked "looser than default", not only a loosened `[accept]` table.

### Not yet

- Conversion table, per-part verdicts with next actions, the `new-only@1` policy, Python and Vue bindings.
