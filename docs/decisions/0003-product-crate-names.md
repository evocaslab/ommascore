---
id: 0003-product-crate-names
status: accepted
date: 2026-12-15
reopen_when: a crate name on crates.io is taken by someone else before the first upload, or the repo moves to another organisation
---

# Publish under the product name, not `evocaslab-*`

Accepted on 2026-12-15; the maintainer chose the names on 2026-12-13 (R-2612131506-718c).

## Context

The public-repo standard asks for registry names `evocaslab-<name>`. OmmaScore is an open standard with its own
name, and its crates are used by that name: `ommascore` (the command line), `ommascore-core`, `ommascore-sarif` and
`ommascore-import`. All four names were free on crates.io on 2026-12-13 (`ommascore-cli` was checked and is not
used; the binary crate is `ommascore`).

## Considered options

| Option | Fits | Cost | Hard to undo |
| --- | --- | --- | --- |
| **Product names** (chosen) | users search for the standard by its name | a recorded exception to the naming rule | yes, a published name stays |
| `evocaslab-<name>` | follows the naming rule | the crates are harder to find, or renamed later | yes |

## Decision

Publish the four crates under their product names. The accepted values are exactly: `ommascore`, `ommascore-core`,
`ommascore-sarif`, `ommascore-import`. Any other crate name that does not start with `evocaslab-` still fails the
`package-names` check of `repos-public-ready`.

## Consequences

- Good: users find the standard by its name; one name per crate, no later rename (a published name cannot be taken
  back).
- Bad: `repos-public-ready` reports `package-names` until HQ's checker reads accepted exceptions
  (`B-261128-public-ready-accepted-exceptions`); this record is the exception it reads.
- Nothing is published before the maintainer makes the first upload of each name (manual action: token or
  trusted-publisher setup on crates.io); the `publish` job of `release.yml` stays inert until
  `CRATES_IO_PUBLISH` is `true`.
