//! The golden cases in `golden/` (the contract every binding must reproduce) and the committed JSON Schema.
//!
//! `UPDATE_SCHEMA=1 cargo test -p ommascore-core --test golden` rewrites the two files in `schema/`
//! (the `just q-schema` recipe); without it the test fails when a file is stale.

use std::fs;
use std::path::{Path, PathBuf};

use ommascore_core::{
    CheckResult, Health, Policy, Verdict, aggregate, check_result_2_schema, check_result_schema,
    diff, diff_report_schema, is_calendar_date, minimal_fix, report, verdict,
    verdict_report_schema,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    name: String,
    /// A built-in policy by name; a case has this or `policy_text`.
    policy: Option<String>,
    /// A whole policy file, inline.
    policy_text: Option<String>,
    today: String,
    results: Vec<serde_json::Value>,
    expect: Expect,
}

/// A case is either refused (a text the refusal must contain) or judged.
#[derive(Deserialize)]
#[serde(untagged)]
enum Expect {
    Refused {
        refused: String,
    },
    Judged {
        health: Option<u8>,
        uncapped: Option<u8>,
        coverage: Option<u8>,
        /// Checked when the case states it.
        certainty: Option<u8>,
        capped: bool,
        accept: bool,
        failed_rules: Vec<String>,
    },
}

/// The policy a case names or carries.
fn policy_of(case: &Case) -> Result<Policy, String> {
    match (&case.policy, &case.policy_text) {
        (Some(id), None) => Policy::builtin(id),
        (None, Some(text)) => Policy::parse(text),
        _ => return Err("a case has exactly one of policy and policy_text".to_owned()),
    }
    .map_err(|e| e.to_string())
}

/// Read one record as a binding must: parse it, then validate it.
fn read(value: &serde_json::Value) -> Result<CheckResult, String> {
    let r: CheckResult = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    r.validate().map_err(|e| e.to_string())?;
    Ok(r)
}

/// Read and judge a whole case; the error is the first refusal.
fn judge(case: &Case) -> Result<(Health, Verdict), String> {
    let results = case
        .results
        .iter()
        .map(read)
        .collect::<Result<Vec<_>, _>>()?;
    let policy = policy_of(case)?;
    let h = aggregate(&results, &policy.score, &case.today).map_err(|e| e.to_string())?;
    let v = verdict(&results, &policy, &case.today).map_err(|e| e.to_string())?;
    Ok((h, v))
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

type Failure = Box<dyn std::error::Error>;

fn cases() -> Result<Vec<(String, Case)>, Failure> {
    let mut files = Vec::new();
    for entry in fs::read_dir(root().join("golden"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "json") {
            files.push(path);
        }
    }
    files.sort();
    let mut out = Vec::new();
    for p in files {
        let case = serde_json::from_str(&fs::read_to_string(&p)?)
            .map_err(|e| format!("{}: {e}", p.display()))?;
        let name = p
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        out.push((name, case));
    }
    Ok(out)
}

#[test]
fn every_golden_case_gives_the_expected_health_and_verdict() {
    let all = cases().unwrap();
    assert!(all.len() >= 15, "the golden set shrank to {}", all.len());
    for (file, case) in all {
        let ctx = format!("{file} ({})", case.name);
        match &case.expect {
            Expect::Refused { refused } => {
                let why = judge(&case).map(|(_, v)| v.to_string()).unwrap_err();
                assert!(why.contains(refused.as_str()), "refusal: {ctx}: {why}");
            }
            Expect::Judged {
                health,
                uncapped,
                coverage,
                certainty,
                capped,
                accept,
                failed_rules,
            } => {
                let (h, v) = judge(&case).unwrap_or_else(|e| panic!("{ctx}: {e}"));
                if certainty.is_some() {
                    assert_eq!(h.certainty, *certainty, "certainty: {ctx}");
                }
                assert_eq!(h.value, *health, "health: {ctx}");
                assert_eq!(h.uncapped, *uncapped, "uncapped: {ctx}");
                assert_eq!(h.coverage, *coverage, "coverage: {ctx}");
                assert_eq!(h.cap.is_some(), *capped, "capped: {ctx}");
                assert_eq!(v.accept, *accept, "accept: {ctx}: {v}");
                let failed: Vec<&str> = v.failed().map(|r| r.rule).collect();
                assert_eq!(failed, *failed_rules, "failed rules: {ctx}: {v}");
            }
        }
    }
}

#[test]
fn the_committed_schema_and_the_record_type_agree_on_every_golden_record() {
    let validators = [
        "schema/check-result-1.schema.json",
        "schema/check-result-2.schema.json",
    ]
    .map(|file| {
        let schema: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(root().join(file)).unwrap()).unwrap();
        jsonschema::validator_for(&schema).unwrap()
    });
    for (file, case) in cases().unwrap() {
        for r in &case.results {
            assert_eq!(
                validators.iter().any(|v| v.is_valid(r)),
                read(r).is_ok(),
                "{file}: the schema and the type disagree on {r}"
            );
        }
    }
}

/// A valid record without the `drop` keys, with the keys of the object `changes` merged over it.
fn with(changes: &serde_json::Value, drop: &[&str]) -> serde_json::Value {
    let base = serde_json::json!(
        {"subject": "r", "check": "c", "outcome": "fail", "weight": 50, "confidence": 100}
    );
    let kept = base
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| !drop.contains(&key.as_str()));
    let merged = kept.chain(changes.as_object().into_iter().flatten());
    serde_json::Value::Object(merged.map(|(k, v)| (k.clone(), v.clone())).collect())
}

#[test]
fn the_schema_and_the_record_type_accept_the_same_records() {
    use serde_json::json;
    let validator = jsonschema::validator_for(&check_result_schema()).unwrap();
    let check = |r: &serde_json::Value, accepted: bool| {
        assert_eq!(read(r).is_ok(), accepted, "type: {r}: {:?}", read(r).err());
        assert_eq!(validator.is_valid(r), accepted, "schema: {r}");
    };
    check(&with(&json!({}), &[]), true);
    // The legacy `severity` key stands in for `weight`, never beside it.
    check(&with(&json!({"severity": 50}), &["weight"]), true);
    check(&with(&json!({"severity": 101}), &["weight"]), false);
    check(&with(&json!({"severity": null}), &["weight"]), false);
    check(&with(&json!({"severity": 50}), &[]), false);
    check(&with(&json!({}), &["weight"]), false);
    check(&with(&json!({"weight": 101}), &[]), false);
    check(&with(&json!({"confidence": 101}), &[]), false);
    // `subject` and `check` hold more than white space.
    for key in ["subject", "check"] {
        let blanks = (0..=u32::from(char::MAX))
            .filter_map(char::from_u32)
            .filter(|c| c.is_whitespace())
            .map(String::from)
            .chain([String::new(), " \t\n".to_owned()]);
        for text in blanks {
            check(&with(&json!({ key: text }), &[]), false);
        }
        for text in ["a", " a ", "\u{200b}", "\u{feff}", "\u{180e}", "\n.\n"] {
            check(&with(&json!({ key: text }), &[]), true);
        }
    }
    // Suppressions.
    for (suppression, accepted) in [
        (json!(null), true),
        (json!({}), true),
        (json!({"who": "a", "why": "b", "state": "no-reason"}), true),
        (
            json!({"added": null, "until": null, "where": null, "state": null}),
            true,
        ),
        (json!({"added": "2028-02-29", "until": "2026-12-31"}), true),
        (json!({"added": "2026-02-30"}), false),
        (json!({"until": "2026-02-30"}), false),
        (json!({"until": "2027-02-29"}), false),
        (json!({"until": "2026-12-01\n"}), false),
        (json!({"until": "\u{662}026-12-01"}), false),
        (json!({"where": "file:s.json"}), true),
        (json!({"where": "file:\n"}), true),
        (json!({"where": "file:"}), false),
        (json!({"where": "elsewhere:x"}), false),
        (json!({"state": "maybe"}), false),
        (json!({"reason": "old name"}), false),
        (json!({"expires": "2026-12-31"}), false),
    ] {
        check(&with(&json!({ "suppression": suppression }), &[]), accepted);
    }
    // An enum is its name: the object form serde would also read is refused.
    check(&with(&json!({"outcome": {"fail": null}}), &[]), false);
    let part = json!({"kind": {"file": null}, "id": "a.rs"});
    check(&with(&json!({ "part": part }), &[]), false);
    let suppression = json!({"state": {"expired": null}});
    check(&with(&json!({ "suppression": suppression }), &[]), false);
}

/// The two intended differences (`golden/README.md`, "Where the schema and the type differ"). A change here changes
/// that section too.
#[test]
fn the_schema_and_the_record_type_differ_only_as_documented() {
    use serde_json::json;
    let validator = jsonschema::validator_for(&check_result_schema()).unwrap();
    // A number with a zero fraction is an integer to JSON Schema, not to the type.
    for key in ["weight", "confidence"] {
        let r = with(&json!({ key: 50.0 }), &[]);
        assert!(validator.is_valid(&r), "schema: {r}");
        assert!(read(&r).is_err(), "type: {r}");
        let r = with(&json!({ key: 50.5 }), &[]);
        assert!(!validator.is_valid(&r), "schema: {r}");
        assert!(read(&r).is_err(), "type: {r}");
    }
    // The type also reads a struct written as an array of its fields in order; the schema asks for an object.
    for r in [
        json!(["r", "c", null, "fail", 50, 100]),
        with(&json!({"part": ["file", "a.rs"]}), &[]),
        with(&json!({"suppression": ["ann", "why"]}), &[]),
    ] {
        assert!(!validator.is_valid(&r), "schema: {r}");
        assert!(read(&r).is_ok(), "type: {r}: {:?}", read(&r).err());
    }
}

#[test]
fn the_schema_date_pattern_agrees_with_the_calendar_check() {
    let validator = jsonschema::validator_for(&check_result_schema()).unwrap();
    // Every leap rule (4, 100, 400) shows within 0000-0400; the rest are today's neighbours and the far end.
    for year in (0..=400).chain([1900, 2000, 2026, 2027, 2028, 2100, 2400, 9999]) {
        for month in 0..=13 {
            for day in [0, 1, 27, 28, 29, 30, 31, 32] {
                let date = format!("{year:04}-{month:02}-{day:02}");
                let r = with(&serde_json::json!({"suppression": {"until": date}}), &[]);
                assert_eq!(validator.is_valid(&r), is_calendar_date(&date), "{date}");
            }
        }
    }
}

#[test]
fn the_schema_rejects_what_the_record_type_rejects() {
    let validator = jsonschema::validator_for(&check_result_schema()).unwrap();
    let ok = serde_json::json!({"subject": "r", "check": "c", "outcome": "pass", "weight": 50, "confidence": 100});
    assert!(validator.is_valid(&ok));
    for bad in [
        serde_json::json!({"subject": "r", "check": "c", "outcome": "pass", "weight": 101, "confidence": 100}),
        serde_json::json!({"subject": "r", "check": "c", "outcome": "maybe", "weight": 5, "confidence": 100}),
        serde_json::json!({"subject": "r", "check": "c", "outcome": "pass", "weight": 5}),
        serde_json::json!({"subject": "r", "check": "c", "outcome": "pass", "weight": 5, "confidence": 5, "polarity": "good"}),
    ] {
        assert!(!validator.is_valid(&bad), "{bad} should be invalid");
    }
}

#[test]
fn a_version_2_record_is_valid_by_its_own_schema_only() {
    use serde_json::json;
    let v1 = jsonschema::validator_for(&check_result_schema()).unwrap();
    let v2 = jsonschema::validator_for(&check_result_2_schema()).unwrap();
    let full = with(
        &json!({
            "schema": "check-result/2", "finding": "f", "location": "a.rs:3", "fix": "do it",
            "url": "https://example.com", "suppression": {"why": "w", "where": "flag:skip"}
        }),
        &[],
    );
    assert!(read(&full).is_ok(), "{:?}", read(&full).err());
    assert!(v2.is_valid(&full) && !v1.is_valid(&full));
    // Version 1 refuses each of them, in the type and in its schema: an older reader never drops one unseen.
    for changes in [
        json!({"finding": "f"}),
        json!({"location": "a.rs:3"}),
        json!({"fix": "do it"}),
        json!({"url": "https://example.com"}),
        json!({"suppression": {"where": "flag:skip"}}),
        json!({"suppression": {"why": "w", "location": "file:policy.toml"}}),
        json!({"schema": "check-result/1"}),
        json!({"schema": "check-result/3"}),
        json!({"schema": "check-result/2", "finding": " "}),
        json!({"schema": "check-result/2", "suppression": {"where": "flag:"}}),
        json!({"schema": "check-result/2", "other": 1}),
    ] {
        let r = with(&changes, &[]);
        assert!(read(&r).is_err(), "type: {r}");
        assert!(!v1.is_valid(&r) && !v2.is_valid(&r), "schema: {r}");
    }
}

#[test]
fn the_committed_schema_is_current() {
    for (file, schema) in [
        ("schema/check-result-1.schema.json", check_result_schema()),
        ("schema/check-result-2.schema.json", check_result_2_schema()),
        (
            "schema/verdict-report-1.schema.json",
            verdict_report_schema(),
        ),
        ("schema/diff-report-1.schema.json", diff_report_schema()),
    ] {
        let path = root().join(file);
        let mut want = serde_json::to_string_pretty(&schema).unwrap();
        want.push('\n');
        if std::env::var_os("UPDATE_SCHEMA").is_some() {
            fs::write(&path, &want).unwrap();
        }
        let have = fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(have, want, "{file} is stale: run `just q-schema`");
    }
}

/// One report case in `golden/report/`: the input and the whole expected `verdict-report/1`.
#[derive(Deserialize)]
struct ReportCase {
    name: String,
    /// A built-in name, or else `policy_text`.
    policy: Option<String>,
    policy_text: Option<String>,
    today: String,
    results: Vec<serde_json::Value>,
    report: serde_json::Value,
}

#[test]
fn every_report_case_gives_exactly_the_expected_report() {
    let validator = jsonschema::validator_for(&verdict_report_schema()).unwrap();
    let mut seen = 0;
    for entry in fs::read_dir(root().join("golden/report")).unwrap() {
        let path = entry.unwrap().path();
        let case: ReportCase = serde_json::from_str(&fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let ctx = format!("{} ({})", path.display(), case.name);
        let results: Vec<CheckResult> = case.results.iter().map(|r| read(r).unwrap()).collect();
        let policy = match (&case.policy, &case.policy_text) {
            (Some(name), None) => Policy::builtin(name),
            (None, Some(text)) => Policy::parse(text),
            _ => panic!("one of policy and policy_text: {ctx}"),
        }
        .unwrap();
        let got = serde_json::to_value(report(&results, &policy, &case.today).unwrap()).unwrap();
        assert_eq!(got, case.report, "{ctx}");
        assert!(validator.is_valid(&case.report), "schema: {ctx}");
        seen += 1;
    }
    assert!(seen >= 3, "the report cases shrank to {seen}");
}

#[test]
fn every_judged_golden_case_has_a_report_that_agrees_and_matches_the_schema() {
    let validator = jsonschema::validator_for(&verdict_report_schema()).unwrap();
    for (file, case) in cases().unwrap() {
        let Expect::Judged {
            accept,
            ref failed_rules,
            ..
        } = case.expect
        else {
            continue;
        };
        let results: Vec<CheckResult> = case.results.iter().map(|r| read(r).unwrap()).collect();
        let policy = policy_of(&case).unwrap();
        let r = report(&results, &policy, &case.today).unwrap();
        assert_eq!(r.exit_code() == 0, accept, "{file}");
        let failed: Vec<&str> = r.failed.iter().map(|f| f.rule).collect();
        assert_eq!(failed, *failed_rules, "{file}");
        for f in &r.failed {
            assert!(
                !f.records.is_empty()
                    || results.is_empty()
                    || (f.rule == "min_coverage" && r.coverage.is_none())
                    // A required checker or check that sent nothing has no record to show.
                    || (f.rule == "required_members" && f.detail.contains("; missing required: ")),
                "{file}: {} names no record",
                f.rule
            );
        }
        let value = serde_json::to_value(&r).unwrap();
        assert!(validator.is_valid(&value), "schema: {file}: {value}");
    }
}

/// One minimal-fix case in `golden/fix/`: the input and the positions of the records to fix, or null.
#[derive(Deserialize)]
struct FixCase {
    name: String,
    policy: Option<String>,
    policy_text: Option<String>,
    today: String,
    results: Vec<serde_json::Value>,
    fix: Option<Vec<usize>>,
}

#[test]
fn every_fix_case_gives_exactly_the_expected_records() {
    let mut seen = 0;
    for entry in fs::read_dir(root().join("golden/fix")).unwrap() {
        let path = entry.unwrap().path();
        let case: FixCase = serde_json::from_str(&fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let ctx = format!("{} ({})", path.display(), case.name);
        let results: Vec<CheckResult> = case.results.iter().map(|r| read(r).unwrap()).collect();
        let policy = match (&case.policy, &case.policy_text) {
            (Some(id), None) => Policy::builtin(id).unwrap(),
            (None, Some(text)) => Policy::parse(text).unwrap(),
            _ => panic!("{ctx}: a case has exactly one of policy and policy_text"),
        };
        let got = minimal_fix(&results, &policy, &case.today).unwrap();
        assert_eq!(got, case.fix, "{ctx}");
        seen += 1;
    }
    assert!(seen >= 4, "the fix cases shrank to {seen}");
}

/// One diff case in `golden/diff/`: the two runs and the whole expected `diff-report/1`.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DiffCase {
    name: String,
    policy: String,
    today: String,
    old: Vec<CheckResult>,
    new: Vec<CheckResult>,
    report: serde_json::Value,
}

#[test]
fn every_diff_case_gives_exactly_the_expected_report() {
    let validator = jsonschema::validator_for(&diff_report_schema()).unwrap();
    let mut seen = 0;
    for entry in fs::read_dir(root().join("golden/diff")).unwrap() {
        let path = entry.unwrap().path();
        let case: DiffCase = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let ctx = format!("{} ({})", path.display(), case.name);
        let policy = Policy::builtin(&case.policy).unwrap();
        let got = diff(&case.old, &case.new, &policy, &case.today).unwrap();
        assert_eq!(serde_json::to_value(got).unwrap(), case.report, "{ctx}");
        assert!(validator.is_valid(&case.report), "schema: {ctx}");
        seen += 1;
    }
    assert!(seen >= 3, "the diff cases shrank to {seen}");
}
