//! `cargo clippy --message-format=json`: one JSON object per line. A `compiler-message` is a lint (or a compiler
//! error); `build-finished` says whether the build ran to the end. Lines that are not JSON objects are skipped (cargo
//! and the shell write other text to the same stream), so an output with no cargo message at all is refused.

use std::collections::HashSet;

use ommascore_core::{CheckResult, Outcome};
use serde_json::Value;

use crate::common::{
    ConvertError, DEFAULT_CONFIDENCE, Format, Options, Records, Severity, file_part, list,
};

/// Clippy states no confidence; a lint is a rule match, so it is as sure as the default.
const CONFIDENCE: u8 = DEFAULT_CONFIDENCE;

pub fn convert(input: &str, options: &Options) -> Result<Vec<CheckResult>, ConvertError> {
    let messages: Vec<Value> = input
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|v| v["reason"].is_string())
        .collect();
    if messages.is_empty() {
        return Err(ConvertError::unreadable(
            Format::ClippyJson,
            "no cargo JSON message (run `cargo clippy --message-format=json`)",
        ));
    }
    let records = Records::new(Format::ClippyJson, options, Some("clippy".to_owned()));
    let mut out = Vec::new();
    // The same lint is reported once per target (library and tests): count it once.
    let mut seen = HashSet::new();
    for message in messages
        .iter()
        .filter(|m| m["reason"] == "compiler-message")
    {
        if let Some(record) = lint(&records, &message["message"])
            && seen.insert((
                record.check.clone(),
                record.part.clone(),
                record.evidence.clone(),
            ))
        {
            out.push(record);
        }
    }
    match messages.iter().rfind(|m| m["reason"] == "build-finished") {
        None => out.push(records.about_run(
            "run",
            Outcome::Error,
            "no build-finished message: the run did not finish",
        )),
        Some(done) if done["success"] != Value::Bool(true) => out.push(records.about_run(
            "run",
            Outcome::Error,
            "the build did not succeed, so not everything was checked",
        )),
        Some(_) if out.is_empty() => out.push(records.nothing_found(
            "the run reports no lint, which does not say that anything was checked",
        )),
        Some(_) => {}
    }
    Ok(out)
}

/// One diagnostic as a record; the notes, the help texts and the summary lines of the compiler give none.
fn lint(records: &Records<'_>, message: &Value) -> Option<CheckResult> {
    let severity = match message["level"].as_str()? {
        "error" => Severity::Error,
        "warning" => Severity::Warning,
        _ => return None,
    };
    let text = message["message"].as_str().unwrap_or_default();
    let check = match message["code"]["code"].as_str() {
        Some(code) => code,
        // "aborting due to N previous errors" repeats the errors above it.
        None if severity == Severity::Error && !text.starts_with("aborting due to") => {
            "rustc.error"
        }
        // "N warnings emitted" and the like.
        None => return None,
    };
    let spans = list(&message["spans"]).collect::<Vec<_>>();
    let part = spans
        .iter()
        .find(|s| s["is_primary"] == Value::Bool(true))
        .or_else(|| spans.first())
        .and_then(|span| file_part(span["file_name"].as_str()?, span["line_start"].as_u64()));
    Some(records.finding(check, severity, CONFIDENCE, text, part))
}
