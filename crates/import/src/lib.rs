//! `ommascore-import`: the output of `JUnit`, clippy, semgrep and cargo-deny as `check-result/1` records. Pure, no IO.
//!
//! The rule it follows is the one of `ommascore-sarif`: what the output does not say is never a pass. Input that
//! is not the format is refused; a run that did not finish, a tool that reports an error and a result that cannot be
//! read become `error` records; a run that found nothing becomes one `unknown` record, or one `pass` when the caller
//! asks for it ([`Options::clean_pass`]). A `pass` record otherwise comes only from a `JUnit` test that passed.
//!
//! The field by field mapping is in `crates/import/README.md`.

mod clippy;
mod common;
mod deny;
mod junit;
mod semgrep;

use ommascore_core::CheckResult;

pub use common::{ConvertError, Format, Options};

/// Turn the output of one tool run into records, in the order of the output.
///
/// # Errors
/// [`ConvertError`] when the output as a whole cannot be read; there are no records then.
pub fn convert(
    format: Format,
    input: &str,
    options: &Options,
) -> Result<Vec<CheckResult>, ConvertError> {
    if options.subject.trim().is_empty() {
        return Err(ConvertError::Subject);
    }
    match format {
        Format::Junit => junit::convert(input, options),
        Format::ClippyJson => clippy::convert(input, options),
        Format::SemgrepJson => semgrep::convert(input, options),
        Format::CargoDeny => deny::convert(input, options),
    }
}
