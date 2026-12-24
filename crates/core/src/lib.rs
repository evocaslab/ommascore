//! `ommascore-core`: the `OmmaScore` standard as code. Pure domain, no IO, no clock: `today` comes in as an argument.
//!
//! - [`record`]: the `check-result/1` record (`outcome`, `weight`, `confidence`, `part`, `suppression`) and its JSON
//!   Schema ([`check_result_schema`]).
//! - [`health`]: `aggregate()`, health 0-100 with coverage and the `critical-cap` rule.
//! - [`mod@verdict`]: `verdict()`, accept or reject from a named, versioned policy (`strict@2`, `strict@1`, `standard@1`).
//! - [`mod@report`]: `report()`, the same verdict as data (`verdict-report/1`) with the records behind each failed rule.
//! - [`fix`]: `minimal_fix()`, the records to fix so that a rejected set accepts.
//! - [`render`]: a report as an explanation, a Markdown summary, a badge value or a SARIF log.
//! - [`mod@diff`]: `diff()`, what changed between two runs (`diff-report/1`), rejecting only what is new or unchecked.
//! - [`bands`]: the level of a 0-100 score (critical 90-100 ... info 0), the alias table for foreign labels.
//! - [`date`]: the strict `YYYY-MM-DD` check for `today` and suppression dates.
//!
//! The golden cases in `golden/` at the repo root are the contract every implementation must reproduce: this crate and
//! the Python binding in `bindings/python/` today; Vue bindings are planned.

pub mod bands;
mod by_name;
pub mod date;
pub mod diff;
pub mod fix;
pub mod health;
pub mod record;
pub mod render;
pub mod report;
pub mod rules;
pub mod verdict;

pub use date::is_calendar_date;
pub use diff::{Change, DIFF_SCHEMA_ID, Diff, DiffError, diff};
pub use fix::minimal_fix;
pub use health::{
    Health, MixedSubjects, PartHealth, ReplacedWeight, ScoreParams, SuppressionDays, Weights,
    aggregate, by_part, by_subject,
};
pub use record::{
    CheckResult, MAX_SUPPRESSION_DAYS, Outcome, Part, PartKind, Polarity, SCHEMA_ID, Suppression,
    SuppressionState,
};
pub use report::{Decision, FailedRule, REPORT_SCHEMA_ID, Report, report};
pub use verdict::{Policy, PolicyChange, Verdict, verdict};

/// The JSON Schema of one `check-result/1` record, as committed in `schema/check-result-1.schema.json`.
#[must_use]
pub fn check_result_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(CheckResult)).unwrap_or(serde_json::Value::Null)
}

/// The JSON Schema of a `verdict-report/1`, as committed in `schema/verdict-report-1.schema.json`.
#[must_use]
pub fn verdict_report_schema() -> serde_json::Value {
    let generator = schemars::generate::SchemaSettings::default()
        .for_serialize()
        .into_generator();
    serde_json::to_value(generator.into_root_schema_for::<Report>())
        .unwrap_or(serde_json::Value::Null)
}

/// The JSON Schema of a `diff-report/1`, as committed in `schema/diff-report-1.schema.json`.
#[must_use]
pub fn diff_report_schema() -> serde_json::Value {
    let generator = schemars::generate::SchemaSettings::default()
        .for_serialize()
        .into_generator();
    serde_json::to_value(generator.into_root_schema_for::<Diff>())
        .unwrap_or(serde_json::Value::Null)
}
