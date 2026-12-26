//! The example inputs in `examples/` give the numbers their README states.

use std::fs;
use std::path::Path;

use ommascore_core::{CheckResult, Policy, aggregate, verdict};

type Failure = Box<dyn std::error::Error>;

/// Health, uncapped health, coverage and the failed rules of one example file under the default policy.
type Score = (Option<u8>, Option<u8>, Option<u8>, Vec<&'static str>);

fn score(file: &str) -> Result<Score, Failure> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/selection-quality");
    let records = fs::read_to_string(dir.join(file))?
        .lines()
        .map(|line| {
            let record: CheckResult = serde_json::from_str(line)?;
            record.validate()?;
            Ok(record)
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let policy = Policy::strict();
    let today = "2026-12-22";
    let h = aggregate(&records, &policy.score, today)?;
    let v = verdict(&records, &policy, today)?;
    let failed = v.failed().map(|r| r.rule).collect();
    Ok((h.value, h.uncapped, h.coverage, failed))
}

#[test]
fn audited_skips_without_a_miss_are_accepted() {
    assert_eq!(
        score("clean-week.jsonl").unwrap(),
        (Some(100), Some(100), Some(100), vec![])
    );
}

#[test]
fn a_confirmed_miss_lowers_the_score() {
    assert_eq!(
        score("missed-week.jsonl").unwrap(),
        (
            Some(49),
            Some(80),
            Some(100),
            vec!["no_fail_at", "min_health", "min_checker_health"]
        )
    );
}

#[test]
fn an_unaudited_skip_is_not_counted_as_a_pass() {
    assert_eq!(
        score("unaudited-week.jsonl").unwrap(),
        (Some(100), Some(100), Some(60), vec!["min_coverage"])
    );
}
