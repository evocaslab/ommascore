//! The machine-readable verdict, `verdict-report/1`: the verdict, the policy, health, coverage and, for every rule
//! that did not hold, the records behind it. It is what `ommascore verdict --json` prints.

use schemars::JsonSchema;
use serde::Serialize;

use crate::health::{
    AreaHealth, CapApplied, MixedSubjects, PartHealth, ReplacedWeight, by_area, weakest_area,
};
use crate::record::CheckResult;
use crate::verdict::{Policy, PolicyRef, RuleResult, records_behind, verdict};

/// The schema id written into every report and into `schema/verdict-report-1.schema.json`.
pub const REPORT_SCHEMA_ID: &str = "verdict-report/1";

/// Accept or reject. "Undecidable" has no report: the input was refused (exit 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Decision {
    /// Every rule of the policy holds.
    Accept,
    /// At least one rule does not hold.
    Reject,
}

/// A rule that did not hold, with the records to look at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FailedRule {
    /// The rule name as in the policy file.
    pub rule: &'static str,
    /// The numbers behind it, for a person.
    pub detail: String,
    /// The records that count against the rule, in input order. `unknown_health` names every record, as none counted.
    /// Empty when the rule fails for want of records: none at all, or (`min_coverage`) none that could be weighed.
    pub records: Vec<CheckResult>,
}

/// One verdict as data (`verdict-report/1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Report {
    /// Always `verdict-report/1`.
    #[schemars(extend("const" = REPORT_SCHEMA_ID))]
    pub schema: &'static str,
    /// Accept or reject.
    pub verdict: Decision,
    /// The subject of the records; none when there were no records.
    pub subject: Option<String>,
    /// The day (`YYYY-MM-DD`) the suppressions were judged on.
    pub today: String,
    /// The policy that judged.
    pub policy: PolicyRef,
    /// Health 0-100 after the cap; none means unknown, never green.
    pub health: Option<u8>,
    /// Health before the cap.
    pub health_uncapped: Option<u8>,
    /// The share (percent) of the weight that was really checked; none when there was nothing to weigh.
    pub coverage: Option<u8>,
    /// Coverage is under 50 %.
    pub partial: bool,
    /// The weighted mean `confidence` of the counted records; none when no record was counted.
    // Optional in the schema only, so a report of 0.3.0 still validates; always written.
    #[schemars(skip_serializing_if = "Option::is_none")]
    pub certainty: Option<u8>,
    /// The cap, when it lowered health.
    pub cap: Option<CapApplied>,
    /// How many records an active suppression leaves out of health and coverage.
    // Optional in the schema only, so a report of 0.3.0 still validates; always written.
    #[schemars(skip_serializing_if = "Option::is_none")]
    pub suppressed_count: usize,
    /// The share (percent, 0-100) of the weight of all records that is suppressed now; 0 when there is no weight.
    // Optional in the schema only, so a report of 0.3.0 still validates; always written.
    #[schemars(skip_serializing_if = "Option::is_none")]
    pub suppressed_weight_share: u8,
    /// Whether the policy lists anything that must run (`required_checkers` or `required_checks`). False means a check
    /// that never ran leaves no trace in this verdict.
    // Optional in the schema only, so a report of 0.4.0 still validates; always written.
    #[schemars(skip_serializing_if = "Option::is_none")]
    pub required_listed: bool,
    /// The weights the policy put in place of the producer's; left out when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replaced_weights: Vec<ReplacedWeight>,
    /// Every rule of the policy, in policy order.
    pub rules: Vec<RuleResult>,
    /// The rules that did not hold, with their records; empty on accept.
    pub failed: Vec<FailedRule>,
    /// Health of each area, the records given no area among them; present only when the policy has `[areas]`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<AreaHealth>,
    /// The named area held worst; present only when some named area has something to weigh.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weakest_area: Option<String>,
    /// Health of each part; present only when asked for (`--by part`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<PartHealth>>,
}

impl Report {
    /// `0` for accept, `1` for reject.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self.verdict {
            Decision::Accept => 0,
            Decision::Reject => 1,
        }
    }
}

/// [`verdict()`] as a [`Report`].
///
/// # Errors
/// [`MixedSubjects`] when the records name more than one subject: there is no verdict.
pub fn report(
    results: &[CheckResult],
    policy: &Policy,
    today: &str,
) -> Result<Report, MixedSubjects> {
    let v = verdict(results, policy, today)?;
    let failed = v
        .failed()
        .map(|r| FailedRule {
            rule: r.rule,
            detail: r.detail.clone(),
            records: records_behind(r.rule, results, policy, today)
                .into_iter()
                .cloned()
                .collect(),
        })
        .collect();
    let areas = by_area(results, &policy.areas, &policy.score, today)?;
    let weakest = weakest_area(&areas).and_then(|a| a.area.clone());
    Ok(Report {
        schema: REPORT_SCHEMA_ID,
        verdict: if v.accept {
            Decision::Accept
        } else {
            Decision::Reject
        },
        subject: results.first().map(|r| r.subject.clone()),
        today: today.to_owned(),
        policy: v.policy,
        health: v.health.value,
        health_uncapped: v.health.uncapped,
        coverage: v.health.coverage,
        partial: v.health.partial,
        certainty: v.health.certainty,
        cap: v.health.cap,
        suppressed_count: v.health.suppressed_count,
        suppressed_weight_share: v.health.suppressed_weight_share,
        required_listed: v.required_listed,
        replaced_weights: policy.score.replaced_weights(results),
        rules: v.rules,
        failed,
        areas,
        weakest_area: weakest,
        parts: None,
    })
}
