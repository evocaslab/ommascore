# Brand book: ommascore

ommascore is a library of EvoCASLab. It carries the lab's umbrella colours and has a **draft** mark of its own
([decision 0002](decisions/0002-own-mark.md), proposed). Colours, name and tagline live in [`brand/brand.yaml`](../brand/brand.yaml); no other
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

## Logo

![OmmaScore mark (draft)](../brand/logo-mark.svg)

A draft, not accepted yet ([decision 0002](decisions/0002-own-mark.md)). A hexagon is one cell of an eye (Greek
*omma*). Five of its six sides are filled, the level of a health number; the check inside is the verdict. The picture is
not a real score: write the number and the word "accept" or "reject" in text.

| File | Use |
| --- | --- |
| [`logo-mark.svg`](../brand/logo-mark.svg) | default; follows the light or dark colour scheme |
| [`logo-mark-light.svg`](../brand/logo-mark-light.svg) | light backgrounds, where a colour scheme rule is not read |
| [`logo-mark-dark.svg`](../brand/logo-mark-dark.svg) | dark backgrounds, same |
| [`logo-mark-animated.svg`](../brand/logo-mark-animated.svg) | draws the ring, then the check, once; still under reduced motion |

## Logo rules

- Do not recolour, rotate or fill the mark further, and do not put a number inside it.
- Write the name next to it as text in the body font.
- A change to the mark needs a brand decision recorded in `docs/decisions/`.
