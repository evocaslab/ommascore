# Which checkers emit `check-result/1`

One line per public tool that checks something, read from the code on each repo's `main` on 2026-12-24. "Yes" means the
tool itself writes [`check-result/1`](spec.md#the-record-check-result1) records. Emitting records is step 1 of
[adopting the rule shape](rule-shape.md#adopting-it); this page says nothing about the other steps.

| Tool | Records | How, or why not | Where (commit, file:line) |
| --- | --- | --- | --- |
| [tierline](https://github.com/evocaslab/tierline) | Yes | `tierline check --format ommascore`: one record per rule. In v0.6.0; a skipped rule carries `suppression` on `main`, not yet in that release. | `59f9544`, `crates/tierline/src/commands.rs:142-151`, `records.rs:53-80` |
| [dossier](https://github.com/evocaslab/dossier) | Yes | `dossier check --format check-result`: one record per check, or per finding of a failed check. A check left out with `--skip` writes no record. In v0.6.0. | `0123f69`, `src/dossier/cli.py:79-101`, `133-140` |
| [public-ready](https://github.com/evocaslab/public-ready) | Yes | `public-ready check <repo> --format ommascore`: one record per check, the `strict@1` verdict on stderr. No release yet. | `231ca9c`, `crates/public-ready/src/cli.rs:473-481`, `ommascore.rs:33-50` |
| [needs](https://github.com/evocaslab/needs) | No | Not done yet. `check`, `lint` and `ci` have `--json` in their own shape. | `321e77a`, `crates/needs/src/cli.rs:90-116` |
| [brandforge](https://github.com/evocaslab/brandforge) | No | Not done yet. `brandforge check --json` prints one report object in its own shape. | `e657fb1`, `crates/brandforge/src/check.rs:153-167` |
| [folio](https://github.com/evocaslab/folio) | No | Not done yet. `folio check --format json` prints `{code, path, message}` lines, one per finding, none for a rule that passed. | `a1c0b98`, `crates/folio/src/main.rs:375-378` |
| [atlas](https://github.com/evocaslab/atlas) | No | Not done yet. `validate`, `check-tags` and `check` with `--json` print one object with `diagnostics`. | `cfaebb2`, `crates/atlas/src/cli.rs:66-72` |
| [routes](https://github.com/evocaslab/routes) | No | Not done yet. Its checker is the URL-literal ratchet, a script a consumer copies: an exit code and lines on stderr. | `648482b`, `scripts/quality/check_url_literals.py:234-270` |
| [extension-store](https://github.com/evocaslab/extension-store) | No | Not done yet. `extension-store verify` judges one signed release, for a client about to install it. | `c734da1`, `crates/cli/src/main.rs:46-66` |
| [svgward](https://github.com/evocaslab/svgward) | No | Not done yet. `svgward check --json` prints one object in its own shape. | `6ee95df`, `crates/svgward/src/main.rs:46-48`, `345` |

The list is the public checkers of the 2026-12-24 review of the tool family, and svgward, which that review did not
cover. Its libraries `anchor`, `auth`, `keel` and `extension-kit` have no command that judges a repo or a file, so they
have no line. OmmaScore itself is left out: it defines and reads the records.

A tool that starts or stops emitting records changes its line here.
