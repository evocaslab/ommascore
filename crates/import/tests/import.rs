//! One fixture and the empty and broken cases for each adapter. Every record must be valid, and an input that says
//! nothing must never be accepted by the strict policy.

use std::path::PathBuf;

use ommascore_core::{CheckResult, Outcome, PartKind, Policy, verdict};
use ommascore_import::{Format, ImportError, convert};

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
