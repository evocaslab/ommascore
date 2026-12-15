//! `semgrep --json`: one object with `results` (findings) and `errors` (files or rules that could not be handled).
//! A report without a `results` array is a run that did not finish.

use ommascore_core::{CheckResult, Outcome};
use serde_json::Value;

use crate::common::{
    ConvertError, DEFAULT_CONFIDENCE, Format, Options, Records, Severity, file_part, list,
};

/// The weight of a file or rule semgrep could not handle: it is a hole in the coverage, not a finding.
const SKIPPED_WEIGHT: u8 = 40;

pub fn convert(input: &str, options: &Options) -> Result<Vec<CheckResult>, ConvertError> {
    let report: Value = serde_json::from_str(input)
        .map_err(|e| ConvertError::unreadable(Format::SemgrepJson, format!("not JSON: {e}")))?;
    if !report.is_object() {
        return Err(ConvertError::unreadable(
            Format::SemgrepJson,
            "the JSON is not an object",
        ));
    }
    let checker = report["version"]
        .as_str()
        .map_or_else(|| "semgrep".to_owned(), |v| format!("semgrep {v}"));
    let records = Records::new(Format::SemgrepJson, options, Some(checker));
    let Some(results) = report["results"].as_array() else {
        return Ok(vec![records.about_run(
            "run",
            Outcome::Error,
            "the report has no results array: the tool did not finish",
        )]);
    };
    let mut out: Vec<CheckResult> = list(&report["errors"])
        .map(|error| tool_error(&records, error))
        .collect();
    let tool_ok = out.is_empty();
    out.extend(results.iter().map(|result| finding(&records, result)));
    if results.is_empty() && tool_ok {
        out.push(if list(&report["paths"]["scanned"]).next().is_some() {
            records.nothing_found(
                "the run reports no result, which does not say that the rules fit the code",
            )
        } else {
            records.about_run(
                "no-files",
                Outcome::Unknown,
                "the run scanned no file, so nothing was checked",
            )
        });
    }
    Ok(out)
}

/// An entry of `errors`: a level `error` is a broken run, anything else a file or rule left out.
fn tool_error(records: &Records<'_>, error: &Value) -> CheckResult {
    let text = error["message"]
        .as_str()
        .or_else(|| error["long_msg"].as_str())
        .or_else(|| error["type"].as_str())
        .unwrap_or("no message");
    let mut record = if error["level"].as_str() == Some("error") {
        records.about_run("error", Outcome::Error, text)
    } else {
        let mut r = records.about_run("skipped", Outcome::Unknown, text);
        r.weight = SKIPPED_WEIGHT;
        r
    };
    record.part = error["path"].as_str().and_then(|p| file_part(p, None));
    record
}

/// One result. A severity or a confidence that cannot be read gives an `error` record, never a guess.
fn finding(records: &Records<'_>, result: &Value) -> CheckResult {
    let part = result["path"]
        .as_str()
        .and_then(|p| file_part(p, result["start"]["line"].as_u64()));
    let Some(id) = result["check_id"]
        .as_str()
        .filter(|id| !id.trim().is_empty())
    else {
        return records.about_run(
            "unreadable-result",
            Outcome::Error,
            "a result names no rule",
        );
    };
    let extra = &result["extra"];
    let (outcome, weight) = match extra["severity"].as_str() {
        Some("ERROR" | "HIGH" | "CRITICAL") => (Outcome::Fail, Severity::Error.weight()),
        Some("WARNING" | "MEDIUM") => (Outcome::Fail, Severity::Warning.weight()),
        Some("INFO" | "LOW") => (Outcome::Warn, Severity::Note.weight()),
        Some("INVENTORY" | "EXPERIMENT") => (Outcome::Info, 0),
        other => {
            let mut r = records.record(id, Outcome::Error, crate::common::RUN_WEIGHT, 100);
            r.evidence = Some(format!("unreadable: severity {other:?}"));
            r.part = part;
            return r;
        }
    };
    let confidence = match extra["metadata"]["confidence"].as_str() {
        Some("HIGH") => 90,
        Some("MEDIUM") => 65,
        Some("LOW") => 35,
        _ => DEFAULT_CONFIDENCE,
    };
    let mut why = extra["message"].as_str().unwrap_or_default().to_owned();
    if extra["is_ignored"] == Value::Bool(true) {
        // A `nosemgrep` comment has no start date, so it cannot hold here; the record counts as its outcome.
        why = format!("ignored in the code, counted: {why}");
    }
    let mut record = records.record(id, outcome, weight, confidence);
    record.evidence = Some(crate::common::one_line(&why)).filter(|e| !e.is_empty());
    record.part = part;
    record
}
