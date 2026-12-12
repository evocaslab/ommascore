---
id: B-261212-next-improvements
repo: evocaslab/ommascore
title: Make OmmaScore the one record every checker prints: Python binding, adapters, baseline diff, per-part health
status: todo
area: review
requested: 2026-12-12
request: R-2612120103-2110
priority: 10
size: l
outcome: a checker in Python, Rust or any CI tool can emit `check-result/1`, get the same verdict, and see what changed since the last run
---

# Next improvements for OmmaScore

The maintainer asked (R-2612120103-2110) what to improve, and proposed that the maintainer's own checkers all report in
OmmaScore records, internal ones too. Read 2026-12-12: the library has the record, the schema, health, the critical cap,
the policies `strict@1` and `standard@1`, suppressions and 15 golden cases; it has a Rust core and a small CLI. Its
architecture note says Python and Vue bindings come "later". SARIF is known only to the scanner repo, not here.

## Plan

1. **Python binding (first, because the internal checkers are Python).** A pure-Python module (no compiled code, one
   file) that reads and validates a record and computes health and the verdict, passing the same `golden/` cases as
   Rust (the README already says every binding must). Until it exists, a Python checker prints JSON lines and pipes them
   to `ommascore verdict`: that works today and is the documented path.
2. **Adapters in, not only scanners.** `ommascore import --from sarif|junit|clippy-json|semgrep-json|cargo-deny` turns
   a tool's output into records with a mapping table (level to outcome and severity, rule id to check, path to `part`),
   so a project gets a verdict from tools it already runs. One adapter per release, each with golden input and output.
3. **Baseline and diff.** `ommascore diff old.jsonl new.jsonl`: new failures, fixed ones, health delta, a verdict on
   "no new failures" so legacy debt does not block a pipeline (the `baseline:<file>` suppression state exists; this
   makes it first-class and checks that a baseline entry still matches something).
4. **Health per part and per subject.** `--by part` prints health for each `part` (crate, directory, service) beside
   the one number; `--by subject` runs the verdict per subject for a mixed file instead of refusing it (the refusal
   stays for the library call). A dashboard needs both.
5. **Explain.** `ommascore explain` names the rule or record that decided, with the suppressions that did or did not
   hold; one line per failed rule, text and `--json`.
6. **Output for where people look.** SARIF output (GitHub code scanning), a Markdown summary for a PR comment or the
   Actions job summary, and a shields-style badge value (`health 87`), so a verdict is visible without the CLI.
7. **Distribution.** Release binaries per platform and a SHA-pinned GitHub Action (`uses`, input: a records file,
   output: verdict) beside `cargo install`, so CI needs no Rust toolchain; publish `ommascore-core` on crates.io once
   the record is at 1.0.
8. **Spec for third parties.** Publish `golden/` and the JSON Schema as a versioned conformance kit with a short
   "write your own binding" page, a `check-result/2` rule (additive fields only in a minor, a removed field in a
   major), and a public statement of what the score does not claim.

## Done when

- A Python checker in another repo prints records, its verdict equals the Rust verdict on all golden cases.
- At least the SARIF adapter, `diff` and `--by part` ship with golden cases and a test each.
- The Action runs in a sample repo's CI and fails the job on a `reject` verdict.

## Not in scope

A hosted service or dashboard; changing the scoring rules (that is a policy version, `strict@2`).

## Open

Order of steps 2 to 6 (default: as listed; the Python binding and the Action first, because HQ's checkers need them).
Whether `import` lives here or in the scanner repo (default: here for formats with a stable schema, scanner repo for
anything that runs a tool).
