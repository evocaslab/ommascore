---
id: 0005-no-part-parent-rollup
status: accepted
date: 2026-12-23
reopen_when: a consumer asks for health per parent part
---

# No rollup along `part.parent`

## Status

accepted

## Context

`--by part` gives health and coverage per part (`kind` and `id`). A record may name a `part.parent`, and the proposal
was to roll the children's records up into the parent.

`parent` is a bare id that nothing checks, so a rollup needs rules for every way it can be wrong:

- it has no `kind`, while a part is identified by kind and id (a `package` and a `directory` may share an id);
- records of one part may name different parents, or none;
- a parent may have no record of its own, and the chain may hold a cycle.

Every implementation would have to settle these the same way, for a number that changes no verdict. No consumer has
asked for it.

## Considered options

| Option | Fits | Cost | Hard to undo |
| --- | --- | --- | --- |
| **Carry `parent`, keep `parts` flat** (chosen) | a consumer rolls up its own tree | no built-in health per parent | no, a rollup can be added later |
| Roll records up into `part.parent` | one number per parent | every implementation needs the same rules, see above | yes, published numbers change |

## Decision

`parent` stays data that is carried and not interpreted. `parts` stays a flat list.

## Consequences

- A consumer that knows its own tree rolls it up itself: group the records by the subtree and aggregate the group.
- A verdict per area is already possible: give the area its own `subject`.
- Revisit when a consumer needs it and the record says which kind the parent is.
