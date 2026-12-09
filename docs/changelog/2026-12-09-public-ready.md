# claude/public-ready: the files needed before the repo can be public

- Licence `MIT OR Apache-2.0` (LICENSE, LICENSE-MIT, LICENSE-APACHE, TRADEMARKS.md, decision 0001) and SECURITY.md.
- Brand kit, user stories, dossier, an agent skill and the README sections for them.
- `ci.yml` moved out of the drafts, `release.yml` added, `nightly.yml` on GitHub-hosted runners only.
- `deny.toml` bans network and async-runtime crates; the hygiene tests cover every workflow and its runner.

Tests: `crates/app/tests/stories.rs` runs each user-story acceptance line against the built binary.

The repo's visibility did not change; that is the maintainer's step.
