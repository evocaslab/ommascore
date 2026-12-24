//! Health: one 0-100 number per subject, "how well is this held", from a set of `check-result/1` records.
//!
//! ```text
//! w      = max(weight, 1) * confidence / 100        (confidence 100 when confidence_weighting is off)
//! credit = 1 for pass and good, warn_credit for warn, 0 for fail
//! health = round(100 * sum(w * credit) / sum(w))     over pass, good, fail, warn
//! ```
//!
//! The arithmetic is integer (weights scaled by 100, credit in thousandths, round half up), so a golden file means the
//! same on every machine. `info` and `n-a` count nowhere. `unknown` and `error` lower coverage and never raise
//! health. A record with an active suppression is left out; an expired or reasonless one counts as its outcome.
//! One critical fail caps health (the `critical-cap` rule) so many small passes cannot hide it.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::diff::without_version;
use crate::record::{CheckResult, MAX_SUPPRESSION_DAYS, Outcome, PartKind, SuppressionState};

/// How health is computed: the `[score]` table of a policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreParams {
    /// The credit of a `warn`, 0.0 to 1.0 (default policy value 0.5).
    pub warn_credit: f64,
    /// Whether confidence scales the weight; the output names the setting.
    pub confidence_weighting: bool,
    /// The cap rule, or none to switch it off.
    #[serde(default)]
    pub critical_cap: Option<CriticalCap>,
    /// Shorter suppression lifetimes by severity; a level left out keeps the 90 days of the standard.
    #[serde(default)]
    pub suppression_days: SuppressionDays,
    /// Weights that replace the producer's, so the consumer decides what matters.
    #[serde(default)]
    pub weights: Weights,
}

/// `[score.weights]`: by check id, or by checker (compared without a trailing version). A check entry wins.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weights {
    /// Check id to weight, 0 to 100.
    #[serde(default)]
    pub checks: BTreeMap<String, u8>,
    /// Checker name to weight, 0 to 100.
    #[serde(default)]
    pub checkers: BTreeMap<String, u8>,
}

impl Weights {
    /// No weight is replaced.
    pub const NONE: Self = Self {
        checks: BTreeMap::new(),
        checkers: BTreeMap::new(),
    };

    /// True when the table replaces nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty() && self.checkers.is_empty()
    }

    fn of(&self, r: &CheckResult) -> Option<u8> {
        if let Some(weight) = self.checks.get(&r.check) {
            return Some(*weight);
        }
        let checker = without_version(r.checker.as_deref()?);
        self.checkers
            .iter()
            .find(|(name, _)| without_version(name) == checker)
            .map(|(_, weight)| *weight)
    }
}

/// A weight the policy put in place of the producer's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ReplacedWeight {
    /// The record's check.
    pub check: String,
    /// The record's checker, when it names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checker: Option<String>,
    /// The producer's weight.
    pub from: u8,
    /// The policy's weight.
    pub to: u8,
}

/// The longest a suppression holds, in days after `added`, by the severity band of the record's `weight`
/// (`[score.suppression_days]`). It can only shorten the 90 days of the standard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuppressionDays {
    /// Weight 90 to 100.
    #[serde(default)]
    pub critical: Option<u8>,
    /// Weight 70 to 89.
    #[serde(default)]
    pub high: Option<u8>,
    /// Weight 40 to 69.
    #[serde(default)]
    pub medium: Option<u8>,
    /// Weight 1 to 39.
    #[serde(default)]
    pub low: Option<u8>,
    /// Weight 0.
    #[serde(default)]
    pub info: Option<u8>,
}

impl SuppressionDays {
    /// No level is shortened.
    pub const NONE: Self = Self {
        critical: None,
        high: None,
        medium: None,
        low: None,
        info: None,
    };

    /// The levels as written.
    #[must_use]
    pub const fn levels(&self) -> [Option<u8>; 5] {
        [self.critical, self.high, self.medium, self.low, self.info]
    }

    /// The most days a suppression on a record of this weight holds.
    #[must_use]
    pub fn for_weight(&self, weight: u8) -> u16 {
        let days = match weight {
            90.. => self.critical,
            70..=89 => self.high,
            40..=69 => self.medium,
            1..=39 => self.low,
            0 => self.info,
        };
        days.map_or(MAX_SUPPRESSION_DAYS, u16::from)
    }
}

/// One fail at or above these bounds caps health at `health_max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CriticalCap {
    /// The highest health while the cap applies.
    pub health_max: u8,
    /// The lowest weight of a fail that triggers the cap.
    pub min_severity: u8,
    /// The lowest confidence of a fail that triggers the cap.
    pub min_confidence: u8,
}

/// The cap, when it lowered the number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CapApplied {
    /// The rule that capped health.
    pub rule: &'static str,
    /// How many fails met the cap bounds.
    pub fails: usize,
    /// The cap value.
    pub health_max: u8,
}

/// The aggregate of one set of records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Health {
    /// Health 0-100 after the cap; none when no result was counted ("unknown", never green).
    pub value: Option<u8>,
    /// Health before the cap.
    pub uncapped: Option<u8>,
    /// The share (percent) of the weight that was really checked; none when there was nothing to weigh.
    pub coverage: Option<u8>,
    /// Coverage is under 50 %: the number shows, marked "partial".
    pub partial: bool,
    /// The weighted mean `confidence` of the counted records, 0-100; none when no record was counted. It reads
    /// `confidence` whether or not `confidence_weighting` is on.
    pub certainty: Option<u8>,
    /// The cap, when it applied.
    pub cap: Option<CapApplied>,
    /// How many records entered health.
    pub counted: usize,
    /// How many records an active suppression leaves out of health and coverage.
    pub suppressed_count: usize,
    /// The share (percent, 0-100, half up) of the weight of all records, suppressed or not, that is suppressed now;
    /// 0 when there is no weight at all. The counter-metric to health: suppressing findings raises health, this shows it.
    pub suppressed_weight_share: u8,
}

const COVERAGE_PARTIAL_BELOW: u8 = 50;

impl ScoreParams {
    /// The credit of a `warn` in thousandths, clamped to 0..=1000.
    #[must_use]
    pub fn warn_credit_permille(&self) -> u64 {
        let clamped = if self.warn_credit.is_finite() {
            self.warn_credit.clamp(0.0, 1.0)
        } else {
            0.0
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=1000 just above"
        )]
        let permille = (clamped * 1000.0).round() as u64;
        permille
    }

    /// The weight `r` is judged with: the policy's when `[score.weights]` names it, else the producer's.
    #[must_use]
    pub fn weight_of(&self, r: &CheckResult) -> u8 {
        self.weights.of(r).unwrap_or(r.weight)
    }

    /// `r` with the weight it is judged with.
    fn weighed<'a>(&self, r: &'a CheckResult) -> Cow<'a, CheckResult> {
        let weight = self.weight_of(r);
        if weight == r.weight {
            return Cow::Borrowed(r);
        }
        let mut own = r.clone();
        own.weight = weight;
        Cow::Owned(own)
    }

    /// The weights of `results` that the policy changed, each once, in input order.
    #[must_use]
    pub fn replaced_weights(&self, results: &[CheckResult]) -> Vec<ReplacedWeight> {
        let mut replaced: Vec<ReplacedWeight> = Vec::new();
        for r in results {
            let to = self.weight_of(r);
            let entry = ReplacedWeight {
                check: r.check.clone(),
                checker: r.checker.clone(),
                from: r.weight,
                to,
            };
            if to != r.weight && !replaced.contains(&entry) {
                replaced.push(entry);
            }
        }
        replaced
    }

    /// True when a suppression on `r` holds on `today` under these settings: what leaves a record out of health.
    #[must_use]
    pub fn suppresses(&self, r: &CheckResult, today: &str) -> bool {
        r.suppression.as_ref().is_some_and(|s| {
            s.state_within(today, self.suppression_days.for_weight(self.weight_of(r)))
                == SuppressionState::Active
        })
    }
}

/// `[areas]` of a policy: which area (security, tests, style) a record belongs to, by check id or by checker
/// (compared without a trailing version). A check entry wins. It changes no number of the whole set and no verdict.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Areas {
    /// Check id to area name.
    #[serde(default)]
    pub checks: BTreeMap<String, String>,
    /// Checker name to area name.
    #[serde(default)]
    pub checkers: BTreeMap<String, String>,
}

impl Areas {
    /// True when the table names no area.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.checks.is_empty() && self.checkers.is_empty()
    }

    /// The area of `r`; none when the table names neither its check nor its checker. Nothing is guessed.
    #[must_use]
    pub fn of(&self, r: &CheckResult) -> Option<&str> {
        if let Some(area) = self.checks.get(&r.check) {
            return Some(area);
        }
        let checker = without_version(r.checker.as_deref()?);
        self.checkers
            .iter()
            .find(|(name, _)| without_version(name) == checker)
            .map(|(_, area)| area.as_str())
    }
}

/// The health of one area of a subject; `area` is none for the records given no area.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AreaHealth {
    /// The area name; none means no area given.
    pub area: Option<String>,
    /// Health 0-100 after the cap; none means unknown, never green.
    pub health: Option<u8>,
    /// The share (percent) of the weight that was really checked; none when there was nothing to weigh.
    pub coverage: Option<u8>,
    /// Coverage is under 50 %.
    pub partial: bool,
    /// How many records are in the area, counted or not.
    pub records: usize,
}

/// [`aggregate`] for each area, areas in the order they first appear; none when `areas` names nothing.
///
/// # Errors
/// [`MixedSubjects`] when the records name more than one subject.
pub fn by_area(
    results: &[CheckResult],
    areas: &Areas,
    params: &ScoreParams,
    today: &str,
) -> Result<Vec<AreaHealth>, MixedSubjects> {
    one_subject(results)?;
    if areas.is_empty() {
        return Ok(Vec::new());
    }
    let mut groups: Vec<(Option<&str>, Vec<CheckResult>)> = Vec::new();
    for r in results {
        let key = areas.of(r);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, group)) => group.push(r.clone()),
            None => groups.push((key, vec![r.clone()])),
        }
    }
    groups
        .into_iter()
        .map(|(key, group)| {
            let h = aggregate(&group, params, today)?;
            Ok(AreaHealth {
                area: key.map(str::to_owned),
                health: h.value,
                coverage: h.coverage,
                partial: h.partial,
                records: group.len(),
            })
        })
        .collect()
}

/// The named area that is held worst: unknown health first (never green), then the lowest health, then the lowest
/// coverage, then the first to appear. An area with nothing to weigh (only `info`, `n-a` or suppressed records) and
/// the records given no area are not ranked.
#[must_use]
pub fn weakest_area(areas: &[AreaHealth]) -> Option<&AreaHealth> {
    areas
        .iter()
        .filter(|a| a.area.is_some() && (a.health.is_some() || a.coverage.is_some()))
        .min_by_key(|a| (a.health, a.coverage))
}

/// The records are about more than one subject, so there is no one health value for them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("records of different subjects ({first:?} and {other:?}): judge one subject at a time")]
pub struct MixedSubjects {
    /// The subject of the first record.
    pub first: String,
    /// The first other subject found.
    pub other: String,
}

/// The records of each subject, subjects in the order they first appear.
#[must_use]
pub fn by_subject(results: &[CheckResult]) -> Vec<Vec<CheckResult>> {
    let mut groups: Vec<Vec<CheckResult>> = Vec::new();
    for r in results {
        match groups
            .iter_mut()
            .find(|g| g.first().is_some_and(|f| f.subject == r.subject))
        {
            Some(group) => group.push(r.clone()),
            None => groups.push(vec![r.clone()]),
        }
    }
    groups
}

/// The health of one part of a subject; `kind` and `id` are none for the records that name no part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PartHealth {
    /// What kind of piece it is.
    pub kind: Option<PartKind>,
    /// The part's id.
    pub id: Option<String>,
    /// Health 0-100 after the cap; none means unknown, never green.
    pub health: Option<u8>,
    /// The share (percent) of the weight that was really checked; none when there was nothing to weigh.
    pub coverage: Option<u8>,
    /// Coverage is under 50 %.
    pub partial: bool,
}

/// The kind, id and records of one part.
type PartGroup<'a> = (Option<(PartKind, &'a str)>, Vec<CheckResult>);

/// [`aggregate`] for each part (kind and id), parts in the order they first appear. `parent` rolls nothing up.
///
/// # Errors
/// [`MixedSubjects`] when the records name more than one subject.
pub fn by_part(
    results: &[CheckResult],
    params: &ScoreParams,
    today: &str,
) -> Result<Vec<PartHealth>, MixedSubjects> {
    one_subject(results)?;
    let mut groups: Vec<PartGroup<'_>> = Vec::new();
    for r in results {
        let key = r.part.as_ref().map(|p| (p.kind, p.id.as_str()));
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, group)) => group.push(r.clone()),
            None => groups.push((key, vec![r.clone()])),
        }
    }
    groups
        .into_iter()
        .map(|(key, group)| {
            let h = aggregate(&group, params, today)?;
            Ok(PartHealth {
                kind: key.map(|(kind, _)| kind),
                id: key.map(|(_, id)| id.to_owned()),
                health: h.value,
                coverage: h.coverage,
                partial: h.partial,
            })
        })
        .collect()
}

/// Refuse a set whose records name more than one subject (compared as written).
pub(crate) fn one_subject(results: &[CheckResult]) -> Result<(), MixedSubjects> {
    let Some((first, rest)) = results.split_first() else {
        return Ok(());
    };
    rest.iter()
        .find(|r| r.subject != first.subject)
        .map_or(Ok(()), |r| {
            Err(MixedSubjects {
                first: first.subject.clone(),
                other: r.subject.clone(),
            })
        })
}

/// Weight of a record in hundredths: `max(weight, 1) * confidence`, confidence 100 when weighting is off.
fn unit(r: &CheckResult, weighting: bool) -> u64 {
    u64::from(r.weight.max(1))
        * if weighting {
            u64::from(r.confidence)
        } else {
            100
        }
}

/// `a / b` rounded half up.
const fn div_round(a: u64, b: u64) -> u64 {
    (2 * a + b) / (2 * b)
}

/// Aggregate `results` into [`Health`]. `today` (`YYYY-MM-DD`) decides which suppressions still hold.
///
/// Health is a number about one subject, so the caller groups records by subject first (an empty set is unknown).
///
/// # Errors
/// [`MixedSubjects`] when the records name more than one subject, suppressed and uncounted records included.
pub fn aggregate(
    results: &[CheckResult],
    params: &ScoreParams,
    today: &str,
) -> Result<Health, MixedSubjects> {
    one_subject(results)?;
    let warn_pm = params.warn_credit_permille();
    let (mut num, mut den, mut counted_w, mut unchecked_w) = (0_u64, 0_u64, 0_u64, 0_u64);
    let mut counted = 0_usize;
    let mut cap_fails = 0_usize;
    let (mut sure, mut askable) = (0_u64, 0_u64);
    let (mut suppressed_count, mut suppressed_w) = (0_usize, 0_u64);
    for r in results {
        let weighed = params.weighed(r);
        let r = weighed.as_ref();
        if params.suppresses(r, today) {
            suppressed_count += 1;
            suppressed_w += mass(r);
            continue;
        }
        match r.outcome {
            Outcome::Pass | Outcome::Good | Outcome::Fail | Outcome::Warn => {
                let w = unit(r, params.confidence_weighting);
                let credit = match r.outcome {
                    Outcome::Pass | Outcome::Good => 1000,
                    Outcome::Warn => warn_pm,
                    _ => 0,
                };
                num += w * credit;
                den += w * 1000;
                counted_w += w;
                counted += 1;
                sure += unit(r, true);
                askable += unit(r, false);
                if r.outcome == Outcome::Fail
                    && params.critical_cap.is_some_and(|c| {
                        r.weight >= c.min_severity && r.confidence >= c.min_confidence
                    })
                {
                    cap_fails += 1;
                }
            }
            Outcome::Unknown | Outcome::Error => unchecked_w += unit_unchecked(r),
            Outcome::Info | Outcome::NotApplicable => {}
        }
    }
    let uncapped =
        (den > 0).then(|| u8::try_from(div_round(100 * num, den).min(100)).unwrap_or(100));
    let (value, cap) = match (uncapped, params.critical_cap) {
        (Some(h), Some(c)) if cap_fails > 0 && h > c.health_max => (
            Some(c.health_max),
            Some(CapApplied {
                rule: "critical-cap",
                fails: cap_fails,
                health_max: c.health_max,
            }),
        ),
        (h, _) => (h, None),
    };
    let total_w = counted_w + unchecked_w;
    let coverage = (total_w > 0)
        .then(|| u8::try_from(div_round(100 * counted_w, total_w).min(100)).unwrap_or(100));
    let certainty =
        (askable > 0).then(|| u8::try_from(div_round(100 * sure, askable).min(100)).unwrap_or(100));
    Ok(Health {
        value,
        uncapped,
        coverage,
        partial: coverage.is_some_and(|c| c < COVERAGE_PARTIAL_BELOW),
        certainty,
        cap,
        counted,
        suppressed_count,
        suppressed_weight_share: share(suppressed_w, total_w + suppressed_w),
    })
}

/// `part` of `whole` in percent, half up, at most 100; 0 when there is no weight.
fn share(part: u64, whole: u64) -> u8 {
    if whole == 0 {
        return 0;
    }
    u8::try_from(div_round(100 * part, whole).min(100)).unwrap_or(100)
}

/// What a suppressed record weighs for the suppressed share: its weight at confidence 100, nothing for `info` and
/// `n-a`. At full confidence, because a finding nobody judges must not shrink by calling itself unsure.
fn mass(r: &CheckResult) -> u64 {
    match r.outcome {
        Outcome::Pass
        | Outcome::Good
        | Outcome::Fail
        | Outcome::Warn
        | Outcome::Unknown
        | Outcome::Error => unit(r, false),
        Outcome::Info | Outcome::NotApplicable => 0,
    }
}

/// Weight of an `unknown` or `error` record for coverage: confidence is taken as 100.
fn unit_unchecked(r: &CheckResult) -> u64 {
    u64::from(r.weight.max(1)) * 100
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARAMS: ScoreParams = ScoreParams {
        warn_credit: 0.5,
        confidence_weighting: true,
        critical_cap: Some(CriticalCap {
            health_max: 49,
            min_severity: 90,
            min_confidence: 70,
        }),
        suppression_days: SuppressionDays::NONE,
        weights: Weights::NONE,
    };

    fn rec(outcome: Outcome, weight: u8, confidence: u8) -> CheckResult {
        CheckResult {
            schema: None,
            finding: None,
            location: None,
            fix: None,
            url: None,
            subject: "s".into(),
            check: "c".into(),
            checker: None,
            outcome,
            weight,
            confidence,
            evidence: None,
            part: None,
            suppression: None,
        }
    }

    /// `aggregate` over records of one subject.
    fn aggregate(results: &[CheckResult], params: &ScoreParams, today: &str) -> Health {
        super::aggregate(results, params, today).unwrap()
    }

    #[test]
    fn records_of_different_subjects_are_never_pooled() {
        use crate::record::Suppression;
        // Whatever the second record is: a pass, a neutral one or a suppressed fail.
        let mut suppressed = rec(Outcome::Fail, 50, 100);
        suppressed.suppression = Some(Suppression {
            why: Some("r".into()),
            added: Some("2026-12-01".into()),
            ..Suppression::default()
        });
        for mut other in [
            rec(Outcome::Pass, 50, 100),
            rec(Outcome::Info, 50, 100),
            suppressed,
        ] {
            other.subject = "t".into();
            let rs = [
                rec(Outcome::Pass, 50, 100),
                rec(Outcome::Fail, 50, 100),
                other,
            ];
            assert_eq!(
                super::aggregate(&rs, &PARAMS, "2026-12-06"),
                Err(MixedSubjects {
                    first: "s".into(),
                    other: "t".into(),
                })
            );
        }
        assert_eq!(aggregate(&[], &PARAMS, "2026-12-06").value, None);
    }

    #[test]
    fn nothing_counted_is_unknown_health_never_a_number() {
        let h = aggregate(
            &[
                rec(Outcome::Info, 50, 100),
                rec(Outcome::NotApplicable, 50, 100),
            ],
            &PARAMS,
            "2026-12-06",
        );
        assert_eq!((h.value, h.coverage, h.counted), (None, None, 0));
        let h = aggregate(&[rec(Outcome::Unknown, 50, 100)], &PARAMS, "2026-12-06");
        assert_eq!((h.value, h.coverage), (None, Some(0)));
    }

    #[test]
    fn one_pass_and_one_fail_of_the_same_weight_make_fifty() {
        let h = aggregate(
            &[rec(Outcome::Pass, 30, 100), rec(Outcome::Fail, 30, 100)],
            &PARAMS,
            "2026-12-06",
        );
        assert_eq!(h.value, Some(50));
        assert_eq!(h.coverage, Some(100));
    }

    #[test]
    fn a_warn_earns_half_a_pass_and_two_warns_cost_one_fail() {
        let h = aggregate(
            &[rec(Outcome::Warn, 20, 100), rec(Outcome::Warn, 20, 100)],
            &PARAMS,
            "2026-12-06",
        );
        assert_eq!(h.value, Some(50));
    }

    #[test]
    fn unknown_lowers_coverage_and_never_raises_health() {
        let base = aggregate(
            &[rec(Outcome::Pass, 50, 100), rec(Outcome::Fail, 50, 100)],
            &PARAMS,
            "2026-12-06",
        );
        let more = aggregate(
            &[
                rec(Outcome::Pass, 50, 100),
                rec(Outcome::Fail, 50, 100),
                rec(Outcome::Unknown, 100, 100),
            ],
            &PARAMS,
            "2026-12-06",
        );
        assert_eq!(more.value, base.value);
        assert_eq!(more.coverage, Some(50));
        assert!(!more.partial);
    }

    #[test]
    fn a_critical_fail_caps_health_even_among_many_passes() {
        let mut rs = vec![rec(Outcome::Fail, 95, 90)];
        rs.extend((0..20).map(|_| rec(Outcome::Pass, 40, 100)));
        let h = aggregate(&rs, &PARAMS, "2026-12-06");
        assert!(h.uncapped > Some(49));
        assert_eq!(h.value, Some(49));
        assert_eq!(h.cap.map(|c| (c.rule, c.fails)), Some(("critical-cap", 1)));
    }

    #[test]
    fn an_unsure_critical_fail_does_not_cap() {
        let h = aggregate(
            &[rec(Outcome::Fail, 95, 60), rec(Outcome::Pass, 100, 100)],
            &PARAMS,
            "2026-12-06",
        );
        assert_eq!(h.cap, None);
    }

    #[test]
    fn confidence_weighting_can_be_turned_off() {
        let rs = [rec(Outcome::Pass, 50, 100), rec(Outcome::Fail, 50, 20)];
        assert_eq!(aggregate(&rs, &PARAMS, "2026-12-06").value, Some(83));
        let off = ScoreParams {
            confidence_weighting: false,
            ..PARAMS
        };
        assert_eq!(aggregate(&rs, &off, "2026-12-06").value, Some(50));
    }

    #[test]
    fn a_zero_weight_still_counts_as_one() {
        let h = aggregate(
            &[rec(Outcome::Pass, 0, 100), rec(Outcome::Fail, 0, 100)],
            &PARAMS,
            "2026-12-06",
        );
        assert_eq!(h.value, Some(50));
    }

    #[test]
    fn coverage_under_fifty_is_partial() {
        let h = aggregate(
            &[rec(Outcome::Pass, 10, 100), rec(Outcome::Error, 90, 100)],
            &PARAMS,
            "2026-12-06",
        );
        assert_eq!(h.coverage, Some(10));
        assert!(h.partial);
    }

    #[test]
    fn a_valid_suppression_drops_the_record_an_expired_one_does_not() {
        use crate::record::Suppression;
        let mut fail = rec(Outcome::Fail, 50, 100);
        fail.suppression = Some(Suppression {
            why: Some("false positive".into()),
            added: Some("2026-12-01".into()),
            until: Some("2026-12-31".into()),
            ..Suppression::default()
        });
        let rs = [rec(Outcome::Pass, 50, 100), fail];
        assert_eq!(aggregate(&rs, &PARAMS, "2026-12-06").value, Some(100));
        assert_eq!(aggregate(&rs, &PARAMS, "2027-01-01").value, Some(50));
    }

    fn area(name: Option<&str>, health: Option<u8>, coverage: Option<u8>) -> AreaHealth {
        AreaHealth {
            area: name.map(str::to_owned),
            health,
            coverage,
            partial: false,
            records: 1,
        }
    }

    #[test]
    fn the_weakest_area_is_unknown_before_low_and_never_the_unnamed_or_the_empty_one() {
        let low = area(Some("low"), Some(10), Some(100));
        let unrun = area(Some("unrun"), None, Some(0));
        let empty = area(Some("empty"), None, None);
        let unnamed = area(None, Some(0), Some(100));
        let pick = |all: &[AreaHealth]| weakest_area(all).and_then(|a| a.area.clone());
        let all = [empty.clone(), unnamed.clone(), low.clone(), unrun];
        assert_eq!(pick(&all).as_deref(), Some("unrun"));
        let thin = area(Some("thin"), Some(10), Some(40));
        assert_eq!(pick(&[low.clone(), thin]).as_deref(), Some("thin"));
        let equal = area(Some("equal"), Some(10), Some(100));
        assert_eq!(pick(&[low, equal]).as_deref(), Some("low"));
        assert_eq!(pick(&[empty, unnamed]), None);
    }

    #[test]
    fn rounding_is_half_up() {
        // 1 pass + 2 fails of equal weight: 33.33 -> 33; 2 passes + 1 fail: 66.67 -> 67; 1 of 8: 12.5 -> 13.
        let p = || rec(Outcome::Pass, 10, 100);
        let f = || rec(Outcome::Fail, 10, 100);
        assert_eq!(
            aggregate(&[p(), f(), f()], &PARAMS, "2026-12-06").value,
            Some(33)
        );
        assert_eq!(
            aggregate(&[p(), p(), f()], &PARAMS, "2026-12-06").value,
            Some(67)
        );
        let mut eight = vec![p()];
        eight.extend((0..7).map(|_| f()));
        assert_eq!(aggregate(&eight, &PARAMS, "2026-12-06").value, Some(13));
    }
}
