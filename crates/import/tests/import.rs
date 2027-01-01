//! One fixture and the empty and broken cases for each adapter. Every record must be valid, and an input that says
//! nothing must never be accepted by the strict policy.

use std::path::PathBuf;

use ommascore_core::{CheckResult, Outcome, PartKind, Policy, verdict};
use ommascore_import::{Format, ImportError, convert, convert_with};

#[expect(
    clippy::panic,
    reason = "a test helper: a missing fixture fails the test"
)]
fn fixture(name: &str) -> String {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "tests", "fixtures", name]
        .iter()
        .collect();
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test helper: a refused input or an invalid record fails the test"
)]
fn run(format: Format, input: &str) -> Vec<CheckResult> {
    let records = convert(format, input, "repo").unwrap();
    for r in &records {
        r.validate().unwrap_or_else(|e| panic!("{r:?}: {e}"));
    }
    records
}

fn outcomes(records: &[CheckResult]) -> Vec<(&str, Outcome)> {
    records
        .iter()
        .map(|r| (r.check.as_str(), r.outcome))
        .collect()
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: an undecidable verdict fails the test"
)]
fn accepted(records: &[CheckResult]) -> bool {
    verdict(records, &Policy::strict(), "2026-12-15")
        .unwrap()
        .accept
}

#[test]
fn junit_fixture() {
    let records = run(Format::Junit, &fixture("junit.xml"));
    assert_eq!(
        outcomes(&records),
        [
            ("ommascore_core::record.parses_a_record", Outcome::Pass),
            (
                "ommascore_core::record.rejects_blank_subject",
                Outcome::Fail
            ),
            ("ommascore_core::verdict.crashes", Outcome::Error),
            ("ommascore_core::verdict.needs_network", Outcome::Unknown),
            ("no_class", Outcome::Pass),
        ]
    );
    assert_eq!(
        records[1].evidence.as_deref(),
        Some("assertion failed: left == right")
    );
    let part = records[0].part.as_ref().unwrap();
    assert_eq!(part.kind, PartKind::File);
    assert_eq!(part.id, "crates/core/src/record.rs");
    assert!(!accepted(&records));
}

#[test]
fn junit_all_passed_is_accepted_and_empty_is_not() {
    let ok = r#"<testsuite name="s"><testcase classname="a" name="b"/></testsuite>"#;
    assert!(accepted(&run(Format::Junit, ok)));
    for empty in [
        "<testsuite name=\"s\"/>",
        "<testsuites/>",
        "<testsuites><testsuite><properties/></testsuite></testsuites>",
    ] {
        let records = run(Format::Junit, empty);
        assert_eq!(outcomes(&records), [("junit.no-tests", Outcome::Unknown)]);
        assert!(!accepted(&records));
    }
    let nameless = run(Format::Junit, "<testsuite><testcase/></testsuite>");
    assert_eq!(nameless[0].outcome, Outcome::Error);
}

#[test]
fn clippy_fixture() {
    let records = run(Format::ClippyJson, &fixture("clippy.jsonl"));
    assert_eq!(
        outcomes(&records),
        [
            ("clippy::needless_return", Outcome::Fail),
            ("clippy::if_same_then_else", Outcome::Fail),
            ("clippy.compile", Outcome::Error),
            ("clippy.run", Outcome::Error),
        ]
    );
    assert_eq!(
        records[0].part.as_ref().unwrap().id,
        "crates/core/src/lib.rs:42"
    );
    assert!(records[1].weight > records[0].weight);
}

#[test]
fn clippy_warning_without_a_code_is_a_finding() {
    let input = r#"{"reason":"compiler-message","message":{"level":"warning","code":null,"message":"unused flag"}}
{"reason":"build-finished","success":true}
"#;
    let records = run(Format::ClippyJson, input);
    assert_eq!(outcomes(&records), [("clippy.warning", Outcome::Fail)]);
    assert_eq!(records[0].weight, 55);
}

#[test]
fn clippy_clean_run_is_unknown_and_unfinished_is_error() {
    let clean =
        "{\"reason\":\"compiler-artifact\"}\n{\"reason\":\"build-finished\",\"success\":true}\n";
    let records = run(Format::ClippyJson, clean);
    assert_eq!(
        outcomes(&records),
        [("clippy.no-findings", Outcome::Unknown)]
    );
    assert!(!accepted(&records));
    let cut = run(Format::ClippyJson, "{\"reason\":\"compiler-artifact\"}\n");
    assert_eq!(outcomes(&cut), [("clippy.run", Outcome::Error)]);
}

#[test]
fn semgrep_fixture() {
    let records = run(Format::SemgrepJson, &fixture("semgrep.json"));
    assert_eq!(
        outcomes(&records),
        [
            ("semgrep.error", Outcome::Error),
            ("python.lang.security.audit.eval-detected", Outcome::Fail),
            ("python.lang.best-practice.open-never-closed", Outcome::Fail),
            ("generic.todo", Outcome::Warn),
        ]
    );
    assert_eq!(records[1].part.as_ref().unwrap().id, "app/run.py:12");
    assert_eq!(records[1].confidence, 80);
    assert_eq!(records[2].confidence, 35);
    assert_eq!(records[1].checker.as_deref(), Some("semgrep 1.100.0"));
    assert_eq!(
        records[1].evidence.as_deref(),
        Some("Detected eval(). This is dangerous.")
    );
}

#[test]
fn semgrep_empty_is_unknown_and_unknown_severity_is_error() {
    let empty = run(Format::SemgrepJson, r#"{"results":[],"errors":[]}"#);
    assert_eq!(outcomes(&empty), [("semgrep.no-results", Outcome::Unknown)]);
    assert!(!accepted(&empty));
    let odd = run(
        Format::SemgrepJson,
        r#"{"results":[{"check_id":"x","extra":{"severity":"LOUD"}},{"extra":{}}],"errors":[]}"#,
    );
    assert_eq!(
        outcomes(&odd),
        [
            ("x", Outcome::Error),
            ("semgrep.unreadable-result", Outcome::Error)
        ]
    );
}

#[test]
fn deny_fixture() {
    let records = run(Format::CargoDeny, &fixture("deny.jsonl"));
    assert_eq!(
        outcomes(&records),
        [
            ("vulnerability", Outcome::Fail),
            ("unmaintained", Outcome::Warn),
            ("license-not-encountered", Outcome::Info),
        ]
    );
    let part = records[0].part.as_ref().unwrap();
    assert_eq!(
        (part.kind, part.id.as_str()),
        (PartKind::Dependency, "foo 1.2.3")
    );
    assert!(records[2].part.is_none());
}

#[test]
fn deny_without_summary_did_not_finish_and_no_diagnostics_is_unknown() {
    let diag =
        r#"{"type":"diagnostic","fields":{"code":"banned","message":"m","severity":"error"}}"#;
    let cut = run(Format::CargoDeny, diag);
    assert_eq!(
        outcomes(&cut),
        [("banned", Outcome::Fail), ("deny.run", Outcome::Error)]
    );
    let clean = run(Format::CargoDeny, r#"{"type":"summary","fields":{}}"#);
    assert_eq!(outcomes(&clean), [("deny.no-findings", Outcome::Unknown)]);
    assert!(!accepted(&clean));
}

#[test]
fn input_that_is_not_the_format_is_refused_not_passed() {
    for (format, text, want) in [
        (Format::Junit, "", "cannot parse"),
        (Format::Junit, "<html/>", "not JUnit"),
        (Format::ClippyJson, "", "not cargo"),
        (Format::ClippyJson, "{\"a\":1}", "not cargo"),
        (Format::ClippyJson, "not json", "cannot parse"),
        (Format::SemgrepJson, "{}", "not semgrep"),
        (Format::SemgrepJson, "[]", "not semgrep"),
        (Format::CargoDeny, "", "not cargo-deny"),
        (Format::CargoDeny, "{\"a\":1}", "not cargo-deny"),
    ] {
        let err = convert(format, text, "repo").unwrap_err();
        assert!(err.to_string().contains(want), "{format:?} {text}: {err}");
    }
    assert_eq!(
        convert(Format::Junit, "<testsuite/>", "  "),
        Err(ImportError::Subject)
    );
}

#[test]
fn format_names() {
    for name in ["junit", "clippy-json", "semgrep-json", "cargo-deny"] {
        assert!(Format::from_name(name).is_some(), "{name}");
        assert!(Format::NAMES.contains(name), "{name}");
    }
    assert_eq!(Format::from_name("sarif"), None);
}

fn clean(format: Format, input: &str) -> Vec<CheckResult> {
    let records = convert_with(format, input, "repo", true).unwrap_or_default();
    for r in &records {
        assert!(r.validate().is_ok(), "{r:?}");
    }
    records
}

const CLIPPY_CLEAN: &str =
    "{\"reason\":\"compiler-artifact\"}\n{\"reason\":\"build-finished\",\"success\":true}\n";

#[test]
fn clean_pass_turns_a_finished_empty_run_into_one_pass() {
    let records = clean(Format::ClippyJson, CLIPPY_CLEAN);
    assert_eq!(outcomes(&records), [("clippy.run", Outcome::Pass)]);
    assert!(accepted(&records));
    let records = clean(Format::CargoDeny, r#"{"type":"summary","fields":{}}"#);
    assert_eq!(outcomes(&records), [("deny.run", Outcome::Pass)]);
    let scanned = r#"{"results":[],"errors":[],"paths":{"scanned":["a.py"]}}"#;
    let records = clean(Format::SemgrepJson, scanned);
    assert_eq!(outcomes(&records), [("semgrep.run", Outcome::Pass)]);
    assert!(accepted(&records));
}

#[test]
fn clean_pass_is_never_given_to_a_run_that_looked_at_nothing_or_broke() {
    // semgrep scanned no file: still unknown.
    let none = clean(
        Format::SemgrepJson,
        r#"{"results":[],"errors":[],"paths":{"scanned":[]}}"#,
    );
    assert_eq!(outcomes(&none), [("semgrep.no-results", Outcome::Unknown)]);
    let no_paths = clean(Format::SemgrepJson, r#"{"results":[],"errors":[]}"#);
    assert_eq!(
        outcomes(&no_paths),
        [("semgrep.no-results", Outcome::Unknown)]
    );
    // a tool error stays an error.
    let broken = clean(
        Format::SemgrepJson,
        r#"{"results":[],"errors":[{"type":"x"}],"paths":{"scanned":["a"]}}"#,
    );
    assert_eq!(outcomes(&broken), [("semgrep.error", Outcome::Error)]);
    // an unfinished run stays an error.
    let cut = clean(Format::ClippyJson, "{\"reason\":\"compiler-artifact\"}\n");
    assert_eq!(outcomes(&cut), [("clippy.run", Outcome::Error)]);
    let cut = clean(
        Format::CargoDeny,
        r#"{"type":"diagnostic","fields":{"code":"c","message":"m","severity":"help"}}"#,
    );
    assert_eq!(outcomes(&cut), [("deny.run", Outcome::Error)]);
    // a JUnit report with no test is never a pass.
    let empty = clean(Format::Junit, "<testsuites/>");
    assert_eq!(outcomes(&empty), [("junit.no-tests", Outcome::Unknown)]);
    assert!(!accepted(&empty));
    // without the option the clean run is unknown, as before.
    assert_eq!(
        outcomes(&run(Format::ClippyJson, CLIPPY_CLEAN)),
        [("clippy.no-findings", Outcome::Unknown)]
    );
}

#[test]
fn junit_flaky_results_warn_and_a_cut_off_report_is_refused() {
    let xml = r#"<testsuite>
  <testcase classname="a" name="flaky"><flakyFailure message="timeout">trace</flakyFailure></testcase>
  <testcase classname="a" name="flaky_err"><flakyError message="boom"/></testcase>
  <testcase classname="a" name="plain"/>
</testsuite>"#;
    let records = run(Format::Junit, xml);
    assert_eq!(
        outcomes(&records),
        [
            ("a.flaky", Outcome::Warn),
            ("a.flaky_err", Outcome::Warn),
            ("a.plain", Outcome::Pass)
        ]
    );
    assert_eq!(records[0].weight, 25);
    assert_eq!(
        records[0].evidence.as_deref(),
        Some("passed after a retry: timeout")
    );
    for cut in [
        r#"<testsuite><testcase name="a">"#,
        r#"<testsuite><testcase name="a"/><testcase name="b"><failure messa"#,
    ] {
        assert!(
            convert(Format::Junit, cut, "repo").is_err(),
            "cut-off report accepted: {cut}"
        );
    }
}

#[test]
fn semgrep_severity_set() {
    for (sev, outcome, weight) in [
        ("ERROR", Outcome::Fail, 80),
        ("HIGH", Outcome::Fail, 80),
        ("CRITICAL", Outcome::Fail, 80),
        ("WARNING", Outcome::Fail, 55),
        ("MEDIUM", Outcome::Fail, 55),
        ("INFO", Outcome::Warn, 25),
        ("LOW", Outcome::Warn, 25),
        ("INVENTORY", Outcome::Info, 0),
        ("EXPERIMENT", Outcome::Info, 0),
        ("LOUD", Outcome::Error, 80),
    ] {
        let json = format!(
            r#"{{"results":[{{"check_id":"r","extra":{{"severity":"{sev}","message":"m"}}}}],"errors":[]}}"#
        );
        let records = run(Format::SemgrepJson, &json);
        assert_eq!(
            (records[0].outcome, records[0].weight),
            (outcome, weight),
            "{sev}"
        );
    }
}

/// The records of each fixture are pinned in `tests/fixtures/*.records.jsonl`; `UPDATE_GOLDEN=1` rewrites them.
#[test]
fn fixtures_give_the_golden_records() {
    for (format, name, golden) in [
        (Format::Junit, "junit.xml", "junit.records.jsonl"),
        (Format::ClippyJson, "clippy.jsonl", "clippy.records.jsonl"),
        (Format::SemgrepJson, "semgrep.json", "semgrep.records.jsonl"),
        (Format::CargoDeny, "deny.jsonl", "deny.records.jsonl"),
    ] {
        let lines: Vec<String> = run(format, &fixture(name))
            .iter()
            .map(|r| serde_json::to_string(r).unwrap_or_default())
            .collect();
        let got = format!("{}\n", lines.join("\n"));
        let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "tests", "fixtures", golden]
            .iter()
            .collect();
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            assert!(std::fs::write(&path, &got).is_ok(), "{}", path.display());
        }
        assert_eq!(
            got,
            fixture(golden),
            "{name}: UPDATE_GOLDEN=1 to rewrite {golden}"
        );
    }
}

/// The records of an adapter's findings next to the passes of a test run, judged together under the default policy.
fn with_tests(findings: Vec<CheckResult>) -> Vec<CheckResult> {
    let cases: Vec<String> = (0..30)
        .map(|i| format!("<testcase classname=\"a\" name=\"case_{i}\"/>"))
        .collect();
    let report = format!("<testsuite>{}</testsuite>", cases.concat());
    let mut records = run(Format::Junit, &report);
    records.extend(findings);
    records
}

#[test]
fn one_warning_next_to_tests_is_accepted_and_one_low_failure_is_not() {
    let warning = r#"{"type":"diagnostic","fields":{"code":"duplicate","message":"m","severity":"warning"}}
{"type":"summary","fields":{}}"#;
    let records = with_tests(clean(Format::CargoDeny, warning));
    assert_eq!(
        outcomes(&records).last(),
        Some(&("deny.run", Outcome::Pass))
    );
    assert!(accepted(&records));
    assert!(accepted(&with_tests(run(Format::CargoDeny, warning))));
    let failure = r#"{"results":[{"check_id":"x","extra":{"severity":"ERROR"}}],"errors":[],"paths":{"scanned":["a"]}}"#;
    let records = with_tests(clean(Format::SemgrepJson, failure));
    assert_eq!(
        outcomes(&records).last(),
        Some(&("semgrep.run", Outcome::Pass))
    );
    assert!(!accepted(&records));
}

#[test]
fn deny_diagnostic_without_a_severity_is_an_error_not_dropped() {
    let input = r#"{"type":"diagnostic","fields":{"code":"banned","message":"m"}}
{"type":"summary","fields":{}}"#;
    let records = clean(Format::CargoDeny, input);
    assert_eq!(outcomes(&records), [("banned", Outcome::Error)]);
    assert!(!accepted(&records));
}

#[test]
fn a_run_with_an_unreadable_result_adds_no_pass() {
    let semgrep =
        r#"{"results":[{"extra":{"severity":"INFO"}}],"errors":[],"paths":{"scanned":["a"]}}"#;
    assert_eq!(
        outcomes(&clean(Format::SemgrepJson, semgrep)),
        [("semgrep.unreadable-result", Outcome::Error)]
    );
    let deny = r#"{"type":"diagnostic","fields":{"code":"c","message":"m","severity":"odd"}}
{"type":"summary","fields":{}}"#;
    assert_eq!(
        outcomes(&clean(Format::CargoDeny, deny)),
        [("c", Outcome::Error)]
    );
}

#[test]
fn a_run_that_broke_or_looked_at_nothing_adds_no_pass_to_its_findings() {
    for input in [
        r#"{"results":[{"check_id":"x","extra":{"severity":"INFO"}}],"errors":[{"type":"t"}],"paths":{"scanned":["a"]}}"#,
        r#"{"results":[{"check_id":"x","extra":{"severity":"INFO"}}],"errors":[],"paths":{"scanned":[]}}"#,
    ] {
        // Not through `clean`, which turns a refused input into no records.
        let records = convert_with(Format::SemgrepJson, input, "repo", true).unwrap();
        assert!(
            records
                .iter()
                .any(|r| r.check == "x" && r.outcome == Outcome::Warn),
            "{input}"
        );
        assert!(
            records.iter().all(|r| r.outcome != Outcome::Pass),
            "{input}"
        );
    }
}

#[test]
fn record_2_puts_the_line_in_location_and_keeps_the_advice() {
    let input = r#"{"results":[{"check_id":"rule","path":"a.py","start":{"line":7},"extra":{"severity":"ERROR",
        "message":"m","fix":"use x","fingerprint":"requires login","metadata":{"source":"https://example.com/rule"}}}],
        "errors":[],"paths":{"scanned":["a.py"]}}"#;
    let two = ommascore_import::convert_2(Format::SemgrepJson, input, "r", false).unwrap();
    let record = &two[0];
    assert_eq!(record.schema.as_deref(), Some("check-result/2"));
    assert_eq!(record.part.as_ref().map(|p| p.id.as_str()), Some("a.py"));
    assert_eq!(record.location.as_deref(), Some("a.py:7"));
    assert_eq!(record.fix.as_deref(), Some("use x"));
    assert_eq!(record.url.as_deref(), Some("https://example.com/rule"));
    assert_eq!(record.finding, None);
    assert!(two.iter().all(|r| r.validate().is_ok()));
    let one = ommascore_import::convert(Format::SemgrepJson, input, "r").unwrap();
    assert_eq!(one[0].part.as_ref().map(|p| p.id.as_str()), Some("a.py:7"));
    assert_eq!(
        (&one[0].schema, &one[0].location, &one[0].fix),
        (&None, &None, &None)
    );
}

#[test]
fn junit_blank_message_leaves_the_element_text_as_evidence() {
    let xml = r#"<testsuite><testcase classname="a" name="b"><failure message=" ">expected 200</failure></testcase></testsuite>"#;
    let records = run(Format::Junit, xml);
    assert_eq!(records[0].evidence.as_deref(), Some("expected 200"));
}

#[test]
fn junit_an_error_of_the_suite_is_not_a_clean_run() {
    let case = r#"<testcase name="a"/>"#;
    for xml in [
        format!(r#"<testsuite name="s">{case}<error message="setup died"/></testsuite>"#),
        format!(r#"<testsuite name="s" errors="1">{case}</testsuite>"#),
        format!(r#"<testsuites failures="2"><testsuite name="s">{case}</testsuite></testsuites>"#),
    ] {
        let records = run(Format::Junit, &xml);
        assert_eq!(
            outcomes(&records),
            [("a", Outcome::Pass), ("junit.suite-error", Outcome::Error)],
            "{xml}"
        );
        assert!(!accepted(&records), "{xml}");
    }
    let counted_once = r#"<testsuite errors="0" failures="1"><testcase name="a"><failure/></testcase></testsuite>"#;
    assert_eq!(
        outcomes(&run(Format::Junit, counted_once)),
        [("a", Outcome::Fail)]
    );
    // One failed case does not account for two counted problems.
    let one_of_two = r#"<testsuite errors="1" failures="1"><testcase name="a"><failure/></testcase></testsuite>"#;
    assert_eq!(
        outcomes(&run(Format::Junit, one_of_two)),
        [("a", Outcome::Fail), ("junit.suite-error", Outcome::Error)]
    );
    let no_case = r#"<testsuite errors="1"><error message="setup died"/></testsuite>"#;
    assert_eq!(
        outcomes(&run(Format::Junit, no_case)),
        [("junit.suite-error", Outcome::Error)]
    );
}
