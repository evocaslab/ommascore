# fix/spec-gaps-records

## What changed

- Suppressions use the design's fields (`who`, `why`, `added`, `until`, `where`, `state`) and hold at most 90 days
  after `added`.
- The JSON Schema and the record type accept the same records (legacy `severity`, blank `subject` and `check`,
  impossible dates, `where`).
- `aggregate()` and `verdict()` refuse records of different subjects.

Breaking changes are listed in [CHANGELOG.md](../../CHANGELOG.md).

## Tests

Unit tests for the suppression window and the refusals, a schema-against-type parity test, an exhaustive date-pattern
test and golden cases 13 (90-day cap), 14 (invalid date) and 15 (mixed subjects).

## Skipped

- Two differences the listed gaps do not cover stay: JSON Schema counts `50.0` as an integer, the type does not; the
  derived reader also takes a record written as an array.
- The rest of the item: conversion table, `new-only@1`, per-part verdicts, bindings, the release tag, CI.
