//! What the four adapters share: the error, the record builder and a few readers.

use ommascore_core::{CheckResult, Outcome, Part, PartKind, SCHEMA_ID_2};
use serde_json::Value;

/// The longest evidence line, in characters.
const EVIDENCE_CHARS: usize = 200;
/// The weight of a record about a whole run (no results, a broken tool): high, so it is not drowned by passes.
pub const RUN_WEIGHT: u8 = 80;

/// Why an input gives no records at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    /// The text cannot be parsed (XML, or a line of JSON).
    #[error("cannot parse: {0}")]
    Parse(String),
    /// It parses but is not the format asked for.
    #[error("not {format}: {why}")]
    NotFormat {
        /// The format asked for.
        format: &'static str,
        /// What is missing or different.
        why: String,
    },
    /// The subject is blank.
    #[error("the subject is empty")]
    Subject,
}

impl ImportError {
    pub(crate) fn not(format: &'static str, why: impl Into<String>) -> Self {
        Self::NotFormat {
            format,
            why: why.into(),
        }
    }
}

/// Builds the records of one run: the subject and the tool are the same for all of them.
pub struct Maker<'a> {
    pub subject: &'a str,
    pub checker: &'a str,
    /// A finished run that found nothing is a `pass` instead of an `unknown` (the caller asked for it).
    pub clean_pass: bool,
    /// Write `check-result/2`: the line goes to `location`, so the part is the file and stays when lines move.
    pub version_2: bool,
}

impl Maker<'_> {
    /// Say which file and line a record is about.
    pub fn place(&self, record: &mut CheckResult, path: &str, line: Option<u64>) {
        if self.version_2 {
            record.part = Some(file_part(path, None));
            record.location = line.map(|line| file_part(path, Some(line)).id);
        } else {
            record.part = Some(file_part(path, line));
        }
    }

    /// The text of a version 2 field: one line, none when blank or in version 1.
    pub fn detail(&self, text: Option<&str>) -> Option<String> {
        text.filter(|_| self.version_2)
            .map(one_line)
            .filter(|t| !t.is_empty())
    }

    /// The record of a finished run that found nothing: `unknown` (silence), or `pass` when `clean_pass` is set.
    /// The caller has checked that the run finished and looked at something.
    pub fn nothing_found(&self, prefix: &str, unknown_check: &str, why: &str) -> CheckResult {
        if self.clean_pass {
            self.about_run(
                &format!("{prefix}.run"),
                Outcome::Pass,
                "the run finished and reports nothing",
            )
        } else {
            self.about_run(unknown_check, Outcome::Unknown, why)
        }
    }

    /// The `<prefix>.run` pass that goes next to the findings of a finished run, when `clean_pass` is set: a later
    /// run without one of them then says it is fixed. The caller has checked that the run finished.
    pub fn run_finished(&self, prefix: &str) -> Option<CheckResult> {
        self.clean_pass
            .then(|| self.about_run(&format!("{prefix}.run"), Outcome::Pass, "the run finished"))
    }

    pub fn record(
        &self,
        check: &str,
        outcome: Outcome,
        weight: u8,
        confidence: u8,
        evidence: &str,
    ) -> CheckResult {
        CheckResult {
            schema: self.version_2.then(|| SCHEMA_ID_2.to_owned()),
            finding: None,
            location: None,
            fix: None,
            url: None,
            subject: self.subject.to_owned(),
            check: check.to_owned(),
            checker: Some(self.checker.to_owned()),
            outcome,
            weight,
            confidence,
            evidence: Some(one_line(evidence)).filter(|e| !e.is_empty()),
            part: None,
            suppression: None,
        }
    }

    /// A record about the run itself, which the tool is sure of.
    pub fn about_run(&self, check: &str, outcome: Outcome, why: &str) -> CheckResult {
        self.record(check, outcome, RUN_WEIGHT, 100, why)
    }
}

/// The first non-blank line, cut to [`EVIDENCE_CHARS`].
pub fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default()
        .chars()
        .take(EVIDENCE_CHARS)
        .collect()
}

/// A file part, `path` or `path:line`, without a leading `./`.
pub fn file_part(path: &str, line: Option<u64>) -> Part {
    let path = path.strip_prefix("./").unwrap_or(path);
    Part {
        kind: PartKind::File,
        id: line.map_or_else(|| path.to_owned(), |l| format!("{path}:{l}")),
        parent: None,
    }
}

/// The non-blank lines of a text, each parsed as JSON. A line that is not JSON refuses the whole input.
pub fn json_lines(input: &str) -> Result<Vec<Value>, ImportError> {
    input
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            serde_json::from_str(l)
                .map_err(|e| ImportError::Parse(format!("line {}: {e}", i.saturating_add(1))))
        })
        .collect()
}

/// A string field of an object; `None` when absent, blank or not a string.
pub fn str_of<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value[key].as_str().filter(|s| !s.trim().is_empty())
}
