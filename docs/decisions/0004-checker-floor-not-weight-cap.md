---
id: 0004-checker-floor-not-weight-cap
status: accepted
date: 2026-12-23
reopen_when: a consumer shows a case where many passes of one checker hide another's warnings despite the floor
---

# A health floor per checker, not a weight cap

## Status

accepted

## Context

A checker that sends hundreds of easy `pass` records lifts the pooled health, so another checker's warnings can end
above `min_health`. The proposal was an anti-dilution weight cap per checker or category.

A cap changes the health number itself, and that has costs:

- A cap as a share of the total is circular (capping one checker changes the total), so it needs an iterative
  redistribution in integer arithmetic that every implementation must reproduce exactly.
- It cuts both ways: capping a checker with many *fails* raises health, so a policy meant to be stricter could accept
  what `strict@1` rejects.
- Health would no longer be a weighted mean that a person can recompute from the records.
- A record has no category, so "per category" would need a new record field.

## Considered options

| Option | Fits | Cost | Hard to undo |
| --- | --- | --- | --- |
| **Floor per checker** (chosen) | each checker must pass on its own records | the pooled health can still be diluted | no, an optional policy key |
| Weight cap per checker or category | limits how far one checker moves the pooled number | changes the health number, see above | yes, every implementation must reproduce it |

## Decision

No weight cap. A policy may set `[accept] min_checker_health = N`: the health of each checker's own records must reach
`N`. Passes of one checker cannot enter another checker's number, so there is nothing to dilute. Health, coverage and
reports of a policy without the key are unchanged, and the key can only make a policy stricter.

## Consequences

- The pooled health number can still be dilute; the verdict cannot be, when the policy sets the floor.
- A checker that pads its **own** findings with its own easy passes is not caught. `no_fail_at` and the critical cap
  still bound that for fails, and the padding is visible in the checker's records.
- The `checker` field is the producer's claim: records split under invented names are judged per name, and records
  with no name form one group. `required_checkers` names the checkers a policy trusts.
- Categories stay out of the record. If a consumer needs them, that is a new decision.
