//! `ommascore-import`: the output of four tools as `check-result/1` records. Pure, no IO.
//!
//! Formats: `JUnit` XML, `cargo clippy --message-format=json`, `semgrep --json` and `cargo deny --format json check`.
//! The rule is the one of `ommascore-sarif`: what the output does not say is never a pass. Input that is not the
//! format is refused (no records); a run that did not finish, or a tool error, becomes an `error` record; a run that
//! found nothing becomes one `unknown` record. A `pass` comes only from a `JUnit` test case that ran and passed.
//!
//! The field by field mapping is in `crates/import/README.md`.

mod clippy;
mod common;
mod deny;
mod junit;
mod semgrep;

pub use common::ImportError;

use ommascore_core::CheckResult;

/// A format that can be imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `JUnit` XML (`testsuites` or `testsuite` root).
    Junit,
    /// `cargo clippy --message-format=json`, one JSON object per line.
    ClippyJson,
    /// `semgrep --json`.
    SemgrepJson,
    /// `cargo deny --format json check`, one JSON object per line.
    CargoDeny,
}

impl Format {
    /// The names `--format` takes.
    pub const NAMES: &'static str = "junit, clippy-json, semgrep-json, cargo-deny";

    /// A format by its name, `None` when there is no such format.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "junit" => Some(Self::Junit),
            "clippy-json" => Some(Self::ClippyJson),
            "semgrep-json" => Some(Self::SemgrepJson),
            "cargo-deny" => Some(Self::CargoDeny),
            _ => None,
        }
    }
}

/// Turn the output of one tool run into records, in the order of the output.
///
/// # Errors
/// [`ImportError`] when the input as a whole cannot be read; there are no records then.
pub fn convert(
    format: Format,
    input: &str,
    subject: &str,
) -> Result<Vec<CheckResult>, ImportError> {
    if subject.trim().is_empty() {
        return Err(ImportError::Subject);
    }
    match format {
        Format::Junit => junit::convert(input, subject),
        Format::ClippyJson => clippy::convert(input, subject),
        Format::SemgrepJson => semgrep::convert(input, subject),
        Format::CargoDeny => deny::convert(input, subject),
    }
}
