# Contributing to OmmaScore

Open an issue or a pull request. A change to a scoring rule changes the standard: it comes with a golden case in
`golden/` that shows the new behaviour, and the Python binding in `bindings/python/` must answer it like the Rust crate.
`just q-check` must pass; the other rules for changes are in [AGENTS.md](AGENTS.md).

## Develop

```bash
just q-fast      # edit loop: fmt, clippy, ruff, ty on changed files
just q-schema    # rewrite the files in schema/ after a record, report or catalogue change
just q-check     # full gate: fmt, clippy -D warnings, doc, nextest + doc tests, cargo-deny, packaging, script checks, Vue
just q-clippy    # clippy only; q-test runs the tests, q-deny the supply-chain check (network)
just docs-site   # rewrite the docs site after a change to its sources, this README or the specification
just docs-site-diagrams  # redraw its diagram after a change in docs/architecture/score/ (needs evocaslab-atlas)
just docs-site-check     # the site is current and axe finds no WCAG 2.2 AA fault (Node, Chrome or Chromium)
just release-check   # on a clean main: the tag equals the `version` in Cargo.toml
just release 0.4.0   # tag v0.4.0 locally (maintainer's step); add `push` to push main and the tag
```

`just release` needs a clean `main`, that version in `Cargo.toml`, a `## [0.4.0]` section in `CHANGELOG.md` and a gate
pass for the tree (`just q-check`). With `push` it also pushes the tag.

In a new worktree, run the maintainer's `repos-prepare <worktree path>` before the first commit, where you have it:
it fetches the hooks and dependencies and compiles the workspace (`dev-flow.toml`), so the commit hooks need no
network. Hook revisions are updated by hand (`just setup-upgrade`), never by a commit.

Workflows, all on GitHub-hosted runners with actions pinned by commit SHA: `ci` runs `just q-check` on pushes to `main`
and on pull requests; `dev-flow` checks the development-flow rules (`tierline check`) on the same events; `scan` runs a static scan on pushes to `main` and on pull requests (it skips with a
notice while the hosted runner has no scanner); `nightly` runs `just q-check` on `main` every night at 01:17 UTC (`gh workflow run nightly.yml` starts it by
hand); `release` turns a pushed `vX.Y.Z` tag into a GitHub release with the attested binaries the action downloads and, once the maintainer has set up trusted
publishing, uploads the crates to crates.io ([releasing](docs/RELEASING.md), with the first upload of a new crate);
`release-build` is its build, one archive per platform, and runs alone as a dry run on a pull request that touches it.

Security reports: [SECURITY.md](SECURITY.md).

New code goes into `crates/`; add an adapter crate per outside system. Lints are in the root `Cargo.toml`.

The docs site is [docs/site/](docs/site/index.html): try records and see the verdict live, how a verdict is made, the
specification. The `Pages` workflow publishes it on a merge to `main`. To open it from a clone:
`python -m http.server -d docs/site` (any static file server works), then <http://localhost:8000/>.

## How this is built

Most of this code and documentation is written by AI coding agents (Claude Code and others) under the maintainer's
direction. Changes pass the repository's automated checks before they land: tests, lints, secret and dependency scans.
Not every line is reviewed by a person. The working rules are in [AGENTS.md](AGENTS.md).

## Licence of your contribution

What you submit is licensed like the rest of the repository: code, schemas and golden cases `MIT OR Apache-2.0`,
documentation CC BY 4.0, with no extra terms. The name and logo stay as [TRADEMARKS.md](TRADEMARKS.md) says.

Sign off each commit with `git commit --signoff`. The `Signed-off-by` line certifies the
[Developer Certificate of Origin 1.1](https://developercertificate.org/); no contributor agreement is asked for.
