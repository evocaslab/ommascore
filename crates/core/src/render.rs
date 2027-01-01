//! Ways to show a [`Report`] outside the CLI line: [`explain`] (why this verdict, what would change it), [`markdown`]
//! (a pull request comment), [`badge`] (a shields.io endpoint) and [`sarif`] (a SARIF 2.1.0 log of the failures).
//!
//! All four are pure functions of the report: no IO, no clock, same input and same output.

use std::fmt::Write as _;

use serde::Serialize;
use serde_json::{Value, json};

use crate::health::AreaHealth;
use crate::record::CheckResult;
use crate::report::{Decision, FailedRule, Report};
use crate::verdict::{DEFAULT_POLICY, NO_REQUIRED_LIST};

/// The SARIF version `sarif()` writes.
pub const SARIF_VERSION: &str = "2.1.0";

/// The URL of the SARIF 2.1.0 JSON Schema, written into the log's `$schema`.
pub const SARIF_SCHEMA_URL: &str = "https://json.schemastore.org/sarif-2.1.0.json";

/// Append formatted text to a `String`; writing to a `String` cannot fail, so a failure is dropped visibly.
fn put(text: &mut String, args: std::fmt::Arguments<'_>) {
    if text.write_fmt(args).is_err() {
        text.push('?');
    }
}

macro_rules! put {
    ($text:expr, $($arg:tt)*) => { put(&mut $text, format_args!($($arg)*)) };
}

macro_rules! putln {
    ($text:expr, $($arg:tt)*) => {{
        put(&mut $text, format_args!($($arg)*));
        $text.push('\n');
    }};
}

/// What to do about a rule that did not hold.
fn remedy(rule: &str) -> &'static str {
    match rule {
        "no_fail_at" => {
            "Fix the failing records, or suppress each with a reason and an `added` date; the policy caps how long it holds (at most 90 days)."
        }
        "min_health" => {
            "Fix the heaviest failing checks first: health must reach the policy minimum."
        }
        "min_coverage" => {
            "Make the checks that did not run (unknown, error) run, so more of the weight is checked."
        }
        "required_members" => "Run missing required checks and resolve checker errors.",
        "suppressions" => {
            "Renew or remove the suppressions that are expired, past the cap or without a reason."
        }
        "unknown_health" => {
            "Give at least one record that can be weighed: health cannot be unknown."
        }
        "max_suppressed_share" => {
            "Fix suppressed records and remove their suppressions until the share is within the maximum."
        }
        "min_checker_health" => {
            "Fix the failing records of each named checker: its own health must reach the policy minimum."
        }
        "min_certainty" => {
            "Check the unsure records again with a better method: certainty must reach the policy minimum."
        }
        _ => "See the policy for this rule.",
    }
}

/// The text `explain` adds to a reject: the records of [`crate::minimal_fix`] (positions in `results`), or why there
/// are none.
#[must_use]
pub fn fix_hint(results: &[CheckResult], fix: Option<&[usize]>) -> String {
    let Some(fix) = fix else {
        return "No fix of these records alone turns it to accept. Check for missing required results, low certainty or suppressions."
            .to_owned();
    };
    let mut text = format!(
        "Minimal fix: make these {} record(s) pass and it turns to accept (each one is needed):",
        fix.len()
    );
    for r in fix.iter().filter_map(|i| results.get(*i)) {
        put!(text, "\n  {}", record_line(r));
    }
    text
}

fn verdict_word(r: &Report) -> &'static str {
    match r.verdict {
        Decision::Accept => "accept",
        Decision::Reject => "reject",
    }
}

fn number(value: Option<u8>) -> String {
    value.map_or_else(|| "unknown".to_owned(), |v| v.to_string())
}

fn outcome_word(r: &CheckResult) -> String {
    match serde_json::to_value(r.outcome) {
        Ok(Value::String(s)) => s,
        _ => "?".to_owned(),
    }
}

/// `check [part]: outcome (weight W, confidence C) - evidence`.
fn record_line(r: &CheckResult) -> String {
    let part = r
        .part
        .as_ref()
        .map_or_else(String::new, |p| format!(" [{}]", p.id));
    let evidence = r
        .evidence
        .as_ref()
        .map_or_else(String::new, |e| format!(" - {e}"));
    let more: String = [("at", &r.location), ("fix", &r.fix), ("see", &r.url)]
        .iter()
        .filter_map(|(label, value)| value.as_ref().map(|v| format!("; {label} {v}")))
        .collect();
    format!(
        "{}{part}: {} (weight {}, confidence {}){evidence}{more}",
        r.check,
        outcome_word(r),
        r.weight,
        r.confidence
    )
}

/// `100 %`, or `unknown` without a sign.
fn percent(value: Option<u8>) -> String {
    value.map_or_else(|| "unknown".to_owned(), |v| format!("{v} %"))
}

/// `health 80; coverage 100 %; 2 record(s)`, unknown said as such.
fn area_numbers(a: &AreaHealth) -> String {
    let coverage = percent(a.coverage);
    let partial = if a.partial { " partial" } else { "" };
    format!(
        "health {}; coverage {coverage}{partial}; {} record(s)",
        number(a.health),
        a.records
    )
}

/// `area security: health 80; ...`, or `no area given: ...` for the records without one.
#[must_use]
pub fn area_line(a: &AreaHealth) -> String {
    let name = a
        .area
        .as_ref()
        .map_or_else(|| "no area given".to_owned(), |n| format!("area {n}"));
    format!("{name}: {}", area_numbers(a))
}

/// The first lines every text form starts with: the verdict, the policy, health and coverage.
fn headline(r: &Report) -> String {
    let subject = r.subject.as_deref().unwrap_or("(no records)");
    let mut text = format!(
        "{subject}: {} by {}@{}; health {}, coverage {}",
        verdict_word(r),
        r.policy.name,
        r.policy.version,
        number(r.health),
        percent(r.coverage),
    );
    if r.policy.looser_than_default {
        put!(text, "; looser than default {DEFAULT_POLICY}");
    }
    if let Some(cap) = &r.cap {
        put!(
            text,
            "; capped from {} to {} by {} ({} fails)",
            number(r.health_uncapped),
            cap.health_max,
            cap.rule,
            cap.fails
        );
    }
    if r.partial {
        text.push_str("; partial (under 50 % checked)");
    }
    if let Some(weakest) = &r.weakest_area {
        put!(text, "; weakest area {weakest}");
    }
    if !r.required_listed {
        put!(text, "; {NO_REQUIRED_LIST}");
    }
    if let Some(base) = &r.policy.base {
        put!(text, "; extends {base}");
        let each: Vec<String> = r
            .policy
            .changes
            .iter()
            .map(|c| {
                let looser = if c.looser { " (looser)" } else { "" };
                format!("{} {} -> {}{looser}", c.key, c.from, c.to)
            })
            .collect();
        if !each.is_empty() {
            put!(text, " with {}", each.join(", "));
        }
    }
    if !r.replaced_weights.is_empty() {
        let each: Vec<String> = r
            .replaced_weights
            .iter()
            .map(|w| format!("{} {} -> {}", w.check, w.from, w.to))
            .collect();
        put!(
            text,
            "; weights replaced by the policy: {}",
            each.join(", ")
        );
    }
    text
}

/// Why the verdict is what it is, and what would change it, as plain text.
///
/// An accept lists the rules that held; a reject lists, for each rule that did not hold, its numbers, the records
/// behind it and what to do.
#[must_use]
pub fn explain(r: &Report) -> String {
    let mut text = headline(r);
    text.push('\n');
    for a in &r.areas {
        putln!(text, "  {}", area_line(a));
    }
    if r.failed.is_empty() {
        text.push_str("Every rule of the policy holds:\n");
        for rule in &r.rules {
            putln!(text, "  ok {}: {}", rule.rule, rule.detail);
        }
        text.push_str("It would turn to reject if any of these rules stopped holding.\n");
        return text;
    }
    for f in &r.failed {
        putln!(text, "\nNot held: {} - {}", f.rule, f.detail);
        for rec in &f.records {
            putln!(text, "  {}", record_line(rec));
        }
        putln!(text, "  To change it: {}", remedy(f.rule));
    }
    let held: Vec<&str> = r.rules.iter().filter(|x| x.ok).map(|x| x.rule).collect();
    if !held.is_empty() {
        putln!(text, "\nHeld: {}", held.join(", "));
    }
    text.push_str("The verdict turns to accept only when every rule above holds.\n");
    text
}

/// A Markdown summary for a pull request comment.
#[must_use]
pub fn markdown(r: &Report) -> String {
    let icon = match r.verdict {
        Decision::Accept => "✅",
        Decision::Reject => "❌",
    };
    let mut text = format!(
        "### {icon} OmmaScore: {}\n\n{}\n\n",
        verdict_word(r),
        headline(r)
    );
    if !r.areas.is_empty() {
        text.push_str("| Area | Result |\n| --- | --- |\n");
        for a in &r.areas {
            let name = a.area.as_deref().unwrap_or("no area given");
            putln!(text, "| {} | {} |", cell(name), area_numbers(a));
        }
        text.push('\n');
    }
    text.push_str("| Rule | Holds | Detail |\n| --- | --- | --- |\n");
    for rule in &r.rules {
        putln!(
            text,
            "| `{}` | {} | {} |",
            rule.rule,
            if rule.ok { "yes" } else { "**no**" },
            cell(&rule.detail)
        );
    }
    for f in &r.failed {
        put!(text, "\n**{}**: {}\n\n", f.rule, remedy(f.rule));
        for rec in &f.records {
            putln!(text, "- {}", record_line(rec));
        }
    }
    put!(
        text,
        "\n<sub>policy {}@{} (sha256 {}), judged on {}</sub>\n",
        r.policy.name,
        r.policy.version,
        r.policy.hash.chars().take(12).collect::<String>(),
        r.today
    );
    text
}

/// A table cell: a pipe or a line break would break the table.
fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ")
}

/// The badge value: a shields.io endpoint (`schemaVersion` 1), e.g. `accept 92`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Badge {
    /// Always 1.
    pub schema_version: u8,
    /// The left half: `ommascore`.
    pub label: &'static str,
    /// The right half: the verdict and health, e.g. `accept 92`, `reject 40`, `reject unknown`.
    pub message: String,
    /// A shields.io color name.
    pub color: &'static str,
}

/// The badge of a report. Unknown health is grey, never green: a reject is red or orange, an accept green or yellow
/// (yellow when only partly checked).
#[must_use]
pub fn badge(r: &Report) -> Badge {
    let color = match (r.verdict, r.health) {
        (_, None) => "lightgrey",
        (Decision::Reject, Some(h)) if h < 50 => "red",
        (Decision::Reject, Some(_)) => "orange",
        (Decision::Accept, Some(_)) if r.partial => "yellow",
        (Decision::Accept, Some(_)) => "brightgreen",
    };
    Badge {
        schema_version: 1,
        label: "ommascore",
        message: format!("{} {}", verdict_word(r), number(r.health)),
        color,
    }
}

/// The rules of the policy as SARIF `reportingDescriptor`s.
fn sarif_rules(r: &Report) -> Vec<Value> {
    r.rules
        .iter()
        .map(|x| {
            json!({
                "id": x.rule,
                "shortDescription": { "text": x.rule },
                "help": { "text": remedy(x.rule) },
            })
        })
        .collect()
}

fn sarif_level(r: &CheckResult) -> &'static str {
    match outcome_word(r).as_str() {
        "warn" => "warning",
        "fail" | "error" => "error",
        _ => "note",
    }
}

fn logical(subject: Option<&str>, rec: Option<&CheckResult>) -> Value {
    let part = rec.and_then(|r| r.part.as_ref()).map(|p| p.id.as_str());
    let name = part.or(subject).unwrap_or("(no records)");
    let qualified = match (subject, part) {
        (Some(subject), Some(id)) => format!("{subject}::{id}"),
        _ => name.to_owned(),
    };
    json!([{ "name": name, "fullyQualifiedName": qualified }])
}

fn sarif_results(r: &Report, f: &FailedRule) -> Vec<Value> {
    let rule_index = r.rules.iter().position(|x| x.rule == f.rule);
    if f.records.is_empty() {
        return vec![json!({
            "ruleId": f.rule,
            "ruleIndex": rule_index,
            "level": "error",
            "message": { "text": f.detail },
            "locations": [{ "logicalLocations": logical(r.subject.as_deref(), None) }],
        })];
    }
    f.records
        .iter()
        .map(|rec| {
            json!({
                "ruleId": f.rule,
                "ruleIndex": rule_index,
                "level": sarif_level(rec),
                "message": { "text": format!("{}: {}", f.detail, record_line(rec)) },
                "locations": [{ "logicalLocations": logical(r.subject.as_deref(), Some(rec)) }],
                "properties": {
                    "check": rec.check,
                    "outcome": outcome_word(rec),
                    "weight": rec.weight,
                    "confidence": rec.confidence,
                },
            })
        })
        .collect()
}

/// A SARIF 2.1.0 log of one verdict: the policy rules as `rules`, one result per record behind each failed rule (or one
/// per rule that fails for want of records). An accept has a run with no results. Run properties carry the verdict,
/// health and coverage, so a consumer never has to read an empty result list as "fine" without the verdict.
#[must_use]
pub fn sarif(r: &Report) -> Value {
    let results: Vec<Value> = r.failed.iter().flat_map(|f| sarif_results(r, f)).collect();
    json!({
        "$schema": SARIF_SCHEMA_URL,
        "version": SARIF_VERSION,
        "runs": [{
            "tool": { "driver": {
                "name": "ommascore",
                "semanticVersion": env!("CARGO_PKG_VERSION"),
                "informationUri": "https://docs.evocaslab.com/ommascore/",
                "rules": sarif_rules(r),
            } },
            "results": results,
            "properties": {
                "verdict": verdict_word(r),
                "subject": r.subject,
                "policy": format!("{}@{}", r.policy.name, r.policy.version),
                "health": r.health,
                "coverage": r.coverage,
                "today": r.today,
            },
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::report;
    use crate::verdict::Policy;

    fn rec(check: &str, outcome: &str, weight: u8) -> CheckResult {
        serde_json::from_value(json!({
            "subject": "repo:x", "check": check, "outcome": outcome,
            "weight": weight, "confidence": 100, "evidence": "because",
        }))
        .unwrap()
    }

    fn rejected() -> Report {
        let rs = vec![
            rec("a", "pass", 60),
            rec("b", "pass", 60),
            rec("d", "fail", 40),
        ];
        report(&rs, &Policy::builtin("strict@1").unwrap(), "2026-12-06").unwrap()
    }

    fn accepted() -> Report {
        report(
            &[rec("a", "pass", 60)],
            &Policy::builtin("strict@1").unwrap(),
            "2026-12-06",
        )
        .unwrap()
    }

    #[test]
    fn no_fix_hint_names_possible_causes() {
        let hint = fix_hint(&[], None);
        assert!(hint.contains("missing"));
        assert!(hint.contains("low certainty"));
        assert!(hint.contains("suppressions"));
    }

    #[test]
    fn required_members_remedy_covers_missing_checks_and_checker_errors() {
        let advice = remedy("required_members");
        assert!(advice.contains("missing"));
        assert!(advice.contains("checker errors"));
    }

    #[test]
    fn logical_names_qualify_each_part_with_its_subject() {
        let mut record = rec("a", "fail", 60);
        for id in ["src/a.rs", "src/b.rs"] {
            record.part = Some(serde_json::from_value(json!({"kind": "file", "id": id})).unwrap());
            let locations = logical(Some("repo:x"), Some(&record));
            assert_eq!(locations[0]["name"], id);
            assert_eq!(locations[0]["fullyQualifiedName"], format!("repo:x::{id}"));
        }
    }

    #[test]
    fn explain_names_the_rule_the_record_and_the_remedy() {
        let t = explain(&rejected());
        assert!(t.starts_with("repo:x: reject by strict@1"), "{t}");
        assert!(t.contains("Not held: no_fail_at"), "{t}");
        assert!(
            t.contains("d: fail (weight 40, confidence 100) - because"),
            "{t}"
        );
        assert!(t.contains("To change it: Fix the failing records"), "{t}");
    }

    #[test]
    fn explain_of_an_accept_lists_the_rules_that_hold() {
        let t = explain(&accepted());
        assert!(t.contains("Every rule of the policy holds"), "{t}");
        assert!(t.contains("ok min_health"), "{t}");
        assert!(!t.contains("Not held"), "{t}");
    }

    #[test]
    fn markdown_has_a_rule_table_and_the_failed_records() {
        let t = markdown(&rejected());
        assert!(t.starts_with("### ❌ OmmaScore: reject"), "{t}");
        assert!(t.contains("| `no_fail_at` | **no** |"), "{t}");
        assert!(t.contains("- d: fail"), "{t}");
        assert!(markdown(&accepted()).starts_with("### ✅ OmmaScore: accept"));
    }

    #[test]
    fn the_no_fail_at_remedy_asks_for_the_added_date() {
        let t = explain(&rejected());
        assert!(t.contains("an `added` date"), "{t}");
    }

    #[test]
    fn a_looser_policy_says_so_in_explain_and_markdown() {
        let looser = "; looser than default strict@2";
        let r = rejected();
        for t in [explain(&r), markdown(&r)] {
            assert!(t.contains(looser), "{t}");
        }
        let strict = report(&[], &Policy::strict(), "2026-12-06").unwrap();
        for t in [explain(&strict), markdown(&strict)] {
            assert!(!t.contains(looser), "{t}");
        }
    }

    #[test]
    fn a_table_cell_has_no_line_break_of_either_kind() {
        assert_eq!(cell("a\r\nb\rc|d"), "a  b c\\|d");
    }

    #[test]
    fn unknown_coverage_has_no_percent_sign() {
        let r = report(&[], &Policy::builtin("strict@1").unwrap(), "2026-12-06").unwrap();
        for t in [explain(&r), markdown(&r)] {
            assert!(t.contains("coverage unknown"), "{t}");
            assert!(!t.contains("unknown %"), "{t}");
        }
    }

    #[test]
    fn the_badge_is_a_shields_endpoint() {
        let b = badge(&accepted());
        assert_eq!(b.message, "accept 100");
        assert_eq!(b.color, "brightgreen");
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(v["schemaVersion"], 1);
        assert_eq!(v["label"], "ommascore");
        let bad = badge(&rejected());
        assert_eq!(bad.message, "reject 75");
        assert_eq!(bad.color, "orange");
    }

    #[test]
    fn unknown_health_is_a_grey_badge_never_green() {
        let r = report(&[], &Policy::builtin("strict@1").unwrap(), "2026-12-06").unwrap();
        let b = badge(&r);
        assert_eq!(b.message, "reject unknown");
        assert_eq!(b.color, "lightgrey");
    }

    #[test]
    fn sarif_has_one_result_per_failed_record_and_the_verdict() {
        let log = sarif(&rejected());
        assert_eq!(log["version"], "2.1.0");
        let run = &log["runs"][0];
        assert_eq!(run["properties"]["verdict"], "reject");
        assert_eq!(run["tool"]["driver"]["name"], "ommascore");
        let results = run["results"].as_array().unwrap();
        assert!(results.iter().any(|x| x["ruleId"] == "no_fail_at"
            && x["level"] == "error"
            && x["properties"]["check"] == "d"));
        // Every ruleIndex points at the rule with that id.
        let rules = run["tool"]["driver"]["rules"].as_array().unwrap();
        for x in results {
            let i = usize::try_from(x["ruleIndex"].as_u64().unwrap()).unwrap();
            assert_eq!(rules[i]["id"], x["ruleId"]);
        }
    }

    #[test]
    fn sarif_of_an_accept_has_no_results_but_says_accept() {
        let log = sarif(&accepted());
        assert_eq!(log["runs"][0]["results"], json!([]));
        assert_eq!(log["runs"][0]["properties"]["verdict"], "accept");
    }

    #[test]
    fn a_rule_that_fails_for_want_of_records_still_gets_a_result() {
        let r = report(&[], &Policy::builtin("strict@1").unwrap(), "2026-12-06").unwrap();
        let log = sarif(&r);
        assert!(
            !log["runs"][0]["results"].as_array().unwrap().is_empty(),
            "{log}"
        );
    }
}
