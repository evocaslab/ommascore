//! The mapping, rule by rule, and golden records for logs of three tools (ruff, zizmor, gitleaks).
//!
//! `UPDATE_GOLDEN=1 cargo test -p ommascore-sarif` rewrites `tests/fixtures/*.jsonl`; read the diff before
//! committing it.

use std::path::PathBuf;

use ommascore_core::{CheckResult, Outcome, PartKind, Policy, verdict};
use ommascore_sarif::{ConvertError, Options, convert};
use serde_json::{Value, json};

fn options(listed_rules_pass: bool) -> Options {
    Options {
        subject: "repo".to_owned(),
        listed_rules_pass,
        version_2: false,
    }
}

fn log(run: Value) -> String {
    let mut run = run;
    if run.get("tool").is_none() {
        run["tool"] = json!({"driver": {"name": "t", "version": "1.2"}});
    }
    json!({"version": "2.1.0", "runs": [run]}).to_string()
}

/// The records of one run, each of them valid.
fn records(run: Value) -> Result<Vec<CheckResult>, String> {
    let records = convert(&log(run), &options(false)).map_err(|e| e.to_string())?;
    for r in &records {
        r.validate().map_err(|e| format!("{r:?}: {e}"))?;
    }
    Ok(records)
}

fn accepted(records: &[CheckResult]) -> Result<bool, String> {
    verdict(records, &Policy::strict(), "2026-12-06")
        .map(|v| v.accept)
        .map_err(|e| e.to_string())
}

#[test]
fn a_log_that_says_nothing_is_refused_not_passed() {
    for (text, want) in [
        ("", "not JSON"),
        ("{}", "not SARIF"),
        (r#"{"version":"2.0.0","runs":[]}"#, "not SARIF"),
        (r#"{"version":"2.1.0"}"#, "no runs"),
        (r#"{"version":"2.1.0","runs":[]}"#, "no runs"),
    ] {
        let err = convert(text, &options(true)).unwrap_err();
        assert!(err.to_string().contains(want), "{text}: {err}");
    }
    let blank = Options {
        subject: " ".to_owned(),
        listed_rules_pass: false,
        version_2: false,
    };
    assert_eq!(convert("{}", &blank), Err(ConvertError::Subject));
}

#[test]
fn a_run_without_results_or_with_a_broken_tool_is_an_error() {
    for run in [
        json!({}),
        json!({"results": null}),
        json!({"results": [], "invocations": [{"executionSuccessful": false}]}),
        json!({"results": [], "invocations": [{"executionSuccessful": true,
               "toolExecutionNotifications": [{"level": "error", "message": {"text": "boom"}}]}]}),
        json!({"results": [], "invocations": [{"executionSuccessful": true,
               "toolConfigurationNotifications": [{"level": "error", "message": {"text": "bad config"}}]}]}),
    ] {
        let got = records(run.clone()).unwrap();
        assert!(got.iter().any(|r| r.outcome == Outcome::Error), "{run}");
        assert!(got.iter().all(|r| r.outcome == Outcome::Error), "{run}");
        assert!(!accepted(&got).unwrap(), "{run}");
    }
}

#[test]
fn an_empty_tool_is_unknown() {
    for listed in [false, true] {
        let got = convert(&log(json!({"results": []})), &options(listed)).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(
            (got[0].check.as_str(), got[0].outcome),
            ("sarif.no-results", Outcome::Unknown)
        );
        assert_eq!(got[0].checker.as_deref(), Some("t 1.2"));
        assert!(!accepted(&got).unwrap());
    }
}

#[test]
fn listed_rules_pass_only_when_asked_for_and_the_tool_ran() {
    let tool = json!({"driver": {"name": "t", "rules": [
        {"id": "quiet"},
        {"id": "off", "defaultConfiguration": {"enabled": false}},
        {"id": "hit", "defaultConfiguration": {"level": "error"}}
    ]}});
    let run = json!({"tool": tool, "results": [{"ruleId": "hit", "message": {"text": "x"}}]});
    assert_eq!(records(run.clone()).unwrap().len(), 1);
    let got = convert(&log(run), &options(true)).unwrap();
    let seen: Vec<_> = got.iter().map(|r| (r.check.as_str(), r.outcome)).collect();
    assert_eq!(seen, [("hit", Outcome::Fail), ("quiet", Outcome::Pass)]);
    let failed =
        json!({"tool": tool, "results": [], "invocations": [{"executionSuccessful": false}]});
    let got = convert(&log(failed), &options(true)).unwrap();
    assert!(got.iter().all(|r| r.outcome == Outcome::Error));
}

#[test]
fn level_kind_and_severity_give_outcome_and_weight() {
    let cases = [
        (json!({}), Outcome::Fail, 55),
        (json!({"level": "error"}), Outcome::Fail, 80),
        (json!({"level": "note"}), Outcome::Warn, 25),
        (json!({"level": "none"}), Outcome::Info, 0),
        (json!({"kind": "pass"}), Outcome::Pass, 55),
        (json!({"kind": "open"}), Outcome::Unknown, 55),
        (json!({"kind": "review"}), Outcome::Unknown, 55),
        (json!({"kind": "informational"}), Outcome::Info, 0),
        (json!({"kind": "notApplicable"}), Outcome::NotApplicable, 0),
        (
            json!({"level": "note", "properties": {"security-severity": "9.8"}}),
            Outcome::Warn,
            98,
        ),
        (
            json!({"level": "none", "properties": {"security-severity": 4}}),
            Outcome::Warn,
            40,
        ),
        (
            json!({"level": "error", "properties": {"security-severity": "0.0"}}),
            Outcome::Fail,
            80,
        ),
        (
            json!({"level": "error", "properties": {"severity": 30}}),
            Outcome::Fail,
            30,
        ),
        (
            json!({"level": "warning", "properties": {"outcome": "warn"}}),
            Outcome::Warn,
            55,
        ),
        (
            json!({"kind": "pass", "properties": {"outcome": "good"}}),
            Outcome::Good,
            55,
        ),
        (
            json!({"level": "error", "properties": {"outcome": "good"}}),
            Outcome::Fail,
            80,
        ),
        (
            json!({"level": "error", "baselineState": "absent"}),
            Outcome::Info,
            80,
        ),
        (
            json!({"level": "error", "suppressions": [{"kind": "inSource"}]}),
            Outcome::Fail,
            80,
        ),
    ];
    for (mut result, outcome, weight) in cases {
        result["ruleId"] = json!("r");
        let got = records(json!({"results": [result]})).unwrap();
        assert_eq!(
            (got[0].outcome, got[0].weight),
            (outcome, weight),
            "{result}"
        );
        assert_eq!(got[0].suppression, None);
    }
}

#[test]
fn an_unreadable_result_is_an_error_never_a_guess() {
    for result in [
        json!({"message": {"text": "no rule"}}),
        json!({"ruleId": ""}),
        json!({"ruleId": "r", "kind": "fine"}),
        json!({"ruleId": "r", "level": "fatal"}),
        json!({"ruleId": "r", "level": 3}),
        json!({"ruleId": "r", "properties": {"security-severity": "high"}}),
        json!({"ruleId": "r", "properties": {"severity": 101}}),
        json!({"ruleId": "r", "properties": {"confidence": -1}}),
        json!("not an object"),
    ] {
        let got = records(json!({"results": [result]})).unwrap();
        assert_eq!(got.len(), 1, "{result}");
        assert_eq!(got[0].outcome, Outcome::Error, "{result}");
        assert!(!accepted(&got).unwrap(), "{result}");
    }
}

#[test]
fn rules_are_found_by_index_in_extensions_and_give_level_and_precision() {
    let tool = json!({
        "driver": {"name": "q"},
        "extensions": [{"name": "pack", "rules": [{
            "id": "x/y",
            "defaultConfiguration": {"level": "note"},
            "properties": {"precision": "very-high"},
            "messageStrings": {"m": {"text": "from the rule"}}
        }]}]
    });
    let run = json!({"tool": tool, "results": [{
        "rule": {"index": 0, "toolComponent": {"index": 0}},
        "message": {"id": "m"},
        "locations": [{"physicalLocation": {"artifactLocation": {"uri": "./src/a.rs"}, "region": {"startLine": 7}}}]
    }]});
    let got = records(run).unwrap();
    assert_eq!(got[0].check, "x/y");
    assert_eq!((got[0].outcome, got[0].confidence), (Outcome::Warn, 95));
    assert_eq!(got[0].evidence.as_deref(), Some("from the rule"));
    let part = got[0].part.clone().unwrap();
    assert_eq!(
        (part.kind, part.id.as_str()),
        (PartKind::File, "src/a.rs:7")
    );
}

#[test]
fn a_package_location_becomes_a_dependency_and_long_text_is_cut() {
    let run = json!({"results": [{
        "ruleId": "r",
        "message": {"text": format!("{}\nsecond line", "é".repeat(300))},
        "locations": [{"logicalLocations": [{"kind": "package", "fullyQualifiedName": "pkg:cargo/a@1.0.0"}]}]
    }]});
    let got = records(run).unwrap();
    assert_eq!(got[0].evidence.as_ref().unwrap().chars().count(), 200);
    let part = got[0].part.clone().unwrap();
    assert_eq!(
        (part.kind, part.id.as_str()),
        (PartKind::Dependency, "pkg:cargo/a@1.0.0")
    );
}

#[test]
fn logs_of_real_tools_give_the_golden_records() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for (tool, listed) in [("ruff", false), ("zizmor", false), ("gitleaks", true)] {
        let log = std::fs::read_to_string(fixtures.join(format!("{tool}.sarif"))).unwrap();
        let got = convert(&log, &options(listed)).unwrap();
        let mut lines = String::new();
        for r in &got {
            r.validate().unwrap();
            lines.push_str(&serde_json::to_string(r).unwrap());
            lines.push('\n');
        }
        let path = fixtures.join(format!("{tool}.jsonl"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&path, &lines).unwrap();
        }
        assert_eq!(lines, std::fs::read_to_string(&path).unwrap(), "{tool}");
    }
}

#[test]
fn record_2_keeps_a_finding_itself_when_lines_move() {
    let log = |line: u32| {
        format!(
            r#"{{"version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"t","rules":[
              {{"id":"r","helpUri":"https://example.com/r"}}]}}}},"results":[{{"ruleId":"r","message":{{"text":"m"}},
              "partialFingerprints":{{"primaryLocationLineHash":"abc:1"}},"locations":[{{"physicalLocation":
              {{"artifactLocation":{{"uri":"src/a.rs"}},"region":{{"startLine":{line}}}}}}}]}}]}}]}}"#
        )
    };
    let two = |line| {
        let options = Options {
            version_2: true,
            ..options(false)
        };
        convert(&log(line), &options).unwrap().remove(0)
    };
    let (old, new) = (two(3), two(40));
    assert_eq!(old.schema.as_deref(), Some("check-result/2"));
    assert_eq!(old.part, new.part);
    assert_eq!(old.finding.as_deref(), Some("abc:1"));
    assert_eq!(new.location.as_deref(), Some("src/a.rs:40"));
    assert_eq!(new.url.as_deref(), Some("https://example.com/r"));
    old.validate().unwrap();
    let one = convert(&log(3), &options(false)).unwrap().remove(0);
    assert_eq!((one.schema, one.finding, one.location), (None, None, None));
    assert_eq!(one.part.map(|p| p.id).as_deref(), Some("src/a.rs:3"));
}

#[test]
fn an_unreadable_result_gives_no_listed_rule_a_pass() {
    let tool = json!({"driver": {"name": "t", "rules": [{"id": "quiet"}]}});
    let run = json!({"tool": tool, "results": [{"message": {"text": "no rule"}}]});
    let got = convert(&log(run), &options(true)).unwrap();
    let seen: Vec<_> = got.iter().map(|r| (r.check.as_str(), r.outcome)).collect();
    assert_eq!(seen, [("sarif.unreadable-result", Outcome::Error)]);
}
