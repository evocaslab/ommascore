//! The mapping of the four readers, rule by rule, and golden records for output of real runs (pytest, clippy, semgrep,
//! cargo-deny).
//!
//! `UPDATE_GOLDEN=1 cargo test -p ommascore-import` rewrites `tests/fixtures/*.records.jsonl`; read the diff before
//! committing it.

use std::path::PathBuf;

use ommascore_core::{CheckResult, Outcome, PartKind, Policy, verdict};
use ommascore_import::{ConvertError, Format, Options, convert};
use serde_json::{Value, json};

fn options(clean_pass: bool) -> Options {
    Options {
        subject: "repo".to_owned(),
        clean_pass,
    }
}

/// The records of an output, each of them valid.
fn records(format: Format, input: &str) -> Result<Vec<CheckResult>, String> {
    read(format, input, false)
}

fn read(format: Format, input: &str, clean_pass: bool) -> Result<Vec<CheckResult>, String> {
    let records = convert(format, input, &options(clean_pass)).map_err(|e| e.to_string())?;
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

fn lines(values: &[Value]) -> String {
    values
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

fn outcomes(records: &[CheckResult]) -> Vec<(&str, Outcome, u8)> {
    records
        .iter()
        .map(|r| (r.check.as_str(), r.outcome, r.weight))
        .collect()
}

// ---- every format

#[test]
fn a_blank_subject_is_refused() {
    for format in Format::ALL {
        let blank = Options {
            subject: "  ".to_owned(),
            clean_pass: false,
        };
        assert_eq!(
            convert(format, "{}", &blank),
            Err(ConvertError::Subject),
            "{format:?}"
        );
    }
}

#[test]
fn format_names_round_trip() {
    for format in Format::ALL {
        assert_eq!(Format::from_name(format.name()), Some(format));
    }
    assert_eq!(Format::from_name("sarif"), None);
}

#[test]
fn text_that_is_not_the_format_is_refused() {
    let cases = [
        (Format::Junit, ""),
        (Format::Junit, "{\"results\":[]}"),
        (Format::Junit, "<html><body/></html>"),
        (Format::Junit, "<testsuites><testsuite>"),
        (Format::ClippyJson, ""),
        (Format::ClippyJson, "{\"results\":[]}"),
        (Format::ClippyJson, "warning: unused variable"),
        (Format::SemgrepJson, ""),
        (Format::SemgrepJson, "[]"),
        (Format::SemgrepJson, "{\"results\": "),
        (Format::CargoDeny, ""),
        (Format::CargoDeny, "error: banned crate"),
        (Format::CargoDeny, "{\"results\":[]}"),
    ];
    for (format, input) in cases {
        assert!(
            matches!(
                convert(format, input, &options(false)),
                Err(ConvertError::Unreadable { .. })
            ),
            "{format:?} {input:?}"
        );
    }
}

// ---- JUnit

fn suite(cases: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><testsuites><testsuite name="s">{cases}</testsuite></testsuites>"#
    )
}

#[test]
fn junit_each_result_element_has_its_outcome() -> Result<(), String> {
    let xml = suite(
        r#"<testcase classname="a.B" name="ok"/>
           <testcase classname="a.B" name="bad"><failure message="1 != 2">trace</failure></testcase>
           <testcase classname="a.B" name="crash"><error message="boom" type="E"/></testcase>
           <testcase classname="a.B" name="later"><skipped message="not yet"/></testcase>
           <testcase classname="a.B" name="shaky"><flakyFailure message="timeout"/></testcase>"#,
    );
    let got = records(Format::Junit, &xml)?;
    assert_eq!(
        outcomes(&got),
        [
            ("a.B::ok", Outcome::Pass, 50),
            ("a.B::bad", Outcome::Fail, 70),
            ("a.B::crash", Outcome::Error, 70),
            ("a.B::later", Outcome::Unknown, 40),
            ("a.B::shaky", Outcome::Warn, 25),
        ]
    );
    assert_eq!(got[1].evidence.as_deref(), Some("1 != 2"));
    assert_eq!(
        got[4].evidence.as_deref(),
        Some("passed after a retry: timeout")
    );
    Ok(())
}

#[test]
fn junit_all_passed_is_accepted_and_one_failure_is_not() -> Result<(), String> {
    let passing = r#"<testcase classname="c" name="t"/>"#.repeat(30);
    assert!(accepted(&records(Format::Junit, &suite(&passing))?)?);
    let failing = format!(r#"{passing}<testcase name="x"><failure message="m"/></testcase>"#);
    assert!(!accepted(&records(Format::Junit, &suite(&failing))?)?);
    Ok(())
}

#[test]
fn junit_a_report_with_no_test_is_unknown_never_a_pass() -> Result<(), String> {
    for xml in [
        "<testsuites/>",
        r#"<testsuite name="s"></testsuite>"#,
        "<testsuites><testsuite/></testsuites>",
    ] {
        let got = records(Format::Junit, xml)?;
        assert_eq!(
            outcomes(&got),
            [("junit.no-tests", Outcome::Unknown, 80)],
            "{xml}"
        );
        assert!(!accepted(&got)?);
    }
    Ok(())
}

#[test]
fn junit_reads_the_message_from_the_body_entities_and_cdata() -> Result<(), String> {
    let xml = suite(
        r#"<testcase name="a"><failure>
             expected &lt;1&gt; &amp; got &#x32;
           </failure></testcase>
           <testcase name="b"><failure><![CDATA[a < b]]></failure></testcase>
           <testcase name="c"><failure message="first
second"/></testcase>
           <testcase name="d"><failure/></testcase>"#,
    );
    let got = records(Format::Junit, &xml)?;
    let evidence: Vec<_> = got.iter().map(|r| r.evidence.as_deref()).collect();
    assert_eq!(
        evidence,
        [
            Some("expected <1> & got 2"),
            Some("a < b"),
            Some("first second"),
            None
        ]
    );
    Ok(())
}

#[test]
fn junit_names_the_file_when_the_report_does() -> Result<(), String> {
    let xml = suite(
        r#"<testcase name="t" file="./src/a.py" line="12"><failure message="m"/></testcase>"#,
    );
    let got = records(Format::Junit, &xml)?;
    let part = got[0].part.as_ref().ok_or("no part")?;
    assert_eq!(
        (part.kind, part.id.as_str()),
        (PartKind::File, "src/a.py:12")
    );
    Ok(())
}

#[test]
fn junit_unnamed_tests_still_give_valid_records() -> Result<(), String> {
    let got = records(
        Format::Junit,
        &suite(r#"<testcase/><testcase classname="only"/>"#),
    )?;
    assert_eq!(got[0].check, "junit.unnamed-test");
    assert_eq!(got[1].check, "only");
    Ok(())
}

#[test]
fn junit_a_single_testsuite_root_is_read() -> Result<(), String> {
    let xml = r#"<testsuite><testcase name="t"/></testsuite>"#;
    assert_eq!(records(Format::Junit, xml)?.len(), 1);
    Ok(())
}

// ---- clippy

fn message(level: &str, code: Option<&str>, text: &str, file: &str, line: u64) -> Value {
    json!({"reason": "compiler-message", "message": {
        "level": level, "message": text,
        "code": code.map(|c| json!({"code": c})),
        "spans": [{"file_name": file, "line_start": line, "is_primary": true}],
        "children": [],
    }})
}

fn finished(success: bool) -> Value {
    json!({"reason": "build-finished", "success": success})
}

#[test]
fn clippy_levels_and_codes() -> Result<(), String> {
    let out = lines(&[
        message(
            "warning",
            Some("clippy::needless_return"),
            "unneeded return",
            "src/a.rs",
            3,
        ),
        message(
            "error",
            Some("clippy::unwrap_used"),
            "used unwrap",
            "src/b.rs",
            9,
        ),
        message("error", None, "cannot find value `x`", "src/c.rs", 1),
        message(
            "error",
            None,
            "aborting due to 2 previous errors",
            "src/c.rs",
            1,
        ),
        message("warning", None, "2 warnings emitted", "src/c.rs", 1),
        message("note", Some("n"), "a note", "src/c.rs", 1),
        finished(true),
    ]);
    let got = records(Format::ClippyJson, &out)?;
    assert_eq!(
        outcomes(&got),
        [
            ("clippy::needless_return", Outcome::Fail, 55),
            ("clippy::unwrap_used", Outcome::Fail, 80),
            ("rustc.error", Outcome::Fail, 80),
        ]
    );
    assert_eq!(got[0].checker.as_deref(), Some("clippy"));
    let part = got[0].part.as_ref().ok_or("no part")?;
    assert_eq!(part.id, "src/a.rs:3");
    Ok(())
}

#[test]
fn clippy_counts_the_same_lint_of_two_targets_once() -> Result<(), String> {
    let same = message(
        "warning",
        Some("clippy::ptr_arg"),
        "use a slice",
        "src/a.rs",
        1,
    );
    let other_line = message(
        "warning",
        Some("clippy::ptr_arg"),
        "use a slice",
        "src/a.rs",
        2,
    );
    let out = lines(&[same.clone(), same, other_line, finished(true)]);
    assert_eq!(records(Format::ClippyJson, &out)?.len(), 2);
    Ok(())
}

#[test]
fn clippy_a_run_that_did_not_finish_is_an_error() -> Result<(), String> {
    let lint = message("warning", Some("clippy::x"), "m", "a.rs", 1);
    let cut = records(Format::ClippyJson, &lines(std::slice::from_ref(&lint)))?;
    assert_eq!(
        outcomes(&cut),
        [
            ("clippy::x", Outcome::Fail, 55),
            ("clippy-json.run", Outcome::Error, 80)
        ]
    );
    let failed = records(Format::ClippyJson, &lines(&[lint, finished(false)]))?;
    assert_eq!(failed.last().map(|r| r.outcome), Some(Outcome::Error));
    assert!(!accepted(&cut)? && !accepted(&failed)?);
    Ok(())
}

#[test]
fn clippy_a_clean_run_is_unknown_unless_asked() -> Result<(), String> {
    let clean = lines(&[json!({"reason": "compiler-artifact"}), finished(true)]);
    let got = records(Format::ClippyJson, &clean)?;
    assert_eq!(
        outcomes(&got),
        [("clippy-json.no-findings", Outcome::Unknown, 80)]
    );
    assert!(!accepted(&got)?);
    let passed = read(Format::ClippyJson, &clean, true)?;
    assert_eq!(outcomes(&passed), [("clippy-json.run", Outcome::Pass, 80)]);
    Ok(())
}

#[test]
fn clippy_skips_text_that_is_not_json_and_keeps_lints_without_a_span() -> Result<(), String> {
    let mut lint = message("warning", Some("clippy::x"), "m", "a.rs", 1);
    lint["message"]["spans"] = json!([]);
    let done = finished(true);
    let out = format!("   Compiling x v0.1.0\n{lint}\nwarning: x\n{done}");
    let got = records(Format::ClippyJson, &out)?;
    assert_eq!(outcomes(&got), [("clippy::x", Outcome::Fail, 55)]);
    assert!(got[0].part.is_none());
    Ok(())
}

// ---- semgrep

fn finding(id: &str, severity: &str) -> Value {
    json!({"check_id": id, "path": "src/a.py", "start": {"line": 4},
           "extra": {"message": format!("{id} matched\nsecond line"), "severity": severity, "metadata": {}}})
}

#[test]
fn semgrep_severities() -> Result<(), String> {
    let report = json!({"version": "1.2.3", "errors": [], "paths": {"scanned": ["src/a.py"]}, "results": [
        finding("r.error", "ERROR"), finding("r.high", "HIGH"), finding("r.warning", "WARNING"),
        finding("r.info", "INFO"), finding("r.low", "LOW"), finding("r.inventory", "INVENTORY"),
    ]});
    let got = records(Format::SemgrepJson, &report.to_string())?;
    assert_eq!(
        outcomes(&got),
        [
            ("r.error", Outcome::Fail, 80),
            ("r.high", Outcome::Fail, 80),
            ("r.warning", Outcome::Fail, 55),
            ("r.info", Outcome::Warn, 25),
            ("r.low", Outcome::Warn, 25),
            ("r.inventory", Outcome::Info, 0),
        ]
    );
    assert_eq!(got[0].checker.as_deref(), Some("semgrep 1.2.3"));
    assert_eq!(got[0].evidence.as_deref(), Some("r.error matched"));
    Ok(())
}

#[test]
fn semgrep_confidence_and_ignored_findings() -> Result<(), String> {
    let mut high = finding("r.a", "ERROR");
    high["extra"]["metadata"] = json!({"confidence": "HIGH"});
    let mut low = finding("r.b", "ERROR");
    low["extra"]["metadata"] = json!({"confidence": "LOW"});
    let mut ignored = finding("r.c", "ERROR");
    ignored["extra"]["is_ignored"] = json!(true);
    let report = json!({"errors": [], "results": [high, low, ignored]});
    let got = records(Format::SemgrepJson, &report.to_string())?;
    assert_eq!(
        [got[0].confidence, got[1].confidence, got[2].confidence],
        [90, 35, 70]
    );
    assert_eq!(got[2].outcome, Outcome::Fail);
    assert!(
        got[2]
            .evidence
            .as_deref()
            .is_some_and(|e| e.starts_with("ignored in the code, counted"))
    );
    Ok(())
}

#[test]
fn semgrep_a_report_that_is_not_whole_is_an_error() -> Result<(), String> {
    let got = records(Format::SemgrepJson, r#"{"version":"1","errors":[]}"#)?;
    assert_eq!(outcomes(&got), [("semgrep-json.run", Outcome::Error, 80)]);
    let report = json!({"results": [finding("r.a", "ERROR")], "errors": [
        {"level": "error", "message": "rule failed", "path": "rules.yml"},
        {"level": "warn", "message": "syntax error", "path": "src/b.py"},
    ]});
    let got = records(Format::SemgrepJson, &report.to_string())?;
    assert_eq!(
        outcomes(&got),
        [
            ("semgrep-json.error", Outcome::Error, 80),
            ("semgrep-json.skipped", Outcome::Unknown, 40),
            ("r.a", Outcome::Fail, 80),
        ]
    );
    assert!(!accepted(&got)?);
    Ok(())
}

#[test]
fn semgrep_no_result_is_never_a_pass() -> Result<(), String> {
    let scanned = r#"{"results":[],"errors":[],"paths":{"scanned":["a.py"]}}"#;
    let got = records(Format::SemgrepJson, scanned)?;
    assert_eq!(
        outcomes(&got),
        [("semgrep-json.no-findings", Outcome::Unknown, 80)]
    );
    assert!(!accepted(&got)?);
    let got = read(Format::SemgrepJson, scanned, true)?;
    assert_eq!(outcomes(&got), [("semgrep-json.run", Outcome::Pass, 80)]);
    // Nothing scanned: not a pass even when asked for.
    let none = r#"{"results":[],"errors":[],"paths":{"scanned":[]}}"#;
    let got = read(Format::SemgrepJson, none, true)?;
    assert_eq!(
        outcomes(&got),
        [("semgrep-json.no-files", Outcome::Unknown, 80)]
    );
    Ok(())
}

#[test]
fn semgrep_a_result_that_cannot_be_read_is_an_error() -> Result<(), String> {
    let mut odd = finding("r.a", "SHOUTING");
    odd["extra"]["severity"] = json!("SHOUTING");
    let nameless = json!({"path": "a.py", "extra": {"severity": "ERROR"}});
    let report = json!({"results": [odd, nameless], "errors": []});
    let got = records(Format::SemgrepJson, &report.to_string())?;
    assert_eq!(
        outcomes(&got),
        [
            ("r.a", Outcome::Error, 80),
            ("semgrep-json.unreadable-result", Outcome::Error, 80)
        ]
    );
    Ok(())
}

// ---- cargo-deny

fn diagnostic(severity: &str, code: &str, text: &str) -> Value {
    json!({"type": "diagnostic", "fields": {
        "severity": severity, "code": code, "message": text,
        "graphs": [{"Krate": {"name": "left-pad", "version": "1.0.0"}}]}})
}

fn summary() -> Value {
    json!({"type": "summary", "fields": {}})
}

#[test]
fn deny_severities_and_parts() -> Result<(), String> {
    let mut vulnerable = diagnostic("error", "vulnerability", "buffer overflow");
    vulnerable["fields"]["advisory"] = json!({"id": "RUSTSEC-2099-0001"});
    let mut old_graph = diagnostic("warning", "duplicate", "found 2 versions");
    old_graph["fields"]["graphs"] = json!([{"name": "serde", "version": "1.0.1", "parents": []}]);
    let out = lines(&[
        vulnerable,
        old_graph,
        diagnostic("note", "unmaintained", "no longer maintained"),
        diagnostic("help", "x", "try this"),
        summary(),
    ]);
    let got = records(Format::CargoDeny, &out)?;
    assert_eq!(
        outcomes(&got),
        [
            ("cargo-deny.vulnerability", Outcome::Fail, 80),
            ("cargo-deny.duplicate", Outcome::Fail, 55),
            ("cargo-deny.unmaintained", Outcome::Warn, 25),
        ]
    );
    assert_eq!(
        got[0].evidence.as_deref(),
        Some("RUSTSEC-2099-0001: buffer overflow")
    );
    let ids: Vec<_> = got
        .iter()
        .filter_map(|r| r.part.as_ref().map(|p| p.id.as_str()))
        .collect();
    assert_eq!(ids, ["left-pad@1.0.0", "serde@1.0.1", "left-pad@1.0.0"]);
    assert!(got.iter().all(|r| {
        r.part
            .as_ref()
            .is_some_and(|p| p.kind == PartKind::Dependency)
    }));
    Ok(())
}

#[test]
fn deny_a_run_without_a_summary_did_not_finish() -> Result<(), String> {
    let got = records(
        Format::CargoDeny,
        &lines(&[diagnostic("warning", "duplicate", "m")]),
    )?;
    assert_eq!(
        outcomes(&got),
        [
            ("cargo-deny.duplicate", Outcome::Fail, 55),
            ("cargo-deny.run", Outcome::Error, 80)
        ]
    );
    assert!(!accepted(&got)?);
    Ok(())
}

#[test]
fn deny_a_clean_run_is_unknown_unless_asked() -> Result<(), String> {
    let got = records(Format::CargoDeny, &lines(&[summary()]))?;
    assert_eq!(
        outcomes(&got),
        [("cargo-deny.no-findings", Outcome::Unknown, 80)]
    );
    assert!(!accepted(&got)?);
    let got = read(Format::CargoDeny, &lines(&[summary()]), true)?;
    assert_eq!(outcomes(&got), [("cargo-deny.run", Outcome::Pass, 80)]);
    Ok(())
}

// ---- real output

#[test]
fn output_of_real_tools_gives_the_golden_records() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for (file, golden, format) in [
        ("pytest.junit.xml", "pytest", Format::Junit),
        ("clippy.jsonl", "clippy", Format::ClippyJson),
        ("semgrep.json", "semgrep", Format::SemgrepJson),
        ("cargo-deny.jsonl", "cargo-deny", Format::CargoDeny),
    ] {
        let input = std::fs::read_to_string(fixtures.join(file)).unwrap();
        let mut got = String::new();
        for r in convert(format, &input, &options(false)).unwrap() {
            r.validate().unwrap();
            got.push_str(&serde_json::to_string(&r).unwrap());
            got.push('\n');
        }
        let path = fixtures.join(format!("{golden}.records.jsonl"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&path, &got).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            got, want,
            "{file}: UPDATE_GOLDEN=1 rewrites {golden}.records.jsonl"
        );
    }
}
