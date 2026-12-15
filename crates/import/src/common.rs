//! What the four readers share: the options, the errors, the record builder and the severity scale.

use ommascore_core::{CheckResult, Outcome, Part, PartKind};
use serde_json::Value;

/// The weight of a record about a whole run (it did not finish, no files were scanned): high, so it is not drowned
/// by passes.
pub const RUN_WEIGHT: u8 = 80;
/// Confidence when the tool states none.
pub const DEFAULT_CONFIDENCE: u8 = 70;
/// The longest evidence line, in characters.
const EVIDENCE_CHARS: usize = 200;

/// The formats that can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `JUnit` XML (`<testsuites>` or `<testsuite>`), as written by pytest, nextest, Maven, Gradle and many more.
    Junit,
    /// `cargo clippy --message-format=json`: one JSON object per line.
    ClippyJson,
    /// `semgrep --json`: one JSON object.
    SemgrepJson,
    /// `cargo deny --format json check`: one JSON object per line, on standard error.
    CargoDeny,
}

impl Format {
    /// Every format, in the order the help lists them.
    pub const ALL: [Self; 4] = [
        Self::Junit,
        Self::ClippyJson,
        Self::SemgrepJson,
        Self::CargoDeny,
    ];

    /// The name used on the command line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Junit => "junit",
            Self::ClippyJson => "clippy-json",
            Self::SemgrepJson => "semgrep-json",
            Self::CargoDeny => "cargo-deny",
        }
    }

    /// The format a command-line name stands for.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// How to convert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The `subject` of every record.
    pub subject: String,
    /// Count a run that finished and found nothing as one `pass`, not one `unknown`. Off unless the caller knows
    /// the tool was pointed at the code it should have checked: an empty report does not say so.
    pub clean_pass: bool,
}

/// Why an output gives no records at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    /// The subject is blank.
    #[error("the subject is empty")]
    Subject,
    /// The text is not the format; the reason names what was missing or broken.
    #[error("not {format} output: {reason}")]
    Unreadable {
        /// The format asked for.
        format: &'static str,
        /// What is wrong with the text.
        reason: String,
    },
}

impl ConvertError {
    /// The text is not `format`.
    pub fn unreadable(format: Format, reason: impl Into<String>) -> Self {
        Self::Unreadable {
            format: format.name(),
            reason: reason.into(),
        }
    }
}

/// How bad a finding is, on the scale shared by the readers (the one `ommascore-sarif` uses for `level`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Blocks: a `fail` of weight 80.
    Error,
    /// A `fail` of weight 55.
    Warning,
    /// Advisory: a `warn` of weight 25.
    Note,
}

impl Severity {
    /// The weight of a record of this severity.
    pub const fn weight(self) -> u8 {
        match self {
            Self::Error => 80,
            Self::Warning => 55,
            Self::Note => 25,
        }
    }

    /// The outcome of a record of this severity.
    pub const fn outcome(self) -> Outcome {
        match self {
            Self::Error | Self::Warning => Outcome::Fail,
            Self::Note => Outcome::Warn,
        }
    }
}

/// Makes the records of one run: the subject and the checker are the same for all of them.
#[derive(Debug)]
pub struct Records<'a> {
    format: Format,
    subject: &'a str,
    checker: Option<String>,
    clean_pass: bool,
}

impl<'a> Records<'a> {
    /// The maker for one run of `checker` (`None` when the output does not name the tool).
    pub fn new(format: Format, options: &'a Options, checker: Option<String>) -> Self {
        Self {
            format,
            subject: &options.subject,
            checker,
            clean_pass: options.clean_pass,
        }
    }

    /// A record, with the evidence and part left out.
    pub fn record(&self, check: &str, outcome: Outcome, weight: u8, confidence: u8) -> CheckResult {
        CheckResult {
            subject: self.subject.to_owned(),
            check: check.to_owned(),
            checker: self.checker.clone(),
            outcome,
            weight,
            confidence,
            evidence: None,
            part: None,
            suppression: None,
        }
    }

    /// A finding of `severity`: `check` names the rule, `why` is the first line of the tool's message.
    pub fn finding(
        &self,
        check: &str,
        severity: Severity,
        confidence: u8,
        why: &str,
        part: Option<Part>,
    ) -> CheckResult {
        let mut r = self.record(check, severity.outcome(), severity.weight(), confidence);
        r.evidence = Some(one_line(why)).filter(|e| !e.is_empty());
        r.part = part;
        r
    }

    /// A record about the run itself: `<format>.<what>`, never a pass.
    pub fn about_run(&self, what: &str, outcome: Outcome, why: &str) -> CheckResult {
        let mut r = self.record(
            &format!("{}.{what}", self.format.name()),
            outcome,
            RUN_WEIGHT,
            100,
        );
        r.evidence = Some(one_line(why));
        r
    }

    /// The record of a run that finished and reported nothing: `unknown`, or a `pass` when asked for.
    pub fn nothing_found(&self, why: &str) -> CheckResult {
        if self.clean_pass {
            let mut r = self.record(
                &format!("{}.run", self.format.name()),
                Outcome::Pass,
                RUN_WEIGHT,
                DEFAULT_CONFIDENCE,
            );
            r.evidence = Some("the run finished and found nothing".to_owned());
            r
        } else {
            self.about_run("no-findings", Outcome::Unknown, why)
        }
    }
}

/// The first line, cut to [`EVIDENCE_CHARS`].
pub fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .chars()
        .take(EVIDENCE_CHARS)
        .collect()
}

/// A file part, with the line when there is one.
pub fn file_part(path: &str, line: Option<u64>) -> Option<Part> {
    let path = path.strip_prefix("./").unwrap_or(path);
    if path.trim().is_empty() {
        return None;
    }
    Some(Part {
        kind: PartKind::File,
        id: line.map_or_else(|| path.to_owned(), |l| format!("{path}:{l}")),
        parent: None,
    })
}

/// The items of an array; anything else is empty.
pub fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}
