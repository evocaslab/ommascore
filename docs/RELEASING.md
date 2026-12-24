# Releasing

A release is a `vX.Y.Z` tag on `main`, made by the maintainer with `just release <version> push` (what it checks:
[README](../README.md)). `.github/workflows/release.yml` then makes the GitHub release, uploads the attested binaries and
runs the job `publish`, which uploads the crates to crates.io by trusted publishing, so no token is stored.

`publish` treats each crate by what crates.io has:

| On crates.io | The job |
| --- | --- |
| this version | skips it |
| the crate, not this version | uploads it |
| no such crate | does not upload it; a warning and the job summary name it, with the commands below |
| no answer, or any other | fails |

When `publish` fails, use "Re-run failed jobs": what was uploaded is skipped. "Re-run all jobs" stops at the job
`release`, because the GitHub release exists.

## First upload of a new crate

Trusted publishing can only be added to a crate that exists, so the maintainer makes the first upload with a token.
Wait for the job `publish` to be green first: a new crate needs the `ommascore-core` of the same version.

1. On <https://crates.io/settings/tokens> create a token with the scope `publish-new`, the crate pattern
   `ommascore-*` and the shortest expiry.
2. Upload from a clean checkout of the tag. For `v0.4.0` the new crates are `ommascore-rules` and `ommascore-import`:

   ```bash
   git clone --branch v0.4.0 --depth 1 https://github.com/evocaslab/ommascore.git ommascore-v0.4.0
   ```

   ```bash
   cd ommascore-v0.4.0
   ```

   Paste the token at the prompt; it is not shown and not stored:

   ```bash
   read -rs CARGO_REGISTRY_TOKEN && export CARGO_REGISTRY_TOKEN
   ```

   ```bash
   CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo publish --dry-run --locked -p ommascore-rules -p ommascore-import
   ```

   ```bash
   CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo publish --locked -p ommascore-rules -p ommascore-import
   ```

   ```bash
   unset CARGO_REGISTRY_TOKEN
   ```

   Without the variable cargo refuses `ommascore-core` as too new: `.cargo/config.toml` has a 7-day cooldown. It holds
   for these two commands only, and `--locked` keeps every other dependency at the version in `Cargo.lock`.
3. Revoke the token on the same page.
4. On the page of each new crate, Settings, Trusted Publishing, add a GitHub publisher:

| Field | Value |
| --- | --- |
| Repository owner | `evocaslab` |
| Repository name | `ommascore` |
| Workflow filename | `release.yml` |
| Environment | `crates-io` |

From then on the job uploads the crate. A crate without this publisher makes the next release's upload fail.

A published version cannot be replaced: yank a bad one and release the next patch.
