---
id: 0007-record-versioning
status: accepted
date: 2026-12-24
reopen_when: a field such as `fix` or `location` is to be added to the record
---

# A new record field means a new schema id

## Status

accepted

## Context

A reader refuses an unknown key, so that a misspelt `suppression` or `weight` cannot pass unnoticed. So the record
cannot grow within `check-result/1`: an old reader would refuse a record with a new field.

## Considered options

| Option | Fits | Cost | Hard to undo |
| --- | --- | --- | --- |
| **`check-result/2`, named in the record** (chosen) | refusing unknown keys stays | readers carry two versions | no |
| Ignore unknown keys from now on | fields can be added freely | a misspelt key is silently lost; old readers still refuse | yes |
| An `extensions` object | growth without versions | old readers refuse it too, so it needs one version step anyway | yes |

## Decision

Nothing changes now. The first record with a new field carries `"schema": "check-result/2"`; a record without `schema`
is `check-result/1`. A reader of version 2 accepts both and applies each version's key list, so unknown keys stay
refused. A version 1 reader refuses a version 2 record, which fails closed. The new field is optional and changes no
number; a field that changes a number is a new policy or report version too.

## Consequences

- Producers keep writing version 1 until they need a new field, and readers are released before producers.
- `fix` and `location` wait for that step.
