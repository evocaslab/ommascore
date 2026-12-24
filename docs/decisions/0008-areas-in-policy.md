---
id: 0008-areas-in-policy
status: accepted
date: 2026-12-25
reopen_when: a consumer needs a producer to state the area of a record that no check or checker name can tell
---

# The policy gives the area, not the record

## Status

accepted

## Context

One health number per subject lets a strong area hide a weak one, so the report should show health per area (security,
tests, style). A record has no area. `part` is where in the subject a record is (a crate, a file, a service) and is part
of a finding's identity in `diff`, so it cannot also say what kind of concern it is.

## Considered options

| Option | Fits | Cost | Hard to undo |
| --- | --- | --- | --- |
| **`[areas]` in the policy**, by check id or checker (chosen) | the consumer decides, as with `[score.weights]`; no producer changes | a consumer writes a policy file | no |
| A new record field `area` | producers know their kind | a new schema id, `check-result/3` ([0007](0007-record-versioning.md)), and older readers refuse its records | yes |
| A new `part.kind`, `area` | no new field | the same new schema id, and a record could not name both its file and its area | yes |
| Give each area its own `subject` | works today | one verdict and one file per area, no total | no |

## Decision

A policy file may have `[areas.checks]` and `[areas.checkers]`. The report then has `areas` and `weakest_area`; records
the table does not name are listed with `area` `null` ("no area given"). Nothing is inferred from names or paths. The
table changes no number of the whole set and no verdict. The built-in policies have no areas.

## Consequences

- No record version and no importer changes; the reports of every policy without `[areas]` are unchanged.
- There are no areas without a policy file.
- An older implementation refuses a policy file with `[areas]` as an unknown key, so it fails closed.
- This answers the "new decision" that [0004](0004-checker-floor-not-weight-cap.md) asked for before categories.
