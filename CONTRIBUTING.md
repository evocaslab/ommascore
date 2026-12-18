# Contributing to OmmaScore

Open an issue or a pull request. A change to a scoring rule changes the standard: it comes with a golden case in
`golden/` that shows the new behaviour, and the Python binding in `bindings/python/` must answer it like the Rust crate.
`just q-check` must pass; the other rules for changes are in [AGENTS.md](AGENTS.md).

## Licence of your contribution

What you submit is licensed like the rest of the repository: code, schemas and golden cases `MIT OR Apache-2.0`,
documentation CC BY 4.0, with no extra terms. The name and logo stay as [TRADEMARKS.md](TRADEMARKS.md) says.

Sign off each commit with `git commit --signoff`. The `Signed-off-by` line certifies the
[Developer Certificate of Origin 1.1](https://developercertificate.org/); no contributor agreement is asked for.
