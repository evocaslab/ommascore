//! `cargo clippy --message-format=json`: one JSON object per line. Each `compiler-message` with a level of `error`
//! or `warning` is a finding; `build-finished` says whether the run got to its end.

use ommascore_core::{CheckResult, Outcome};
use serde_json::Value;

use crate::common::{ImportError, Maker, file_part, json_lines, str_of};

const FORMAT: &str = "cargo --message-format=json output";

pub fn convert(
    input: &str,
    subject: &str,
    clean_pass: bool,
) -> Result<Vec<CheckResult>, ImportError> {
    let lines = json_lines(input)?;
    if !lines.iter().any(|l| l["reason"].is_string()) {
        return Err(ImportError::not(
            FORMAT,
            "no line has a `reason`; was it run with --message-format=json?",
        ));
    }
    let maker = Maker {
        subject,
        checker: "clippy",
        clean_pass,
    };
    let mut out: Vec<CheckResult> = lines
        .iter()
        .filter(|l| l["reason"].as_str() == Some("compiler-message"))
        .filter_map(|l| finding(&maker, &l["message"]))
        .collect();
    let finished = lines
        .iter()
        .rev()
        .find(|l| l["reason"].as_str() == Some("build-finished"));
    match finished.map(|l| &l["success"]) {
        None => out.push(maker.about_run(
            "clippy.run",
            Outcome::Error,
            "no build-finished line: the run did not finish",
        )),
        Some(Value::Bool(true)) if out.is_empty() => {}
        Some(Value::Bool(true)) => out.extend(maker.run_finished("clippy")),
        Some(_) => out.push(maker.about_run(
            "clippy.run",
            Outcome::Error,
            "the build did not succeed, so clippy may not have checked everything",
        )),
    }
    if out.is_empty() {
        out.push(maker.nothing_found(
            "clippy",
            "clippy.no-findings",
            "the run reports no findings, which does not say which lints ran",
        ));
    }
    Ok(out)
}

/// One diagnostic; `None` for notes, help and the summary lines of rustc.
fn finding(maker: &Maker<'_>, message: &Value) -> Option<CheckResult> {
    let level = message["level"].as_str()?;
    let text = message["message"].as_str().unwrap_or_default();
    if text.starts_with("aborting due to") || text.ends_with(" emitted") {
        return None;
    }
    let code = message["code"]["code"].as_str().filter(|c| !c.is_empty());
    let (check, outcome, weight) = match (level, code) {
        ("error", Some(c)) => (c, Outcome::Fail, 80),
        ("warning", Some(c)) => (c, Outcome::Fail, 55),
        // A message without a code is rustc itself failing (a syntax error), or a level we do not know.
        ("error" | "error: internal compiler error" | "failure-note", None) => {
            ("clippy.compile", Outcome::Error, 80)
        }
        ("warning", None) => ("clippy.warning", Outcome::Fail, 55),
        _ => return None,
    };
    let mut record = maker.record(check, outcome, weight, 90, text);
    record.part = message["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| s["is_primary"] == Value::Bool(true))
        .and_then(|s| Some(file_part(str_of(s, "file_name")?, s["line_start"].as_u64())));
    Some(record)
}
