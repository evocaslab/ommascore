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

## Version 2 is defined (2026-12-24)

The four fields and the `flag:` kind of the table below are `check-result/2` (spec, "Version 2"). Decided with it:

- `schema` is written only by version 2; `check-result/1` named in a record is refused, as version 1 has no such key.
- `finding` separates two findings only when both records have one, so a version 1 baseline still compares.
- `verdict-report/1` and `diff-report/1` stay: they hold the records as read, and their schemas list the new keys.
- A version 2 key set to `null` in a record without `schema` is read as absent; the version 1 schema refuses it.
- The importers and `ommascore-sarif` write version 1 unless asked (`--record 2`).

## Consequences

- Producers keep writing version 1 until they need a new field, and readers are released before producers.
- `fix` and `location` wait for that step.

## What version 2 was asked for

Asked for by the first tool with a full rule catalogue. A version 1 reader refuses the whole input on any of them (an
unknown key, or a `suppression.where` of another kind; exit 2), so none fits version 1:

| Need | Version 2 field | Until then |
| --- | --- | --- |
| two findings of one rule in one file, one fixed and one new: `diff` sees no change (a finding **added** is seen) | an optional `finding` id, stable when lines move, part of a finding's identity | make the part finer, when the tool has a stable one |
| the line of a finding, how to fix it, the rule's page | optional `location`, `fix`, `url` | put them in `evidence` |
| a skip given for one run (a command flag) | a `flag:<name>` kind of `suppression.where` | name the file that holds the flag (`file:<path>`) |

Comparing `evidence` to tell findings apart was not chosen: line numbers move, so an edit above a finding would report
it as new.
