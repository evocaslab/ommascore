//! `cargo deny --format json check`: one JSON object per line, `diagnostic` lines and a closing `summary`.
//! A run without its `summary` did not finish.

use ommascore_core::{CheckResult, Outcome, Part, PartKind};
use serde_json::Value;

use crate::common::{ImportError, Maker, json_lines, str_of};

const FORMAT: &str = "cargo-deny JSON";

pub fn convert(
    input: &str,
    subject: &str,
    clean_pass: bool,
    version_2: bool,
) -> Result<Vec<CheckResult>, ImportError> {
    let lines = json_lines(input)?;
    if !lines.iter().any(|l| l["type"].is_string()) {
        return Err(ImportError::not(
            FORMAT,
            "no line has a `type`; was it run with --format json?",
        ));
    }
    let maker = Maker {
        subject,
        checker: "cargo-deny",
        clean_pass,
        version_2,
    };
    let mut out: Vec<CheckResult> = lines
        .iter()
        .filter(|l| l["type"].as_str() == Some("diagnostic"))
        .filter_map(|l| diagnostic(&maker, &l["fields"]))
        .collect();
    if lines.iter().any(|l| l["type"].as_str() == Some("summary")) {
        // A diagnostic that could not be read is an error: no pass next to it, as its check may not have been seen.
        if !out.is_empty() && out.iter().all(|r| r.outcome != Outcome::Error) {
            out.extend(maker.run_finished("deny"));
        }
    } else {
        out.push(maker.about_run(
            "deny.run",
            Outcome::Error,
            "no summary line: cargo-deny did not finish",
        ));
    }
    if out.is_empty() {
        out.push(maker.nothing_found(
            "deny",
            "deny.no-findings",
            "the run reports no diagnostics, which does not say which checks ran",
        ));
    }
    Ok(out)
}

/// One diagnostic; `None` for `help`, which only adds to the one before it.
fn diagnostic(maker: &Maker<'_>, fields: &Value) -> Option<CheckResult> {
    let check = str_of(fields, "code").unwrap_or("deny.diagnostic");
    let text = fields["message"].as_str().unwrap_or_default();
    let (outcome, weight) = match fields["severity"].as_str() {
        Some("error") => (Outcome::Fail, 80),
        Some("warning") => (Outcome::Warn, 40),
        Some("note") => (Outcome::Info, 0),
        Some("help") => return None,
        other => {
            let why = format!("unreadable: unknown severity {other:?}: {text}");
            return Some(maker.about_run(check, Outcome::Error, &why));
        }
    };
    let mut record = maker.record(check, outcome, weight, 90, text);
    record.part = fields["graphs"][0]["Krate"]["name"].as_str().map(|name| {
        let id = str_of(&fields["graphs"][0]["Krate"], "version")
            .map_or_else(|| name.to_owned(), |v| format!("{name} {v}"));
        Part {
            kind: PartKind::Dependency,
            id,
            parent: None,
        }
    });
    // Two advisories of one crate are two findings of one check.
    record.finding = maker.detail(str_of(&fields["advisory"], "id"));
    record.url = maker.detail(str_of(&fields["advisory"], "url"));
    Some(record)
}
