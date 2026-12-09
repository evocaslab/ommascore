---
id: 0001-licence
status: proposed
date: 2026-12-09
reopen_when: the maintainer chooses other terms, or a part under another licence is added
---

# Licence of the code, the docs and the name

## Context

The repository is to become public and had no licence file. The terms follow the other public EvoCASLab Rust
libraries. This record is a proposal until the maintainer confirms it.

## Considered options

| Option | Fits | Cost | Hard to undo |
| --- | --- | --- | --- |
| **`MIT OR Apache-2.0`** (chosen) | usual for Rust libraries, same as the sibling libraries | two licence files | yes, for published copies |
| `Apache-2.0` only | has a patent grant | stricter for small users | yes |
| Proprietary | keeps all rights | nobody may use a public copy | no |

## Decision

Code is `MIT OR Apache-2.0`, documentation is CC BY 4.0, and the name is reserved (`TRADEMARKS.md`).

## Consequences

- Good: other projects can depend on the crates under familiar terms.
- Bad: the terms of a published copy cannot be taken back, and two licence files must be kept.
