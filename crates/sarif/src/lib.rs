//! `ommascore-sarif`: a SARIF 2.1.0 log as `check-result/1` records. Pure, no IO.
//!
//! The rule it follows: what a log does not say is never a pass. A log without runs is refused; a run without a
//! `results` array, a tool that says it failed and a result that cannot be read become `error` records; a run with
//! no results becomes one `unknown` record. A `pass` record comes only from a result of kind `pass`, or, when the
//! caller asks for it ([`Options::listed_rules_pass`]), from a rule the tool lists and reported nothing for.
//!
//! The field by field mapping is in `crates/sarif/README.md`.

mod convert;

pub use convert::{ConvertError, Options, convert};
