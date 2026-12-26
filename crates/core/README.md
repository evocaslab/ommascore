<img alt="ommascore" src="https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/generated/banner.svg" width="96">

# ommascore-core

[OmmaScore](https://github.com/evocaslab/ommascore) is a checking score: an open standard for quality assurance. This
crate is the standard as a pure Rust library (no IO, no clock): the `check-result/1` record and its JSON Schema, health
0-100 with coverage and the critical-cap rule, and accept or reject verdicts from named, versioned policies
(`strict@2`, `strict@1`, `standard@1`).

The command line is [`ommascore`](https://crates.io/crates/ommascore); SARIF logs are converted by
[`ommascore-sarif`](https://crates.io/crates/ommascore-sarif).

Licence: MIT or Apache-2.0.
