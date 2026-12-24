//! The `check-result/1` and `check-result/2` records: one result of one check on one subject.
//!
//! Version 2 is version 1 plus the optional `finding`, `location`, `fix` and `url`, and a `flag:<name>` kind of
//! `suppression.where`; it names itself with `"schema": "check-result/2"` (decision 0007). A record without `schema`
//! is version 1 and may hold none of them.
//!
//! Five fields carry the meaning (`outcome`, `weight`, `confidence`, `part`, `suppression`); the rest is identity.
//! Polarity is derived from the outcome and never stored, so a record cannot contradict itself.
//!
//! `weight` (0-100) is how much the check counts in health, pass or fail. It replaces the older name `severity`,
//! which read wrong on a good result; a stored `severity` is still read as an alias. A `severity` label exists only on
//! bad results ([`CheckResult::severity`]), derived from the weight.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bands::{Level, MAX_SCORE};
use crate::by_name::{self, Named};
use crate::date::{day_number, is_calendar_date};

/// The schema id written into every record set and schema file.
pub const SCHEMA_ID: &str = "check-result/1";

/// The schema id a version 2 record carries in its `schema` field.
pub const SCHEMA_ID_2: &str = "check-result/2";

/// What happened when the check ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// A required check ran and found no problem.
    Pass,
    /// An optional good practice was found (a fuzz target, signed releases).
    Good,
    /// A problem was found.
    Fail,
    /// A minor or advisory problem: worth fixing, not blocking.
    Warn,
    /// An observation with no judgment (a version, a count).
    Info,
    /// The check does not apply to this subject.
    #[serde(rename = "n-a")]
    NotApplicable,
    /// It ran but could not decide (no data, no network, no access).
    Unknown,
    /// The checker itself broke (crash, timeout).
    Error,
}

impl Named for Outcome {
    const EXPECTING: &'static str = "the name of an outcome";
}

/// Whether an outcome speaks for or against the subject; derived, never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Polarity {
    /// `pass` and `good`.
    Good,
    /// `fail` and `warn`.
    Bad,
    /// `info`, `n-a`, `unknown` and `error`.
    Neutral,
}

impl Outcome {
    /// The polarity of this outcome.
    #[must_use]
    pub const fn polarity(self) -> Polarity {
        match self {
            Self::Pass | Self::Good => Polarity::Good,
            Self::Fail | Self::Warn => Polarity::Bad,
            Self::Info | Self::NotApplicable | Self::Unknown | Self::Error => Polarity::Neutral,
        }
    }

    /// True for the outcomes that enter health: `pass`, `good`, `fail`, `warn`.
    #[must_use]
    pub const fn is_counted(self) -> bool {
        matches!(self, Self::Pass | Self::Good | Self::Fail | Self::Warn)
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pass => "pass",
            Self::Good => "good",
            Self::Fail => "fail",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::NotApplicable => "n-a",
            Self::Unknown => "unknown",
            Self::Error => "error",
        })
    }
}

/// The kind of piece of the subject a record is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PartKind {
    /// A workspace member or crate.
    Component,
    /// A package.
    Package,
    /// A directory.
    Directory,
    /// A service (compose, unit).
    Service,
    /// A dependency.
    Dependency,
    /// A file.
    File,
}

impl Named for PartKind {
    const EXPECTING: &'static str = "the name of a part.kind";
}

/// The piece of the subject a record is about.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// What kind of piece it is.
    #[serde(deserialize_with = "by_name::read")]
    pub kind: PartKind,
    /// Its id (a path, a package name with version).
    pub id: String,
    /// The id of the part that contains it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

/// Something besides white space, the same set `str::trim` removes: a text [`CheckResult::validate`] calls non-empty.
const NOT_BLANK_PATTERN: &str =
    r"[^\t\n\u000B\f\r \u0085\u00A0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000]";

/// A real calendar date as `YYYY-MM-DD`, month lengths and leap years included: what [`is_calendar_date`] accepts.
const DATE_PATTERN: &str = concat!(
    r"^([0-9]{4}-((0[13578]|1[02])-(0[1-9]|[12][0-9]|3[01])|(0[469]|11)-(0[1-9]|[12][0-9]|30)|02-(0[1-9]|1[0-9]|2[0-8]))",
    r"|([0-9]{2}(0[48]|[2468][048]|[13579][26])|(0[048]|[2468][048]|[13579][26])00)-02-29)$",
);

/// The longest a suppression holds: this many days after its `added` date.
pub const MAX_SUPPRESSION_DAYS: u16 = 90;

/// Where a suppression stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SuppressionState {
    /// It holds: the record does not count.
    Active,
    /// It does not hold on this day: past its end, not yet added, or without a usable `added` date.
    Expired,
    /// The tool that wrote the record says it matched nothing.
    Unused,
    /// It gives no reason.
    NoReason,
}

impl Named for SuppressionState {
    const EXPECTING: &'static str = "the name of a suppression.state";
}

/// A suppression on a record: a reasoned, expiring decision to look away (design section 12).
///
/// It holds from `added` to `until`, both inclusive, and never longer than [`MAX_SUPPRESSION_DAYS`] days after
/// `added`. One that does not hold does not hide anything: the record counts as its outcome.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Suppression {
    /// Who decided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
    /// The reason; without one the suppression never holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The day (`YYYY-MM-DD`) it was added; without it the suppression never holds, as the cap has no start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = DATE_PATTERN))]
    pub added: Option<String>,
    /// The last day (`YYYY-MM-DD`, inclusive) it holds; none means the cap alone ends it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = DATE_PATTERN))]
    pub until: Option<String>,
    /// The `where` key: `file:<path>`, `inline:<path:line>` or `baseline:<file>`.
    #[serde(default, rename = "where", skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = WHERE_PATTERN_2))]
    pub location: Option<String>,
    /// The state the writing tool saw. It can end a suppression, never revive one: [`Suppression::state`] decides.
    #[serde(
        default,
        deserialize_with = "by_name::read_optional",
        skip_serializing_if = "Option::is_none"
    )]
    pub state: Option<SuppressionState>,
}

const WHERE_PREFIXES: [&str; 3] = ["file:", "inline:", "baseline:"];

/// The kind of `suppression.where` that only version 2 has: a skip given to one run by a command flag.
const FLAG_PREFIX: &str = "flag:";

/// What `suppression.where` may be in version 1 and in version 2.
pub(crate) const WHERE_PATTERN_1: &str = r"^(file|inline|baseline):[\s\S]";
pub(crate) const WHERE_PATTERN_2: &str = r"^(file|inline|baseline|flag):[\s\S]";

impl Suppression {
    /// Where the suppression stands on `today` (`YYYY-MM-DD`). Anything that is not a calendar date, in `today`,
    /// `added` or `until`, means it does not hold (fail closed).
    #[must_use]
    pub fn state(&self, today: &str) -> SuppressionState {
        self.state_within(today, MAX_SUPPRESSION_DAYS)
    }

    /// [`Suppression::state`] when it may hold at most `days` days after `added` (never more than
    /// [`MAX_SUPPRESSION_DAYS`]), as a policy's `[score.suppression_days]` asks.
    #[must_use]
    pub fn state_within(&self, today: &str, days: u16) -> SuppressionState {
        if self.why.as_deref().is_none_or(|w| w.trim().is_empty()) {
            return SuppressionState::NoReason;
        }
        match self.state {
            Some(SuppressionState::Active) | None if self.in_window(today, days) => {
                SuppressionState::Active
            }
            Some(SuppressionState::Active) | None => SuppressionState::Expired,
            Some(ended) => ended,
        }
    }

    /// True when the suppression holds on `today`.
    #[must_use]
    pub fn is_active(&self, today: &str) -> bool {
        self.state(today) == SuppressionState::Active
    }

    /// True when `today` is between `added` and the earlier of `until` and the cap.
    fn in_window(&self, today: &str, days: u16) -> bool {
        let (Some(today), Some(added)) = (
            day_number(today),
            self.added.as_deref().and_then(day_number),
        ) else {
            return false;
        };
        let cap = added + i32::from(days.min(MAX_SUPPRESSION_DAYS));
        let last = match self.until.as_deref() {
            None => cap,
            Some(until) => match day_number(until) {
                Some(until) => until.min(cap),
                None => return false,
            },
        };
        (added..=last).contains(&today)
    }

    /// Refuse a date that is not a calendar date and a `where` of no kind the record's version knows.
    fn validate(&self, version_2: bool) -> Result<(), RecordError> {
        for (field, value) in [
            ("suppression.added", &self.added),
            ("suppression.until", &self.until),
        ] {
            if let Some(value) = value
                && !is_calendar_date(value)
            {
                return Err(RecordError::Date {
                    field,
                    value: value.clone(),
                });
            }
        }
        if let Some(place) = &self.location {
            let named = |p: &&str| place.strip_prefix(p).is_some_and(|rest| !rest.is_empty());
            if !(WHERE_PREFIXES.iter().any(named) || (version_2 && named(&FLAG_PREFIX))) {
                return Err(if version_2 {
                    RecordError::Where2(place.clone())
                } else {
                    RecordError::Where(place.clone())
                });
            }
        }
        Ok(())
    }
}

/// One result of one check on one subject (`check-result/1` or `check-result/2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(transform = add_severity_alias)]
pub struct CheckResult {
    /// The repo, scan or thing that was checked.
    #[schemars(regex(pattern = NOT_BLANK_PATTERN))]
    pub subject: String,
    /// The check id.
    #[schemars(regex(pattern = NOT_BLANK_PATTERN))]
    pub check: String,
    /// The tool and version that ran it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checker: Option<String>,
    /// What happened.
    #[serde(deserialize_with = "by_name::read")]
    pub outcome: Outcome,
    /// How much the check counts in health, 0-100 (the harm if it fails; a pass of weight 80 earns what a fail costs).
    /// Read from `severity` too, for one minor release.
    #[serde(alias = "severity")]
    #[schemars(range(min = 0, max = 100))]
    pub weight: u8,
    /// How sure the checker is of the outcome, 0-100.
    #[schemars(range(min = 0, max = 100))]
    pub confidence: u8,
    /// Why, in one line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// The piece of the subject it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Part>,
    /// A suppression, when the record was looked away from on purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suppression: Option<Suppression>,
    /// The record version: `check-result/2`, or absent for `check-result/1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^check-result/2$"))]
    pub schema: Option<String>,
    /// Which finding of the check this is (version 2): an id that stays when lines move, part of its identity in `diff`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = NOT_BLANK_PATTERN))]
    pub finding: Option<String>,
    /// Where in the part (version 2), such as `path:line`; not part of the identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// How to fix it (version 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    /// The page of the rule or of the finding (version 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Tell the schema about the legacy `severity` key, which serde reads as an alias of `weight`: exactly one of the two
/// (serde refuses both as a duplicate field).
fn add_severity_alias(schema: &mut schemars::Schema) {
    let object = schema.ensure_object();
    if let Some(properties) = object.get_mut("properties").and_then(Value::as_object_mut)
        && let Some(weight) = properties.get("weight")
    {
        let mut severity = weight.clone();
        if let Some(severity) = severity.as_object_mut() {
            severity.insert(
                "description".to_owned(),
                "The old name of `weight`, read for one minor release.".into(),
            );
        }
        properties.insert("severity".to_owned(), severity);
    }
    if let Some(required) = object.get_mut("required").and_then(Value::as_array_mut) {
        required.retain(|key| key != "weight");
    }
    object.insert(
        "oneOf".to_owned(),
        serde_json::json!([{"required": ["weight"]}, {"required": ["severity"]}]),
    );
}

/// Why a record is not valid.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    /// `weight` or `confidence` is above 100.
    #[error("{field} {value} is above {MAX_SCORE}")]
    OutOfRange {
        /// The field name.
        field: &'static str,
        /// The value found.
        value: u8,
    },
    /// A required text field is empty.
    #[error("{0} is empty")]
    Empty(&'static str),
    /// A suppression date is not a `YYYY-MM-DD` calendar date.
    #[error("{field} {value:?} is not a YYYY-MM-DD calendar date")]
    Date {
        /// The field name.
        field: &'static str,
        /// The value found.
        value: String,
    },
    /// `suppression.where` names no known source.
    #[error("suppression.where {0:?} is not file:<path>, inline:<path:line> or baseline:<file>")]
    Where(String),
    /// The same in a version 2 record.
    #[error(
        "suppression.where {0:?} is not file:<path>, inline:<path:line>, baseline:<file> or flag:<name>"
    )]
    Where2(String),
    /// `schema` names a version this reader does not know.
    #[error("schema {0:?} is not check-result/2 (a record without schema is check-result/1)")]
    Schema(String),
    /// A version 2 field in a record that does not say it is version 2.
    #[error("{0} is a check-result/2 field and the record has no \"schema\": \"check-result/2\"")]
    NeedsVersion2(&'static str),
}

impl CheckResult {
    /// Check the ranges, the required texts and the suppression.
    ///
    /// # Errors
    /// [`RecordError`] for a weight or confidence above 100, an empty `subject` or `check`, a suppression date that
    /// is not a `YYYY-MM-DD` calendar date, or an unknown `suppression.where`.
    pub fn validate(&self) -> Result<(), RecordError> {
        for (field, value) in [("weight", self.weight), ("confidence", self.confidence)] {
            if value > MAX_SCORE {
                return Err(RecordError::OutOfRange { field, value });
            }
        }
        if self.subject.trim().is_empty() {
            return Err(RecordError::Empty("subject"));
        }
        if self.check.trim().is_empty() {
            return Err(RecordError::Empty("check"));
        }
        let version_2 = match self.schema.as_deref() {
            None => false,
            Some(SCHEMA_ID_2) => true,
            Some(other) => return Err(RecordError::Schema(other.to_owned())),
        };
        if !version_2 {
            for (field, value) in [
                ("finding", &self.finding),
                ("location", &self.location),
                ("fix", &self.fix),
                ("url", &self.url),
            ] {
                if value.is_some() {
                    return Err(RecordError::NeedsVersion2(field));
                }
            }
        }
        if self.finding.as_deref().is_some_and(|f| f.trim().is_empty()) {
            return Err(RecordError::Empty("finding"));
        }
        self.suppression
            .as_ref()
            .map_or(Ok(()), |s| s.validate(version_2))
    }

    /// The severity label of a bad result (`fail`, `warn`), derived from the weight; none on any other outcome, so no
    /// export can put a severity on a pass or a good result.
    #[must_use]
    pub fn severity(&self) -> Option<Level> {
        (self.outcome.polarity() == Polarity::Bad)
            .then(|| Level::from_score(self.weight).ok())
            .flatten()
    }

    /// True when a suppression on the record holds on `today`.
    #[must_use]
    pub fn is_suppressed(&self, today: &str) -> bool {
        self.suppression
            .as_ref()
            .is_some_and(|s| s.is_active(today))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(outcome: Outcome, weight: u8) -> CheckResult {
        CheckResult {
            schema: None,
            subject: "repo".into(),
            check: "c".into(),
            finding: None,
            location: None,
            fix: None,
            url: None,
            checker: None,
            outcome,
            weight,
            confidence: 100,
            evidence: None,
            part: None,
            suppression: None,
        }
    }

    #[test]
    fn polarity_follows_the_outcome() {
        assert_eq!(Outcome::Pass.polarity(), Polarity::Good);
        assert_eq!(Outcome::Good.polarity(), Polarity::Good);
        assert_eq!(Outcome::Fail.polarity(), Polarity::Bad);
        assert_eq!(Outcome::Warn.polarity(), Polarity::Bad);
        for o in [
            Outcome::Info,
            Outcome::NotApplicable,
            Outcome::Unknown,
            Outcome::Error,
        ] {
            assert_eq!(o.polarity(), Polarity::Neutral);
        }
    }

    #[test]
    fn a_severity_label_exists_on_bad_results_only() {
        assert_eq!(record(Outcome::Fail, 95).severity(), Some(Level::Critical));
        assert_eq!(record(Outcome::Warn, 30).severity(), Some(Level::Low));
        for o in [
            Outcome::Pass,
            Outcome::Good,
            Outcome::Info,
            Outcome::Unknown,
        ] {
            assert_eq!(record(o, 90).severity(), None, "{o}");
        }
    }

    #[test]
    fn a_stored_severity_is_read_as_weight_and_never_written() {
        let old = r#"{"subject":"r","check":"c","outcome":"fail","severity":80,"confidence":90}"#;
        let r: CheckResult = serde_json::from_str(old).unwrap();
        assert_eq!(r.weight, 80);
        let out = serde_json::to_string(&r).unwrap();
        assert!(out.contains(r#""weight":80"#));
        assert!(!out.contains("severity"));
    }

    #[test]
    fn outcome_names_are_kebab_case_and_n_a_is_spelled_so() {
        assert_eq!(
            serde_json::to_string(&Outcome::NotApplicable).unwrap(),
            r#""n-a""#
        );
        assert_eq!(serde_json::to_string(&Outcome::Pass).unwrap(), r#""pass""#);
    }

    #[test]
    fn validate_refuses_out_of_range_and_empty_texts() {
        let mut r = record(Outcome::Pass, 101);
        assert_eq!(
            r.validate(),
            Err(RecordError::OutOfRange {
                field: "weight",
                value: 101
            })
        );
        r.weight = 50;
        r.confidence = 200;
        assert!(matches!(
            r.validate(),
            Err(RecordError::OutOfRange {
                field: "confidence",
                ..
            })
        ));
        r.confidence = 50;
        r.check = " ".into();
        assert_eq!(r.validate(), Err(RecordError::Empty("check")));
    }

    fn sup(why: &str, added: Option<&str>, until: Option<&str>) -> Suppression {
        Suppression {
            why: Some(why.into()),
            added: added.map(Into::into),
            until: until.map(Into::into),
            ..Suppression::default()
        }
    }

    #[test]
    fn a_suppression_holds_from_added_to_until_inclusive() {
        let s = sup("false positive", Some("2026-12-01"), Some("2026-12-06"));
        assert!(!s.is_active("2026-11-30"), "before it was added");
        assert!(s.is_active("2026-12-01"));
        assert!(s.is_active("2026-12-06"));
        assert!(!s.is_active("2026-12-07"));
        assert_eq!(s.state("2026-12-06"), SuppressionState::Active);
        assert_eq!(s.state("2026-12-07"), SuppressionState::Expired);
    }

    #[test]
    fn a_suppression_never_holds_longer_than_ninety_days() {
        // 2026-12-01 plus 90 days is 2027-03-01.
        for until in [None, Some("2027-03-01"), Some("2030-01-01")] {
            let s = sup("r", Some("2026-12-01"), until);
            assert!(s.is_active("2027-03-01"), "{until:?}");
            assert!(!s.is_active("2027-03-02"), "{until:?}");
        }
        // Over a leap day: 2027-12-31 plus 90 days is 2028-03-30.
        let s = sup("r", Some("2027-12-31"), None);
        assert!(s.is_active("2028-03-30"));
        assert!(!s.is_active("2028-03-31"));
    }

    #[test]
    fn a_suppression_without_an_added_date_never_holds() {
        for until in [None, Some("2026-12-31")] {
            let s = sup("r", None, until);
            assert!(!s.is_active("2026-12-06"), "{until:?}");
            assert_eq!(s.state("2026-12-06"), SuppressionState::Expired);
        }
    }

    #[test]
    fn a_suppression_without_a_reason_never_holds() {
        for why in [None, Some(""), Some("  ")] {
            let s = Suppression {
                why: why.map(Into::into),
                added: Some("2026-12-01".into()),
                ..Suppression::default()
            };
            assert!(!s.is_active("2026-12-06"), "{why:?}");
            assert_eq!(s.state("2026-12-06"), SuppressionState::NoReason);
        }
    }

    #[test]
    fn a_stored_state_can_end_a_suppression_but_never_revive_one() {
        let mut s = sup("r", Some("2026-12-01"), Some("2026-12-31"));
        for state in [
            SuppressionState::Expired,
            SuppressionState::Unused,
            SuppressionState::NoReason,
        ] {
            s.state = Some(state);
            assert!(!s.is_active("2026-12-06"), "{state:?}");
            assert_eq!(s.state("2026-12-06"), state);
        }
        s.state = Some(SuppressionState::Active);
        assert!(s.is_active("2026-12-06"));
        assert!(
            !s.is_active("2027-01-01"),
            "the dates decide, not the claim"
        );
    }

    #[test]
    fn a_suppression_with_a_malformed_date_never_holds() {
        for date in ["never", "2026-9-30", "2026-13-01", "9999-99-99", ""] {
            assert!(!sup("r", Some("2026-12-01"), Some(date)).is_active("2026-12-06"));
            assert!(!sup("r", Some(date), Some("2026-12-31")).is_active("2026-12-06"));
        }
        for today in ["", "today", "2026-9-30"] {
            assert!(
                !sup("r", Some("2026-09-01"), None).is_active(today),
                "{today:?}"
            );
        }
    }

    #[test]
    fn version_2_fields_and_the_flag_skip_need_the_version_named() {
        let mut r = record(Outcome::Fail, 50);
        r.finding = Some("a".into());
        assert_eq!(r.validate(), Err(RecordError::NeedsVersion2("finding")));
        r.schema = Some(SCHEMA_ID_2.into());
        assert_eq!(r.validate(), Ok(()));
        let mut s = sup("r", Some("2026-12-01"), None);
        s.location = Some("flag:skip-c".into());
        r.suppression = Some(s);
        assert_eq!(r.validate(), Ok(()));
        r.finding = None;
        r.schema = None;
        assert_eq!(r.validate(), Err(RecordError::Where("flag:skip-c".into())));
        r.schema = Some("check-result/1".into());
        assert_eq!(
            r.validate(),
            Err(RecordError::Schema("check-result/1".into()))
        );
    }

    #[test]
    fn the_design_field_names_are_read() {
        let json = r#"{"who":"ann","why":"fp","added":"2026-12-01","until":"2027-01-01",
            "where":"inline:src/a.rs:3","state":"active"}"#;
        let s: Suppression = serde_json::from_str(json).unwrap();
        assert_eq!(s.who.as_deref(), Some("ann"));
        assert_eq!(s.location.as_deref(), Some("inline:src/a.rs:3"));
        assert_eq!(s.state, Some(SuppressionState::Active));
        let out = serde_json::to_value(&s).unwrap();
        assert_eq!(out["where"], "inline:src/a.rs:3");
        let old = serde_json::from_str::<Suppression>(r#"{"reason":"fp"}"#).unwrap_err();
        assert!(old.to_string().contains("reason"), "{old}");
    }

    #[test]
    fn validate_refuses_a_suppression_date_that_is_not_a_calendar_date() {
        let mut r = record(Outcome::Fail, 50);
        for date in ["never", "2026-9-30", "2026-02-30", ""] {
            for (field, added, until) in [
                ("suppression.added", Some(date), None),
                ("suppression.until", None, Some(date)),
            ] {
                r.suppression = Some(sup("r", added, until));
                assert_eq!(
                    r.validate().map_err(|e| e.to_string()),
                    Err(format!(
                        "{field} {date:?} is not a YYYY-MM-DD calendar date"
                    ))
                );
            }
        }
        r.suppression = Some(sup("r", Some("2028-02-29"), None));
        assert_eq!(r.validate(), Ok(()));
    }

    #[test]
    fn validate_refuses_a_where_that_names_no_known_source() {
        let mut r = record(Outcome::Fail, 50);
        let mut s = sup("r", Some("2026-12-01"), None);
        for place in ["", "file:", "src/a.rs", "memo:x"] {
            s.location = Some(place.into());
            r.suppression = Some(s.clone());
            assert_eq!(
                r.validate(),
                Err(RecordError::Where(place.into())),
                "{place:?}"
            );
        }
        for place in ["file:suppressions.json", "inline:a.rs:3", "baseline:b.json"] {
            s.location = Some(place.into());
            r.suppression = Some(s.clone());
            assert_eq!(r.validate(), Ok(()), "{place}");
        }
    }
}
