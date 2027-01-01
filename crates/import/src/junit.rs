//! `JUnit` XML. Each `testcase` is one record: it passes only when it ran and has no `failure`, `error` or `skipped`.
//! A suite that reports an error or a failure which no test case of it carries is one `error` record more.

use ommascore_core::{CheckResult, Outcome};
use roxmltree::{Document, Node};

use crate::common::{ImportError, Maker, one_line};

const FORMAT: &str = "JUnit XML";
const WEIGHT: u8 = 60;
/// A test that needed a retry: worth a look, not a failure.
const FLAKY_WEIGHT: u8 = 25;

pub fn convert(xml: &str, subject: &str, version_2: bool) -> Result<Vec<CheckResult>, ImportError> {
    let doc = Document::parse(xml).map_err(|e| ImportError::Parse(e.to_string()))?;
    let root = doc.root_element();
    let name = root.tag_name().name();
    if name != "testsuites" && name != "testsuite" {
        return Err(ImportError::not(
            FORMAT,
            format!("the root is <{name}>, not <testsuites> or <testsuite>"),
        ));
    }
    let maker = Maker {
        subject,
        checker: "junit-xml",
        clean_pass: false,
        version_2,
    };
    let mut cases: Vec<CheckResult> = root
        .descendants()
        .filter(|n| n.has_tag_name("testcase"))
        .map(|case| testcase(&maker, case))
        .collect();
    let no_cases = cases.is_empty();
    cases.extend(
        root.descendants()
            .filter(|n| n.has_tag_name("testsuite") || n.has_tag_name("testsuites"))
            .filter(|suite| reports_more(*suite))
            .map(|suite| suite_error(&maker, suite)),
    );
    // A suite that died before its first test is an error, not merely a report with nothing in it.
    if no_cases && cases.is_empty() {
        cases.push(maker.about_run(
            "junit.no-tests",
            Outcome::Unknown,
            "the report has no test cases, which does not say that anything was tested",
        ));
    }
    Ok(cases)
}

fn failed(node: Node<'_, '_>) -> bool {
    node.has_tag_name("error") || node.has_tag_name("failure")
}

/// Whether the suite says something failed that none of its test cases says: a setup that died, say.
fn reports_more(suite: Node<'_, '_>) -> bool {
    if suite.children().any(failed) {
        return true;
    }
    let counted = ["errors", "failures"]
        .iter()
        .filter_map(|key| suite.attribute(*key)?.trim().parse::<u64>().ok())
        .fold(0, u64::saturating_add);
    // Every `error` or `failure` of a case accounts for one of the counted.
    let carried = suite
        .descendants()
        .filter(|n| n.has_tag_name("testcase"))
        .flat_map(|case| case.children())
        .filter(|n| failed(*n))
        .count();
    u64::try_from(carried).unwrap_or(u64::MAX) < counted
}

fn suite_error(maker: &Maker<'_>, suite: Node<'_, '_>) -> CheckResult {
    let name = suite.attribute("name").map_or("", str::trim);
    let why = suite
        .children()
        .find(|n| failed(*n))
        .and_then(|n| n.attribute("message").or_else(|| n.text()))
        .map_or_else(String::new, one_line);
    maker.about_run(
        "junit.suite-error",
        Outcome::Error,
        &format!("suite `{name}` reports an error outside its test cases: {why}"),
    )
}

fn testcase(maker: &Maker<'_>, case: Node<'_, '_>) -> CheckResult {
    let name = case.attribute("name").map_or("", str::trim);
    if name.is_empty() {
        return maker.about_run(
            "junit.unreadable-testcase",
            Outcome::Error,
            "a test case has no name",
        );
    }
    let check = match case.attribute("classname").map(str::trim) {
        Some(class) if !class.is_empty() => format!("{class}.{name}"),
        _ => name.to_owned(),
    };
    let child = |tag: &str| case.children().find(|n| n.has_tag_name(tag));
    // The worst child decides: a crashed test is an error, a failed one a fail, a skipped one did not run.
    let (outcome, why) = if let Some(n) = child("error") {
        (Outcome::Error, Some(n))
    } else if let Some(n) = child("failure") {
        (Outcome::Fail, Some(n))
    } else if let Some(n) = child("skipped") {
        (Outcome::Unknown, Some(n))
    } else if let Some(n) = child("flakyFailure").or_else(|| child("flakyError")) {
        // A test that failed and then passed on a retry: it passed, but not on the first try.
        (Outcome::Warn, Some(n))
    } else {
        (Outcome::Pass, None)
    };
    let evidence = why.map_or_else(String::new, |n| {
        let text = n
            .attribute("message")
            .filter(|message| !message.trim().is_empty())
            .or_else(|| n.text())
            .unwrap_or_default()
            .to_owned();
        match outcome {
            Outcome::Unknown if text.trim().is_empty() => "skipped, so not run".to_owned(),
            Outcome::Warn => format!("passed after a retry: {}", one_line(&text)),
            _ => one_line(&text),
        }
    });
    let weight = if outcome == Outcome::Warn {
        FLAKY_WEIGHT
    } else {
        WEIGHT
    };
    let mut record = maker.record(&check, outcome, weight, 100, &evidence);
    if let Some(file) = case.attribute("file") {
        // The line only goes to version 2's `location`: in version 1 the part is the file, as it always was.
        let line = case
            .attribute("line")
            .filter(|_| maker.version_2)
            .and_then(|l| l.parse().ok());
        maker.place(&mut record, file, line);
    }
    record
}
