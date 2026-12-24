//! `ommascore-core`: the `OmmaScore` standard as code. Pure domain, no IO, no clock: `today` comes in as an argument.
//!
//! - [`record`]: the `check-result/1` and `check-result/2` records (`outcome`, `weight`, `confidence`, `part`,
//!   `suppression`) and their JSON Schemas ([`check_result_schema`], [`check_result_2_schema`]).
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
    AreaHealth, Areas, Health, MixedSubjects, PartHealth, ReplacedWeight, ScoreParams,
    SuppressionDays, Weights, aggregate, by_area, by_part, by_subject, weakest_area,
};
pub use record::{
    CheckResult, MAX_SUPPRESSION_DAYS, Outcome, Part, PartKind, Polarity, SCHEMA_ID, SCHEMA_ID_2,
    Suppression, SuppressionState,
};
pub use report::{Decision, FailedRule, REPORT_SCHEMA_ID, Report, report};
pub use verdict::{Policy, PolicyChange, Verdict, verdict};

/// The fields a `check-result/2` record may hold and a `check-result/1` record may not.
const VERSION_2_FIELDS: [&str; 5] = ["schema", "finding", "location", "fix", "url"];

/// The schema of the record type, which knows both versions.
fn record_type_schema() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(CheckResult)).unwrap_or(serde_json::Value::Null)
}

/// The JSON Schema of one `check-result/1` record, as committed in `schema/check-result-1.schema.json`.
#[must_use]
pub fn check_result_schema() -> serde_json::Value {
    let mut schema = record_type_schema();
    if let Some(properties) = schema["properties"].as_object_mut() {
        for field in VERSION_2_FIELDS {
            properties.remove(field);
        }
    }
    schema["description"] = "One result of one check on one subject (`check-result/1`).".into();
    schema["$defs"]["Suppression"]["properties"]["where"]["pattern"] =
        record::WHERE_PATTERN_1.into();
    schema
}

/// The JSON Schema of one `check-result/2` record, as committed in `schema/check-result-2.schema.json`.
#[must_use]
pub fn check_result_2_schema() -> serde_json::Value {
    let mut schema = record_type_schema();
    schema["description"] = "One result of one check on one subject (`check-result/2`).".into();
    schema["properties"]["schema"] = serde_json::json!({
        "const": SCHEMA_ID_2,
        "description": "The record version, which a version 2 record names.",
        "type": "string",
    });
    if let Some(required) = schema["required"].as_array_mut() {
        required.insert(0, "schema".into());
    }
    schema["$defs"]["Suppression"]["properties"]["where"]["description"] =
        "The `where` key: `file:<path>`, `inline:<path:line>`, `baseline:<file>` or `flag:<name>`."
            .into();
    schema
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
