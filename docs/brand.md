# Brand book: ommascore

ommascore is a library of EvoCASLab. It has no logo of its own: it carries the lab's umbrella colours and is written as
the plain word **ommascore**. Colours, name and tagline live in [`brand/brand.yaml`](../brand/brand.yaml); no other
file defines them.

## Name

**ommascore**, lower-case for the package, the command and in code; **OmmaScore** names the standard (the record, the
health number and the verdict rules). Use of the name: [TRADEMARKS.md](../TRADEMARKS.md).

## Audience

Authors of checkers, scanners and quality gates who need their results counted and judged the same way in every tool.

## Mission

Turn check results into a health number and an accept or reject verdict that anyone can reproduce.

## Vision

Every checker speaks one record, and every result can be compared and judged again.

## Values

1. **Reproducible.** No IO, no clock, integer math; the golden cases are the contract.
2. **Fail closed.** No evidence is not a pass; a bad suppression does not hold.
3. **Named rules.** Every verdict says which policy, which version and which file hash decided it.
4. **Honest versions.** SemVer and a changelog entry per change, with breaking changes listed.

## Tagline

OmmaScore is a checking score: an open standard for quality assurance.

## Voice

Plain and exact, short sentences, no hype. Name the field, the rule and the number.

| Do | Do not |
| --- | --- |
| "`strict@1` rejects a fail of weight 40 or more" | "enterprise-grade risk scoring" |
| Say what is unknown | Call a missing result a pass |

## Logo rules

- ommascore has no mark. Where a picture is needed, use the EvoCASLab mark unchanged with the word "ommascore" next to
  it in the body font.
- Do not draw an ommascore-specific logo in this repo without a brand decision recorded in `docs/decisions/`.
