//! `cargo deny --format json check`: one JSON object per line, written to standard error. A `diagnostic` is a
//! finding; the closing `summary` says the run reached its end, so an output without one did not finish.

use ommascore_core::{CheckResult, Outcome, Part, PartKind};
use serde_json::Value;

use crate::common::{ConvertError, Format, Options, Records, Severity, list};

/// cargo-deny reports what its configuration says is wrong: a firm rule match.
const CONFIDENCE: u8 = 90;

pub fn convert(input: &str, options: &Options) -> Result<Vec<CheckResult>, ConvertError> {
    let lines: Vec<Value> = input
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|v| v["type"].is_string())
        .collect();
    if lines.is_empty() {
        return Err(ConvertError::unreadable(
            Format::CargoDeny,
            "no cargo-deny JSON line (run `cargo deny --format json check`; it writes to standard error)",
        ));
    }
    let records = Records::new(Format::CargoDeny, options, Some("cargo-deny".to_owned()));
    let mut out: Vec<CheckResult> = lines
        .iter()
        .filter(|l| l["type"] == "diagnostic")
        .filter_map(|l| diagnostic(&records, &l["fields"]))
        .collect();
    if !lines.iter().any(|l| l["type"] == "summary") {
        out.push(records.about_run(
            "run",
            Outcome::Error,
            "no summary line: the run did not finish",
        ));
    } else if out.is_empty() {
        out.push(records.nothing_found(
            "the run reports no diagnostic, which does not say that anything was checked",
        ));
    }
    Ok(out)
}

/// One diagnostic as a record; a `help` only adds to the one before it.
fn diagnostic(records: &Records<'_>, fields: &Value) -> Option<CheckResult> {
    let severity = match fields["severity"].as_str()? {
        "error" => Severity::Error,
        "warning" => Severity::Warning,
        "note" => Severity::Note,
        _ => return None,
    };
    let code = fields["code"].as_str().unwrap_or("diagnostic");
    let message = fields["message"].as_str().unwrap_or_default();
    let why = match fields["advisory"]["id"].as_str() {
        Some(id) => format!("{id}: {message}"),
        None => message.to_owned(),
    };
    Some(records.finding(
        &format!("cargo-deny.{code}"),
        severity,
        CONFIDENCE,
        &why,
        dependency(fields),
    ))
}

/// The first crate of the first graph, as `name@version`.
fn dependency(fields: &Value) -> Option<Part> {
    let graph = list(&fields["graphs"]).next()?;
    // The crate sits under `Krate` in the current output and is the graph itself in older ones.
    let krate = if graph["Krate"].is_object() {
        &graph["Krate"]
    } else {
        graph
    };
    let name = krate["name"].as_str()?;
    let id = krate["version"]
        .as_str()
        .map_or_else(|| name.to_owned(), |v| format!("{name}@{v}"));
    Some(Part {
        kind: PartKind::Dependency,
        id,
        parent: None,
    })
}
