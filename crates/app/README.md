<img alt="ommascore" src="https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/generated/banner.svg" width="96">

# ommascore

The command line of [OmmaScore](https://github.com/evocaslab/ommascore), a checking score: give it `check-result/1`
records (JSON lines) and get an accept or reject verdict with health and coverage.

```bash
cargo install --locked ommascore
echo '{"subject":"r","check":"c","outcome":"fail","weight":80,"confidence":100}' | ommascore verdict
```

It exits 0 (accept), 1 (reject) or 2 (undecidable). `verdict --json` prints the report as data; `schema` prints the
JSON Schemas; `propose-required [DIR]` proposes the `required_checkers` list from hook and CI files. Without Rust,
install with `scripts/install.sh` of the repository. Everything else is in the
[repository README](https://github.com/evocaslab/ommascore#readme).

Licence: MIT or Apache-2.0.
