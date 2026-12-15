//! `JUnit` XML:`<testsuites>` or `<testsuite>` with `<testcase>` children. A test with no result element passed;
//! `failure` is a fail, `error` an error (the test could not finish), `skipped` an unknown (it checked nothing), and
//! `flakyFailure` / `flakyError` (passed after a retry) a warn. A report with no test is one `unknown`.

use ommascore_core::{CheckResult, Outcome};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use crate::common::{ConvertError, Format, Options, Records, file_part, one_line};

/// What a test counts in health: a unit of check, not a release gate.
const PASS_WEIGHT: u8 = 50;
const FAIL_WEIGHT: u8 = 70;
const SKIPPED_WEIGHT: u8 = 40;
const FLAKY_WEIGHT: u8 = 25;
/// A test result is firm: the runner saw it happen.
const CONFIDENCE: u8 = 90;

/// One `<testcase>` while it is read.
#[derive(Debug, Default)]
struct Case {
    classname: String,
    name: String,
    file: Option<String>,
    line: Option<u64>,
    /// The first result element: its kind and its `message` attribute.
    result: Option<(Kind, String)>,
    /// The text inside the result element, the message when the attribute is absent.
    body: String,
}

/// The result elements this reader knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Failure,
    Error,
    Skipped,
    Flaky,
}

impl Kind {
    fn of(element: &str) -> Option<Self> {
        match element {
            "failure" => Some(Self::Failure),
            "error" => Some(Self::Error),
            "skipped" => Some(Self::Skipped),
            "flakyFailure" | "flakyError" => Some(Self::Flaky),
            _ => None,
        }
    }
}

pub fn convert(input: &str, options: &Options) -> Result<Vec<CheckResult>, ConvertError> {
    let unreadable = |why: String| ConvertError::unreadable(Format::Junit, why);
    let records = Records::new(Format::Junit, options, None);
    let mut reader = Reader::from_str(input);
    reader.config_mut().expand_empty_elements = true;
    let mut out = Vec::new();
    let mut root_seen = false;
    let mut case: Option<Case> = None;
    let mut in_result = false;
    // Elements opened and not yet closed: a report cut off in the middle ends with some still open.
    let mut open = 0_usize;
    loop {
        let event = reader.read_event().map_err(|e| {
            unreadable(format!(
                "XML error at byte {}: {e}",
                reader.error_position()
            ))
        })?;
        match &event {
            Event::Start(_) => open += 1,
            Event::End(_) => open = open.saturating_sub(1),
            _ => {}
        }
        match event {
            Event::Eof => break,
            Event::Start(e) => {
                let name = e.local_name();
                if !root_seen {
                    root_seen = true;
                    if !matches!(name.as_ref(), "testsuites" | "testsuite") {
                        return Err(unreadable(format!(
                            "the root element is <{}>, not <testsuites> or <testsuite>",
                            name.as_ref()
                        )));
                    }
                } else if name.as_ref() == "testcase" {
                    case = Some(start_case(&e).map_err(unreadable)?);
                } else if let (Some(c), Some(kind)) = (case.as_mut(), Kind::of(name.as_ref())) {
                    in_result = c.result.is_none();
                    if in_result {
                        c.result = Some((kind, attribute(&e, "message").map_err(unreadable)?));
                    }
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                "testcase" => {
                    if let Some(c) = case.take() {
                        out.push(record(&records, &c));
                    }
                }
                other if Kind::of(other).is_some() => in_result = false,
                _ => {}
            },
            Event::Text(t) if in_result => push_text(&mut case, &t.xml10_content()),
            Event::CData(t) if in_result => push_text(&mut case, &t.xml10_content()),
            Event::GeneralRef(r) if in_result => {
                if let Some(c) = entity(&r) {
                    push_text(&mut case, &c.to_string());
                }
            }
            _ => {}
        }
    }
    if !root_seen {
        return Err(unreadable("no XML element".to_owned()));
    }
    if open > 0 {
        return Err(unreadable(
            "the document ends inside an element: the report is cut off".to_owned(),
        ));
    }
    if out.is_empty() {
        out.push(records.about_run(
            "no-tests",
            Outcome::Unknown,
            "the report has no test, which does not say that anything was checked",
        ));
    }
    Ok(out)
}

fn push_text(case: &mut Option<Case>, text: &str) {
    if let Some(c) = case {
        c.body.push_str(text);
    }
}

/// The character a predefined or numeric entity reference stands for.
fn entity(reference: &quick_xml::events::BytesRef<'_>) -> Option<char> {
    match &**reference {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        other => {
            let number = other.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

/// An attribute of the element, unescaped; empty when absent.
fn attribute(element: &BytesStart<'_>, name: &str) -> Result<String, String> {
    for attr in element.attributes() {
        let attr = attr.map_err(|e| format!("attribute: {e}"))?;
        if attr.key.local_name().as_ref() == name {
            return attr
                .normalized_value(XmlVersion::Implicit1_0)
                .map(std::borrow::Cow::into_owned)
                .map_err(|e| format!("attribute {name}: {e}"));
        }
    }
    Ok(String::new())
}

fn start_case(element: &BytesStart<'_>) -> Result<Case, String> {
    let file = attribute(element, "file")?;
    Ok(Case {
        classname: attribute(element, "classname")?,
        name: attribute(element, "name")?,
        file: Some(file).filter(|f| !f.is_empty()),
        line: attribute(element, "line")?.parse().ok(),
        ..Case::default()
    })
}

fn record(records: &Records<'_>, case: &Case) -> CheckResult {
    let check = match (case.classname.trim(), case.name.trim()) {
        ("", "") => "junit.unnamed-test".to_owned(),
        ("", name) => name.to_owned(),
        (class, "") => class.to_owned(),
        (class, name) => format!("{class}::{name}"),
    };
    let (outcome, weight) = match case.result.as_ref().map(|(kind, _)| kind) {
        None => (Outcome::Pass, PASS_WEIGHT),
        Some(Kind::Failure) => (Outcome::Fail, FAIL_WEIGHT),
        Some(Kind::Error) => (Outcome::Error, FAIL_WEIGHT),
        Some(Kind::Skipped) => (Outcome::Unknown, SKIPPED_WEIGHT),
        Some(Kind::Flaky) => (Outcome::Warn, FLAKY_WEIGHT),
    };
    let mut record = records.record(&check, outcome, weight, CONFIDENCE);
    if let Some((kind, message)) = &case.result {
        let why = if message.trim().is_empty() {
            one_line(&case.body)
        } else {
            one_line(message)
        };
        record.evidence = Some(match kind {
            Kind::Flaky => format!("passed after a retry: {why}"),
            _ => why,
        })
        .filter(|e| !e.trim().is_empty());
    }
    record.part = case
        .file
        .as_deref()
        .and_then(|file| file_part(file, case.line));
    record
}
