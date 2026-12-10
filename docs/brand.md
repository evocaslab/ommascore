# Brand book: ommascore

ommascore is a library of EvoCASLab. It has no logo of its own: it carries the lab's umbrella colours and is written as
the plain word **ommascore**. Colours, name and tagline live in [`brand/brand.yaml`](../brand/brand.yaml); no other
file defines them.

## Name

**ommascore**, lower-case for the package, the command and in code; **OmmaScore** names the standard (the record, the
health number and the verdict rules). Use of the name: [TRADEMARKS.md](../TRADEMARKS.md). There is no short form:
write **OmmaScore** in full.

**Family:** Omma is the umbrella, OmmaScore the standard, `ommascore-core` the library, `ommascore` the command, and
ommascan a scanner that builds on it.

**Specification:** the record format is `check-result/1`
([JSON Schema](../schema/check-result-1.schema.json)); the calculation is fixed by the golden cases in `golden/`. A
link that must not move points at a release tag, not at `main`.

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

## Badge

![uses OmmaScore](../brand/badges/uses-ommascore.svg)

[`brand/badges/uses-ommascore.svg`](../brand/badges/uses-ommascore.svg) is for a README of a project that uses the
record format, the severity bands or the verdict rules. It says "uses", not "scored by" or "certified": it is not an
endorsement (see [TRADEMARKS.md](../TRADEMARKS.md)).

```markdown
[![uses OmmaScore](https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/badges/uses-ommascore.svg)](https://github.com/evocaslab/ommascore)
```

## Logo rules

- ommascore has no mark. Where a picture is needed, use the EvoCASLab mark unchanged with the word "ommascore" next to
  it in the body font.
- Do not draw an ommascore-specific logo in this repo without a brand decision recorded in `docs/decisions/`.
