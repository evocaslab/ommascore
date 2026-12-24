# Instructions for AI agents

Keep `ARCHITECTURE.md` current: a change that adds or removes a container, store, external system or state updates it
and its "Reviewed against the code on" date in the same commit (a stub says "Not yet reviewed." until a person has read the code).

Keep this project simple, readable and easy to extend. Prefer the smallest change that solves
the task; do not refactor outside its scope unless asked.

General practices (Python style, typing, data, errors and logging, CLI/GUI, tests, subagents)
are written as shared practice pages outside this repo; they are named below by file name.
This file holds only what is specific to this repo; it wins where the two differ.

- The README is the front door: it starts with how to run the repo and is updated in the same commit as any change to a command, recipe, config key, check or layout; run its Quick start once before landing (shared practice `docs-match-code.md`).

## Read when

| Task | Read |
| --- | --- |
| Branching, landing | "Git flow" below; shared practice `git-worktrees-and-autoland.md` |
| Checks, the gate | shared practices `quality-gate.md`, `lint-strictness.md` |
| Writing Python, tests | shared practices `python-style.md`, `testing.md` |
| Dependencies, `just` recipes, scripts | shared practices `tooling-and-deps.md`, `just-task-runner.md` |
| Architecture page, diagrams | `ARCHITECTURE.md`; shared practice `architecture-diagrams.md` |
| Backlog, chores, changelog, decisions | [docs/README.md](docs/README.md) |
| Delegating to subagents or the local model | [docs/agents/subagents.md](docs/agents/subagents.md) |
| Long unattended sessions (`/autopilot`) | shared practice `autonomous-sessions.md` |
| Running a service: health, logs, incidents, data, releases | "Operations" below |
| Setting up a machine | `just setup-all`; shared practice `dev-environment.md` |

## Workflow

1. Never edit on `main`: work in a branch inside a worktree (below). Read-only questions need no branch.
2. Read the relevant code and tests before editing.
3. Make the narrowest change, with tests for changed behavior.
4. Track work in HQ's backlog ("Tasks live in HQ" below): every request not finished in the same session, and
   every follow-up you leave for later, is filed there at once.
   Questions for the maintainer are `maintainer-question` GitHub issues, asked with `just docs-questions-ask`;
   do not stop for them (take the safe, reversible option meanwhile and say so in
   the question). Rules: shared practice `maintainer-questions.md`.
   A step only the maintainer can do (deploy, publish, login) is a `manual-action` issue
   (`just docs-actions-add`, list with `just docs-actions`), never only a line in chat.
5. `just q-fast` while editing; `just q-check` (the full gate) before calling it done.
6. Land (below) and report what landed and which checks ran.

## Code rules

- Checks run in their strictest mode (ruff `ALL`, basedpyright `all` + `failOnWarnings`, pytest strict options and
  `filterwarnings = ["error"]`, shellcheck `enable=all`). Fix, don't silence: fix the code, then make the types
  stricter, then restructure; only then suppress one line with a rule code and a reason, or turn a rule off in config
  with a commented reason. Never a bare `# noqa` or `# type: ignore`, a `cast`, a skipped test, a lowered threshold,
  `continue-on-error` or `|| true` on a check. Details:
  shared practice `lint-strictness.md`.
- Dependencies resolve with a 7-day cooldown (`[tool.uv] exclude-newer = "7 days"`); an urgent fix gets
  `exclude-newer-package` after reading its advisory. Never commit a secret: the gitleaks hook stops it, a real hit
  is rotated. Details: shared practice `supply-chain-security.md`.
- What the checks fetch is pinned by content: hook repos by commit SHA (`rev: <sha>  # frozen: <tag>`); the root
  `pyproject.toml` cooldown also covers the `uv run --script` helpers under `scripts/`.
- Conformance: hook-revs-by-sha, uv-scripts-cooldown
- **Needs**: `needs.yaml` states what the repo needs per context (tools, packages, services, display, env names,
  network); add a new need in the same commit that introduces it, then `needs lint` and `render` (the README
  table between the markers is generated). Never copy a pinned version into it. `needs` is an installed app (`evocaslab-needs`, pinned where the hooks call it). Details:
  shared practice `needs-by-context.md`.
- Change repo files with the Edit and Write tools, never `cat >`, `sed -i` or a heredoc through Bash: the command guard
  denies them and every denial costs a turn. For a change in many files, Write a script and run it. Reasons:
  shared practice `agent-instructions.md`.
- Conformance: edit-rule-present
- Development flow ([HQ dev-flow](https://github.com/evocaslab/hq/blob/main/practices/dev-flow.md)): this repo follows the shared practice `dev-flow.md`:
  every change lands through its tiers (commit hooks, push hooks, `just q-check` on the merge result, release check).
  What runs where today is the Atlas model `docs/architecture/dev-flow/`; update it in the commit that changes a tier.
- Conformance: dev-flow
- T0 commit: `git commit` runs the `prek` pre-commit hooks (the maintainer's `repos-commit` tool wraps it).
  T1 push: `git push` runs the `pre-push` hooks; `just q-gate-bg` by hand is advisory.
  T2 landing: a pull request with the required check `gate`, which runs `just q-check` (the maintainer's
  `repos-ship evocaslab/ommascore <branch>` opens it).
  T3 after merge: `ci.yml` and `dev-flow.yml` (both also on pull requests). T4 nightly: `nightly.yml`. A red T3 or T4
  blocks a deploy and a release tag, never a landing.
- A refusal at commit or landing is fixed at its cause on the branch, then run again. Never `--no-verify` or `SKIP=`,
  never a hand-written push to main; a weakened gate needs a `Gate-change:` line.
- WIP is committed and pushed to the work branch too. An unlanded or WIP branch merges `origin/main` first, then
  continues, and lands only by the dev flow.
- Accessibility: every UI targets WCAG 2.2 AA; a web variant's gate runs `eslint-plugin-vuejs-accessibility`
  `flat/recommended` as errors and an axe check with a canary that must fail
  (shared practice `accessibility.md`).

Agents that **use** the tool read `skills/ommascore/SKILL.md`; a change to a command, flag or exit code updates it.

## Slow tests

Every full run prints the slowest tests: pytest `--durations=10 --durations-min=1.0` (in `pyproject.toml`; a variant
adds Vitest `slowTestThreshold: 300` or nextest `slow-timeout`, see its section). Do not raise them to hide a slow test;
fix the test or file a backlog item.
Details: shared practice `continuous-improvement.md`.

## Gate integrity

- Never weaken a gate to get green: no skipped, `xfail`ed or deleted tests, removed assertions, raised timeouts,
  `--no-verify`, or bare suppressions, unless the commit carries a `Gate-change: <reason>` line.
  Details: shared practice `review-lenses.md`.
- Run `just q-integrity` on the branch before landing.
- The command guard hook (blocks `rm -rf ~`, force-push to main, `--no-verify`) is user-level in `~/.claude`; nothing
  to do per repo. Details: shared practice `agent-security.md`.

## Commands

`just` lists every recipe. While editing: `just q-fast`; before calling it done: `just q-check` (the full gate, which
records a pass `just q-passed` checks); before landing: `just q-integrity`. The other gate stages, secrets, backlog,
questions, chores and setup recipes are in [docs/agents/commands.md](docs/agents/commands.md). markdownlint (a prek hook)
needs Node.js on PATH.

## Git flow

```bash
git fetch origin
git worktree add -b <type>/<short-name> .claude/worktrees/<short-name> origin/main
```

- Commits are Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `refactor:`, `test:`).
- Branches: `feat/…`, `fix/…`, `chore/…`, `docs/…`. Worktrees stay in `.claude/worktrees/` (gitignored).
- Push every commit right away; work in progress goes to the work branch only. Never leave `main` ahead of
  `origin/main`.
- Land when the gate is green, only by the T2 step of the development flow, which merges `origin/main` first and
  gates the merged tree; then remove the worktree and run `just git-cleanup`.
- Do not land, and ask instead, when the user wants to review first or asked for a PR, the gate
  fails, a merge conflict was not trivial, or the change is hard to undo (data, secrets, CI, deploy).

## Layout

- uv workspace: the root `pyproject.toml` holds only shared tooling; installable members live in
  `packages/<name>/` (src layout, a `py.typed` marker, tests in `packages/<name>/tests/`); tests of the
  repo scripts (`scripts/`) live in `tests/`.
- `justfile` imports one module per area from `just/<module>.just`; recipes are `<prefix>-<action>`
  with a one-line comment above. Longer shell goes to `scripts/<module>/`.

| Prefix | Group | Module | Area |
| --- | --- | --- | --- |
| `q-` | `quality` | `quality.just` | lint, types, tests, the gate |
| `git-` | `git` | `git.just` | branch and worktree housekeeping |
| `dev-` | `dev` | `dev.just` | `dev-run`, `dev-build`: `n/a` stubs until the repo has an app (variants replace them) |
| `docs-` | `docs` | `docs.just` | maintainer questions and actions, chores |
| `setup-` | `setup` | `setup.just` | machine setup, check, upgrade, uv pins |
| `cc-` | `claude` | `claude.just` | n/a stubs: Claude Code sessions are started from HQ |
| `release-` | `release` | `release.just` | release checks before tagging |

A new area gets a new module, prefix and group, an `import` in `justfile`, and a row here. Scripts are
bash 3.2 compatible (`set -euo pipefail`, usage header, executable bit); Python helpers are uv scripts
(`#!/usr/bin/env -S uv run --script`, PEP 723), never bare `python3`.

## Operations

Rules for a repo that runs a service or keeps data; mark a rule "n/a" in the repo's own file when it does not
apply yet. Start from the stubs `docs/runbook.md` and `docs/incidents/`.

- Observability and incidents (shared practice `observability-and-incidents.md`),
  once a service runs unattended: liveness and readiness routes, structured logs without secrets, an external check
  that tells the maintainer; keep `docs/runbook.md` current in the same branch as any change to a failure mode;
  after an incident write `docs/incidents/I-YYMMDD-<slug>.md` and turn each follow-up into a backlog item.
- Backup and restore (shared practice `backup-and-restore.md`), once
  the repo keeps data: inventory, RPO and RTO in the runbook; a scheduled, verified backup with a copy off the host
  (SQLite: online backup API, never `cp` a live database); a restore drill before the repo counts as done and then
  quarterly (a row in `docs/CHORES.md`). State is declared in `backup.yaml` (`stateless: true` while there is none);
  a new volume or database gets its entry in the same change.
- Releases and versions (shared practice `releases-and-versions.md`):
  cut from a green `main` by a recipe, never by hand; `just release-check` (`scripts/release/check.sh`) fails when
  the tag differs from the pyproject version, the tree is dirty or the tag exists (point it at the released
  package's pyproject); SemVer for packages; release notes from `docs/changelog/`; publishing and promoting to
  production are the maintainer's steps; a service keeps the previous release and pre-migration backup for rollback.
- Versioning: SemVer, one version for every crate in `[workspace.package]` of `Cargo.toml` (and in the
  `ommascore_core` workspace dependency), tagged `vX.Y.Z`. Consumers pin the tag or the crates.io version. The `publish`
  job of `release.yml` uploads the crates to crates.io; the first upload of a new crate needs a temporary secret
  ([docs/RELEASING.md](docs/RELEASING.md)).
- Release archives are built by the repo's own `release.yml`, not the shared release kit (`rust-cli-release` of
  `evocaslab/.github`): the kit builds one binary per call, and the GitHub Action here downloads one archive with all three.

## Rust service

This repo is a Rust workspace service (variant `rust-workspace` of the template; rules: the shared practices
`rust-service.md` and `rust-service-tooling.md`). Where it differs
from the text above, this section wins.

- The uv/Python part (`scripts/`, `tests/`) is repo tooling only; the code is the cargo workspace in `crates/`:
  `core/` (package `ommascore-core`: pure domain, no IO, no async), `app/` (package `ommascore`: the binary),
  `sarif/` (package `ommascore-sarif`: the SARIF converter) and `rules/` (package `ommascore-rules`: what checkers
  share). Add an adapter crate per outside system
  and an API crate when a second one is needed; never put IO into core.
- Lints live in the root `Cargo.toml` `[workspace.lints]` and every member has `[lints] workspace = true`; no
  `#![deny]`/`#![allow]` at crate roots. Suppress with `#[expect(lint, reason = "...")]` only. Production code has no
  `unwrap`, `expect`, `panic`, `println!`; the binary writes through `writeln!`.
- Versions and features are declared once in `[workspace.dependencies]`; members write `dep.workspace = true`.
  `Cargo.lock` is committed and every command uses `--locked`. `rust-toolchain.toml` pins the compiler;
  `rust-version` equals its minor.
- The gate runs `cargo fmt --check`, clippy `-D warnings`, `cargo doc`, `cargo nextest` plus doc tests,
  `cargo deny check` and `cargo publish --dry-run` of the workspace (both need the network). Hooks: `rust-fmt` and `rust-clippy` on commit,
  the rest on push.
- Slow tests: `.config/nextest.toml` sets `slow-timeout` and shows slow tests in the final status (rule: "Slow tests"
  above); do not raise it to hide a slow test.
- Releases: `just release <version> [push]` tags after `just release-check`, which compares the tag
  with `[workspace.package] version` in `Cargo.toml`, a gate pass and a `CHANGELOG.md` section. The pass is the local record or the green
  `ci.yml` run of that commit on `main` (`scripts/release/gate_passed.sh`).
- Run the gate as a background job with `just q-gate-bg` and read it with `just q-gate-result`, never a hand-rolled
  `just q-check > log; tail` chain (shared practice `prepared-commands.md`).

## Tasks live in HQ

This repo keeps no `docs/backlog/B-*.md` files: its tasks live in HQ's backlog (`backlog_repo.source = hub`,
exported at `e9def6a4c0c314c8c9df6772f762ae5ae96b2d96`). Pick, claim, note, file and close them with the `hq` MCP (`backlog_next`,
`backlog_file`, `backlog_done`) or `hq backlog`; the `no-backlog-files` hook refuses an item file. The old
text of an item: `git show e9def6a4c0c314c8c9df6772f762ae5ae96b2d96:docs/backlog/<id>.md`. Practice:
[tasks-in-hq](https://github.com/evocaslab/hq/blob/main/practices/tasks-in-hq.md).
