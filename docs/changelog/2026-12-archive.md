# Changelog 2026-12

<!-- 2026-12-07-dev-flow.md -->
## docs/dev-flow

- What changed: the repo opted into the shared dev flow: an AGENTS.md line, `Conformance: dev-flow` and the Atlas model
  `docs/architecture/dev-flow/` of what runs at each tier today.
- Tests: `just q-check` and the `repos-conformance` dev-flow check.
- Skipped: no CI (still a draft) and no scheduled gate; the model says so.

<!-- 2026-12-07-nightly-gate.md -->
## chore/nightly-gate

- What changed: T4 of the dev flow: the `nightly` workflow runs `just q-check` on `main` every night (01:17 UTC) and on
  request, with pinned actions and cargo tool versions. The Atlas model, `needs.yaml` (context `ci`) and README say so.
- Security: `serde_json` 1.0.154 to 1.0.157 (RUSTSEC-2026-0649 and RUSTSEC-2026-0650 made `cargo deny` red on
  `main`). Taken inside the 7-day cooldown as an urgent fix, for this crate only.
- Tests: the workflow hardening tests now cover the nightly too; `just q-check`.
- Skipped: CI on pushes and pull requests stays a draft; no secrets.

<!-- 2026-12-07-spec-gaps-records.md -->
## fix/spec-gaps-records

### What changed

- Suppressions use the design's fields (`who`, `why`, `added`, `until`, `where`, `state`) and hold at most 90 days
  after `added`.
- The JSON Schema and the record type accept the same records (legacy `severity`, blank `subject` and `check`,
  impossible dates, `where`).
- `aggregate()` and `verdict()` refuse records of different subjects.

Breaking changes are listed in [CHANGELOG.md](../../CHANGELOG.md).

### Tests

Unit tests for the suppression window and the refusals, a schema-against-type parity test, an exhaustive date-pattern
test and golden cases 13 (90-day cap), 14 (invalid date) and 15 (mixed subjects).

### Skipped

- Two differences the listed gaps do not cover stay: JSON Schema counts `50.0` as an integer, the type does not; the
  derived reader also takes a record written as an array.
- The rest of the item: conversion table, `new-only@1`, per-part verdicts, bindings, the release tag, CI.

<!-- 2026-12-08-audit-261208.md -->
## 2026-12-08: `chore/audit-261208`

- `just q-deny`: advisories, bans, licenses and sources ok.
- `uv audit --locked`: no known vulnerabilities in 31 packages.
- The `deps-audit` chore named `uvx osv-scanner`, which cannot run (not a PyPI package); it now names `uv audit`.

<!-- 2026-12-08-cli-version-flag.md -->
## 2026-12-08: `claude/fill-261208-cli-version-flag`

- `ommascore --version` prints `ommascore X.Y.Z (sha[-dirty])`; `crates/app/build.rs` stamps the commit (`unknown`
  without a git checkout).
- Test: `version_prints_the_crate_version_and_the_commit`.
- Backlog: `B-261208-cli-version-flag`.

<!-- 2026-12-08-commit-tier-offline.md -->
## chore/commit-tier-offline

- What changed: `pre-commit-update` runs at the `manual` stage only, so a commit no longer goes online or rewrites
  `.pre-commit-config.yaml`. New `dev-flow.toml`: kind `library`, and `repos-prepare` also compiles the workspace, so
  a first commit in a new worktree finds a built `target/`.
- Tests: `repos-prepare` in the new worktree, then a commit with the network cut off (`bwrap --unshare-net`).
- Skipped: `offline = true` stays off (`cargo deny` needs the network for its advisory database).

<!-- 2026-12-08-deps-uv-minor.md -->
## 2026-12-08: `chore/deps-uv-minor`

- Merged Dependabot PR #3: `ty` 0.0.113 and `typer` 0.29.3 (dev dependency group).

<!-- 2026-12-08-dev-flow-hook-pins.md -->
## 2026-12-08: `docs/dev-flow-hook-pins`

- The dev-flow model's commit tier says that remote hook repos are pinned by commit SHA (follows
  `chore/pin-hooks-by-sha`, which left the model older than `.pre-commit-config.yaml`).

<!-- 2026-12-08-pin-hooks-by-sha.md -->
## 2026-12-08: `chore/pin-hooks-by-sha`

- Hook repositories are pinned by commit SHA with the release tag in a comment; `prek update` keeps that form.
- The `uv run --script` helpers already resolve under the root `pyproject.toml` cooldown (checked with a cutoff in the
  past: resolution failed). `AGENTS.md` opts in to the `hook-revs-by-sha` and `uv-scripts-cooldown` checks.

<!-- 2026-12-08-release-gate-readable.md -->
## 2026-12-08: `fix/release-gate-readable`

- `scripts/release/release.sh` calls the gate check as `just q-passed` (the same check as before), the form the
  `repos-dev-flow-proof` tool can read; the proof reported `release unknown` for this repo.
- Tests: none added, one line; the landing gate runs on the merge.

<!-- 2026-12-08-release-recipe.md -->
## 2026-12-08: `feat/release-recipe`

- New `just release <version> [push]` (`just/library.just`) runs `scripts/release/release.sh`, so
  the maintainer's release tool has a recipe to call.
- README, `AGENTS.md` and the dev-flow model name it.
- Skipped: no tag was cut.

<!-- 2026-12-08-schema-type-differences.md -->
## 2026-12-08: `fix/schema-type-differences`

- `golden/README.md` states the two inputs the JSON Schema and the record type judge differently (`50.0` as a score;
  a struct written as an array) as intended. No behaviour change.
- Test: `the_schema_and_the_record_type_differ_only_as_documented`.
- Backlog: `B-261208-schema-type-differences`.

<!-- 2026-12-09-public-ready.md -->
## claude/public-ready: the files needed before the repo can be public

- Licence `MIT OR Apache-2.0` (LICENSE, LICENSE-MIT, LICENSE-APACHE, TRADEMARKS.md, decision 0001) and SECURITY.md.
- Brand kit, user stories, dossier, an agent skill and the README sections for them.
- `ci.yml` moved out of the drafts, `release.yml` added, `nightly.yml` on GitHub-hosted runners only.
- `deny.toml` bans network and async-runtime crates; the hygiene tests cover every workflow and its runner.

Tests: `crates/app/tests/stories.rs` runs each user-story acceptance line against the built binary.

The repo's visibility did not change; that is the maintainer's step.

<!-- 2026-12-09-release-0.1.1.md -->
## 2026-12-09: first public tag, `v0.1.1`

- `CHANGELOG.md` has the `[0.1.1]` section; the README and `AGENTS.md` say consumers pin a tag.
- CI installs the same `cargo-nextest` and `cargo-deny` versions as the nightly run, and a test compares them.
- Not in this tag: the conversion table, `new-only@1`, per-part verdicts, the Python and Vue bindings.

<!-- 2026-12-10-brand-badge.md -->
## docs/brand-badge: a "uses OmmaScore" badge

- `brand/badges/uses-ommascore.svg` and its Markdown snippet in the README and `docs/brand.md`.
- The brand book now says there is no short form, and names the family and the specification.

No code change.

<!-- 2026-12-10-own-mark.md -->
## docs/own-mark: a draft mark

- `brand/logo-mark.svg` with light, dark and animated variants; listed in `brand/brand.yaml`.
- Brand book: the mark, its files and rules. [Decision 0002](../decisions/0002-own-mark.md) is `proposed`.
- Not done: trademark and look-alike search.

No code change.

<!-- 2026-12-13-dev-flow-wiring.md -->
## claude/dev-flow-wiring

### What changed

- The development flow is checked: a `dev-flow` prek hook and a `dev-flow` workflow run `tierline check` (0.3.0).
- `dev-flow.toml` names the checker version and the command of each tier; `AGENTS.md` and the dev-flow model say the
  same.

### Tests

- `tierline check`, `tests/test_repo_hygiene.py` (the new workflow is held to the same hardening rules).

<!-- 2026-12-13-docs-site.md -->
## feat/docs-site-pages

### What changed

- The docs site has a menu and four pages: try it, how a verdict is made (with a diagram drawn from its Atlas model),
  the specification and get started.
- Icons on the menu, the sections, the examples and the results, and the logo draws itself once (still with reduced
  motion).
- The README starts with a link to the docs.

### Tests

- `scripts/docs/a11y/a11y.test.mjs`: axe on every page, phone and desktop, light and dark, with a canary that must
  fail.

<!-- 2026-12-13-json-sarif-publish.md -->
## feat/json-sarif-publish

- `verdict --json` prints `verdict-report/1`; `schema verdict` prints its schema; golden cases in `golden/report/`.
- `--help` prints the usage and exits 0.
- New crate `ommascore-sarif`: SARIF 2.1.0 logs to `check-result/1` records.
- Built-in policies moved into `crates/core/policies/`.

<!-- 2026-12-13-publish-docs.md -->
## publish-docs

- The `Pages` workflow is on: a merge to `main` publishes `docs/site/` and the record schema on the docs domain.

<!-- 2026-12-13-worktree-omdocs.md -->
## worktree-omdocs

- New workflow `scan`: the ommascan static scan on pushes to `main` and pull requests; skips with a notice while the
  hosted runner has no ommascan.
- The Pages workflow stays a draft (`.github/workflow-drafts/pages.yml`), now also publishing the record schema as a
  file. Switching Pages on is the maintainer's step (issue #14).
- The docs page from `main` gained a description, a referrer policy and a link to the security policy; the branch's
  placeholder page was dropped in its favour.
- Item `B-261210-ommascore-docs-site-and-bulwark` stays open: the site is not published and no scan result is recorded.

<!-- 2026-12-15-docs-diagrams-code-style.md -->
## Docs site: clearer diagram, code blocks and wide screens

- The verdict diagram is wider on large screens, keeps its edge labels on the edges, marks the yes and no
  branches and the three answers apart, and links to an interactive version.
- Code blocks have their own surface, a language label, highlighting and a copy button.
- Wide screens get a side table of contents and a readable line length; phones are unchanged.

<!-- 2026-12-15-explain-and-outputs.md -->
## feat/explain-and-outputs

- `ommascore explain` and `verdict --format explain|markdown|sarif|badge`: why a verdict, a pull request summary, a SARIF
  2.1.0 log of the failures and a shields.io badge value (`ommascore_core::render`).
- Conformance kit: `conformance/run.py` runs any implementation, through an adapter, against the golden cases
  ([docs/conformance.md](../conformance.md)).

<!-- 2026-12-15-import-extras.md -->
## claude/fill-261215-import-extras

- `ommascore-import`: `--clean-pass` (library `convert_with(.., true)`) turns a finished clippy, semgrep or cargo-deny
  run that found nothing into one `pass` (`clippy.run`, `semgrep.run`, `deny.run`) instead of one `unknown`. Never for
  an unfinished run, a tool error, a semgrep run with no scanned file, or a JUnit report with no test.
- JUnit `flakyFailure` / `flakyError` give a `warn` (weight 25, "passed after a retry"); a report cut off inside an
  element is refused (tested).
- Semgrep severities `HIGH`/`CRITICAL`, `MEDIUM`, `LOW`, `INVENTORY`/`EXPERIMENT` are mapped; an unknown one stays an
  `error` record.
- Golden `*.records.jsonl` files per fixture (`UPDATE_GOLDEN=1` rewrites them), and tests for all of the above.
- Closes `B-261215-import-extras-from-superseded-branch`.

<!-- 2026-12-15-import-more-formats.md -->
## claude/fill-261213-import-more-formats

- `ommascore-import` (new crate and binary): JUnit XML, `cargo clippy --message-format=json`, `semgrep --json` and
  `cargo deny --format json check` become `check-result/1` records. Input that is not the format is refused (exit 2,
  nothing on stdout); a run that did not finish is an `error` record and a run that found nothing an `unknown` one.
  Each format has a fixture and a test (`crates/import/tests/import.rs`). Ships in the release archives.
- Closes `B-261213-import-more-formats`.

<!-- 2026-12-18-badge-links-docs.md -->
## docs/badge-links-docs: the badge snippet links to the docs site

- The "uses OmmaScore" Markdown snippet in the README, `docs/brand.md` and the site now links to
  <https://docs.evocaslab.com/ommascore/> instead of the repository.

No code change.

<!-- 2026-12-18-reuse-and-dco.md -->
## chore/reuse-dco

- Every file has a stated licence and holder (`REUSE.toml`, `LICENSES/`, checked by the `reuse` commit hook).
- Outside contributions carry a DCO sign-off ([CONTRIBUTING.md](../../CONTRIBUTING.md)).
- [TRADEMARKS.md](../../TRADEMARKS.md) says that the unmodified logo and badge may be shown as a link to the project.

<!-- 2026-12-18-vue-binding.md -->
## feat/vue-binding

- `bindings/vue/` is a Vue 3 package: `OmmaVerdict` shows the verdict, health, coverage and rules of one
  `verdict-report/1`, tested on `golden/report/` and with axe (WCAG 2.2 AA). It is not published.
- The gate has a `vue` stage (lint, types, tests); CI and the nightly run install Node and pnpm for it.

<!-- 2026-12-19-readme-walkthrough.md -->
## 2026-12-19: `claude/readme-walkthrough`

- The README's Quick start walks through a passing and a failing record with the output each prints.

<!-- 2026-12-20-diagram-text-size.md -->
## Docs site: larger text in the verdict diagram

- The diagram's frame leaves room for its controls, so the drawing is no longer shrunk to fit: on a 1920 px screen
  its labels grow from about 9 to about 11 px. The wide drawing now starts at 1792 px; below that the tall one stays.

<!-- 2026-12-20-shared-code-block.md -->
## Docs site: the shared code block

- Code blocks and their copy button now come from the pinned `code.css`, `ui.css` and `ui.js` of
  [evocaslab/ui](https://github.com/evocaslab/ui), so the EvoCASLab docs sites look and behave alike.
- When the clipboard is refused, the button says to select the text.

<!-- 2026-12-21-required-checkers.md -->
## claude/b-261219-ommascore-required-checkers

Closes B-261219-ommascore-required-checkers.

### What changed

- `[accept] required_checkers` and `required_checks` in a policy: a scanner that sends nothing now rejects.
  Rust crate, Python binding and the docs page's `ommascore.js` give the same answer.
- Golden cases 17 to 19, with their own policy as `policy_text`; the conformance adapter passes it by
  `--policy-file`.
- `AcceptRules` is no longer `Copy` (public API change).

### Tests

Unit tests in `verdict.rs`, the golden cases, and generated required lists in the Python parity test.

<!-- 2026-12-22-monthly-chores.md -->
## chore/monthly-chores

### What changed

- `Cargo.lock`: `cargo update` within the 7-day cooldown (9 packages; `r-efi` 6 to 7 is a transitive UEFI binding).
- `uv.lock`: pytest-xdist 3.9.0; its floor in `pyproject.toml` raised.
- Hook pins: uv-pre-commit 0.13.15.
- Checked, nothing to do: `uv audit`, `cargo deny`, Rust toolchain (1.100.1 is current), answered questions, backlog,
  merged branches.

### Skipped

- Upgrading uv and the uv tools themselves (machine-wide, not this repo's files).
- Changelog fold: December is not over.

<!-- 2026-12-22-selection-quality-example.md -->
## claude/fill-261222-selection-quality-records-example

Closes B-261222-selection-quality-records-example.

### What changed

- `examples/selection-quality/`: how a repo reports the quality of its test selection per week, one record per skip
  (audited ok `pass`, confirmed miss `fail`, not audited or open suspect `unknown`). No code or format change.

### Tests

`crates/core/tests/examples.rs` scores the three example files under `strict@1`.

<!-- 2026-12-23-anti-gaming.md -->
## claude/b-261219-anti-gaming

Closes B-261219-ommascore-anti-gaming-and-completeness.

### What changed

- `[accept] min_checker_health`: each checker's own health must reach it, so another checker's passes cannot dilute
  its findings. A weight cap was declined ([decision 0004](../decisions/0004-checker-floor-not-weight-cap.md)).
- `[score.suppression_days]`: shorter suppression lifetimes by severity.
- `explain` lists the minimal fix of a reject (`minimal_fix` in the crate and the Python binding, golden `fix/`).
- A rollup along `part.parent` was declined ([decision 0005](../decisions/0005-no-part-parent-rollup.md)).
- Public API of `ommascore-core`: new fields in `ScoreParams` and `AcceptRules`, a new `PolicyError` variant.
- A policy without the new keys gives the same health, verdict and report as before.

### Tests

Golden cases 20 to 22 and `golden/fix/`, unit tests in `verdict.rs` and `fix.rs`, generated policies in the Python
parity test.

<!-- 2026-12-23-claude-drop-copied-scripts.md -->
## claude/drop-copied-scripts

Part of `B-261223-drop-copied-scripts-ommascore` (HQ backlog).

### What changed

- Deleted the copied HQ scripts nothing needs: session launch (`scripts/claude/`), `backlog.py` with its hook,
  test and priority table, `questions.sh` and `actions.sh`. `pydantic` went with the test.
- Recipe names stay: `cc-*` and the backlog ones print `n/a`; questions and actions call `gh` directly.
- The backlog page no longer describes item files.
- Kept: `scripts/docs/chores.py`, called by `just docs-chores` with `docs/CHORES.md`.

### Tests

The CI gate; the scanner is unchanged.

<!-- 2026-12-24-checker-rules-crate.md -->
## 2026-12-24: `claude/checker-rules-crate`

- Added the crate `ommascore-rules` (`publish = false`): rule catalogue, policy and skips, records, fixes and a test
  helper for checkers ([README](../../crates/rules/README.md); HQ `B-261224-shared-checker-rules-crate`, criterion 1).
- Added `schema/rule-catalogue-1.schema.json`; `just q-schema` writes it too.
- New dependencies of that crate only: `similar` (diffs) and `tempfile` (atomic write).
- Listed the code of docker-checks and tierline it would replace
  ([fit](../research/261224-shared-rules-fit.md)). No tool uses it yet.

<!-- 2026-12-24-checker-rules-dropped.md -->
## 2026-12-24: `claude/checker-rules-dropped`

- `ommascore-rules`: `Judged` has `dropped`, the findings of a rule that is off or limited to other paths, each with
  the reason, so a tool can name them (HQ `B-261224-shared-checker-rules-crate`).
- `ommascore-rules`: `Records::quiet` with a path counts only the records about that file. Before, a finding in
  another file left the rule without a record for this one.

<!-- 2026-12-24-docker-checks-records.md -->
## claude/fill-261224-ommascore-method-gaps

[strict@1 and strict@2 compared on docker-checks records](../research/261224-docker-checks-records.md): same verdict
without dated skips; with them `strict@2` rejects where `strict@1` accepts. No code change. Backlog:
`B-261224-ommascore-method-gaps`.

<!-- 2026-12-24-fix-docs-questions-answered-quote.md -->
## fix-docs-questions-answered-quote

### What changed

`just docs-questions --answered` quotes its search term, so it lists the answered questions. Before, the shell read
`>0` as a redirect: nothing was listed and a file named `0` was written.

<!-- 2026-12-24-method-gaps.md -->
## claude/method-gaps

Works on B-261224-ommascore-method-gaps.

### What changed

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

<!-- 2026-12-24-rule-shape-spec.md -->
## 2026-12-24: `docs/rule-shape-spec`

- Added [the shape of a checker's rules](../rule-shape.md): catalogue fields, strict by default, skips that need a
  reason, and what a skipped or not-run rule looks like in the records (HQ `B-261224-omma-rule-catalogue`).
