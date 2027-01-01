//! The page on the golden cases: the right verdict, no unanswered check among the passes, no foreign text as markup.

use std::fs;
use std::path::Path;

use ommascore_core::{CheckResult, Outcome, Policy, verdict};
use ommascore_page::page;
use serde_json::{Value, json};

const TODAY: &str = "2026-12-06";

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a record that does not parse fails the test"
)]
fn records(values: &Value) -> Vec<CheckResult> {
    serde_json::from_value(values.clone()).unwrap()
}

#[expect(
    clippy::unwrap_used,
    reason = "a test helper: a missing built-in policy fails the test"
)]
fn strict() -> Policy {
    Policy::builtin("strict@1").unwrap()
}

/// The folded group "Passed", or nothing.
fn passed(html: &str) -> &str {
    html.split_once("<summary>Passed (")
        .and_then(|(_, rest)| rest.split_once("</details>"))
        .map_or("", |(group, _)| group)
}

#[test]
fn every_golden_report_gives_a_page_with_its_verdict() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden/report");
    let mut pages = 0;
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let case: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let policy = match case["policy"].as_str() {
            Some(name) => Policy::builtin(name).unwrap(),
            None => Policy::parse(case["policy_text"].as_str().unwrap()).unwrap(),
        };
        let results = records(&case["results"]);
        let today = case["today"].as_str().unwrap();
        let html = page(&results, &policy, today).unwrap();
        let accepted = verdict(&results, &policy, today).unwrap().accept;
        assert_eq!(!html.contains("Not accepted"), accepted, "{path:?}");
        assert_eq!(
            Some(html.contains("looser than default")),
            case["report"]["policy"]["looser_than_default"].as_bool(),
            "{path:?}"
        );
        assert!(!passed(&html).contains("Did not run"), "{path:?}");
        assert!(!passed(&html).contains("Could not tell"), "{path:?}");
        assert_eq!(html, page(&results, &policy, today).unwrap(), "{path:?}");
        pages += 1;
    }
    assert!(pages > 0);
}

#[test]
fn an_accept_with_an_unanswered_check_says_so_first() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../golden/43-a-zero-checker-floor-never-rejects.json");
    let case: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let policy = Policy::parse(case["policy_text"].as_str().unwrap()).unwrap();
    let results = records(&case["results"]);
    assert!(verdict(&results, &policy, TODAY).unwrap().accept);
    let html = page(&results, &policy, TODAY).unwrap();
    assert!(
        html.contains("Accepted, but not everything was checked"),
        "{html}"
    );
    assert!(html.contains("<h2>No answer (1)</h2>"), "{html}");
    assert_eq!(passed(&html).matches("<h3>").count(), 1);
}

#[test]
fn no_record_is_not_accepted() {
    let html = page(&[], &strict(), TODAY).unwrap();
    assert!(html.contains("Not accepted"), "{html}");
    assert!(html.contains("sent nothing"), "{html}");
}

#[test]
fn a_foreign_text_never_becomes_markup() {
    let evil =
        "</title></style><script>x()</script><img src=x onerror=\"x()\">\'\"{{ 7*7 }}\u{202e}";
    let one = |outcome: &str, url: &str| {
        json!({
            "schema": "check-result/2", "subject": evil, "check": evil, "checker": evil, "outcome": outcome,
            "weight": 80, "confidence": 100, "evidence": evil, "fix": evil, "url": url,
            "part": {"kind": "file", "id": evil},
            "suppression": {"why": evil, "added": "2026-12-01", "until": "2026-12-05"},
        })
    };
    // Built without the reader's own checks: the page must hold by itself.
    let results = records(&json!([
        one("fail", "https://x.example/\" onmouseover=\"x()"),
        one("error", "javascript:x()"),
        one("fail", "data:text/html,x"),
    ]));
    let html = page(&results, &strict(), TODAY).unwrap();
    for bad in [
        "<script",
        "<img",
        "onerror=\"",
        "onmouseover=\"",
        "href=\"javascript",
        "href=\"data",
    ] {
        assert!(!html.contains(bad), "{bad}: {html}");
    }
    assert_eq!(html.matches("</title>").count(), 1);
    assert_eq!(html.matches("</style>").count(), 1);
    assert_eq!(html.matches("href=").count(), 1);
    assert!(html.contains("default-src 'none'"));
}

#[test]
fn a_page_loads_nothing_and_runs_nothing() {
    let results = records(&json!([
        {"subject":"r","check":"a","outcome":"fail","weight":90,"confidence":100},
        {"subject":"r","check":"b","outcome":"unknown","weight":50,"confidence":100},
    ]));
    assert!(results.iter().any(|r| r.outcome == Outcome::Unknown));
    let html = page(&results, &strict(), TODAY).unwrap();
    for bad in ["<script", "<link", "src=", "@import", "url("] {
        assert!(!html.contains(bad), "{bad}");
    }
    assert!(html.contains("without an answer"), "{html}");
}
