//! `semgrep --json`: an object with `results` (findings) and `errors` (what went wrong while scanning).

use ommascore_core::{CheckResult, Outcome};
use serde_json::Value;

use crate::common::{ImportError, Maker, file_part, one_line, str_of};

const FORMAT: &str = "semgrep JSON";

pub fn convert(input: &str, subject: &str) -> Result<Vec<CheckResult>, ImportError> {
    let log: Value = serde_json::from_str(input).map_err(|e| ImportError::Parse(e.to_string()))?;
    let results = log["results"]
        .as_array()
        .ok_or_else(|| ImportError::not(FORMAT, "no `results` array"))?;
    let checker = match str_of(&log, "version") {
        Some(v) => format!("semgrep {v}"),
        None => "semgrep".to_owned(),
    };
    let maker = Maker {
        subject,
        checker: &checker,
    };
    let mut out: Vec<CheckResult> = log["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let what = str_of(e, "type")
                .or_else(|| e["type"][0].as_str())
                .unwrap_or("error");
            let text = str_of(e, "long_msg")
                .or_else(|| str_of(e, "message"))
                .unwrap_or("no message");
            maker.about_run("semgrep.error", Outcome::Error, &format!("{what}: {text}"))
        })
        .collect();
    out.extend(results.iter().map(|r| finding(&maker, r)));
    if out.is_empty() {
        out.push(maker.about_run(
            "semgrep.no-results",
            Outcome::Unknown,
            "the run reports no results, which does not say which rules ran",
        ));
    }
    Ok(out)
}

fn finding(maker: &Maker<'_>, result: &Value) -> CheckResult {
    let Some(id) = str_of(result, "check_id") else {
        return maker.about_run(
            "semgrep.unreadable-result",
            Outcome::Error,
            "a result has no check_id",
        );
    };
    let extra = &result["extra"];
    let (outcome, weight) = match extra["severity"].as_str() {
        Some("ERROR") => (Outcome::Fail, 80),
        Some("WARNING") => (Outcome::Fail, 55),
        Some("INFO") => (Outcome::Warn, 25),
        other => {
            let why = format!("unreadable: unknown severity {other:?}");
            return maker.about_run(id, Outcome::Error, &why);
        }
    };
    let confidence = match extra["metadata"]["confidence"].as_str() {
        Some("HIGH") => 80,
        Some("MEDIUM") => 65,
        Some("LOW") => 35,
        _ => 70,
    };
    let mut record = maker.record(
        id,
        outcome,
        weight,
        confidence,
        &one_line(extra["message"].as_str().unwrap_or_default()),
    );
    record.part = str_of(result, "path").map(|p| file_part(p, result["start"]["line"].as_u64()));
    record
}
