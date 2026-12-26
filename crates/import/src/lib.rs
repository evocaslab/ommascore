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
    convert_with(format, input, subject, false)
}

/// [`convert`], with `clean_pass`: a run that finished and looked at something adds a `<tool>.run` `pass`, alone when
/// it found nothing, else next to its findings. Without it such a run that found nothing is one `unknown`, not a `pass`
/// (check `clippy.run`, `semgrep.run` or `deny.run`) instead of one `unknown`. Never for a run that did not finish,
/// a tool that reported an error, a semgrep run that scanned no file, or a `JUnit` report with no test.
///
/// # Errors
/// [`ImportError`] when the input as a whole cannot be read; there are no records then.
pub fn convert_with(
    format: Format,
    input: &str,
    subject: &str,
    clean_pass: bool,
) -> Result<Vec<CheckResult>, ImportError> {
    convert_version(format, input, subject, clean_pass, false)
}

/// [`convert_with`], writing `check-result/2` records: the line is `location` and the part the file, so a finding stays
/// itself when lines move, and `finding`, `fix` and `url` are filled where the tool states them. Only for a consumer
/// that reads version 2: an older reader refuses the whole input. A baseline written by [`convert`] has the line in the
/// part, so write it again when you switch.
///
/// # Errors
/// [`ImportError`] when the input as a whole cannot be read; there are no records then.
pub fn convert_2(
    format: Format,
    input: &str,
    subject: &str,
    clean_pass: bool,
) -> Result<Vec<CheckResult>, ImportError> {
    convert_version(format, input, subject, clean_pass, true)
}

fn convert_version(
    format: Format,
    input: &str,
    subject: &str,
    clean_pass: bool,
    version_2: bool,
) -> Result<Vec<CheckResult>, ImportError> {
    if subject.trim().is_empty() {
        return Err(ImportError::Subject);
    }
    match format {
        Format::Junit => junit::convert(input, subject, version_2),
        Format::ClippyJson => clippy::convert(input, subject, clean_pass, version_2),
        Format::SemgrepJson => semgrep::convert(input, subject, clean_pass, version_2),
        Format::CargoDeny => deny::convert(input, subject, clean_pass, version_2),
    }
}
