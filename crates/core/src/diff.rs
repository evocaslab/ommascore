//! What changed between two runs, `diff-report/1`: the verdict "no new failures", so known debt does not block a
//! pipeline while anything new, and anything that stopped being checked, does.
//!
//! A finding is identified by its `check`, `part` (kind and id) and, when it has one, `finding` id; not by its
//! evidence or `location` (line numbers move). Two different `finding` ids are two findings; a record without one pairs
//! with any of its check and part, so a version 1 baseline still compares. Within one identity, findings are paired old
//! to new, first the same `finding` id, then the same outcome and evidence, then outcome, then any `fail` with any
//! `warn`.
//!
//! - **new failure**: a `fail` in the new run with no `fail` or suppressed-free partner in the old one (a `warn` that
//!   became a `fail` is one).
//! - **new warning**: a `warn` with no partner; listed, never rejects.
//! - **fixed**: an old finding with no partner whose check now passes: a `pass` or `good` of that check, or, for a
//!   checker that reports only findings (no pass in the old run but `<name>.run`), the pass of its run.
//! - **gone**: an old finding with no partner whose check ran again and states no pass (a removed test, a rule
//!   switched off), and an old `unknown` or `error` with no record now. Listed; it rejects only for a `fail` of a
//!   checker whose old run also had passes of single checks, so a removed failing test does not pass.
//! - **unverified**: any other old finding with no partner, or one whose check has an `unknown` or `error` (with no
//!   part, or with the same part). It is not counted as fixed.
//! - **unchecked**: an `unknown` or `error` record in the new run that the old run did not have.
//! - **missing check**: an old `pass` or `good` whose check has no record at all in the new run, for its part.
//! - **no longer checked**: an `n-a` or `info` that is all the new run says about an old `pass`, `good`, `fail`,
//!   `warn`, `unknown` or `error`, and has no suppression that holds.
//!
//! The diff rejects on a new failure, an unverified finding, a new unchecked record, a missing check, a check that is
//! no longer checked or a removed failure of a checker that reports passes: unknown is never green.

use std::fmt;

use schemars::JsonSchema;
use serde::Serialize;

use crate::health::{MixedSubjects, ScoreParams, aggregate, one_subject};
use crate::record::{CheckResult, Outcome, PartKind, Polarity};
use crate::report::Decision;
use crate::verdict::{Policy, PolicyRef};

/// The schema id written into every diff and into `schema/diff-report-1.schema.json`.
pub const DIFF_SCHEMA_ID: &str = "diff-report/1";

/// Health or coverage of the two runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Change {
    /// The old run's number; none means unknown.
    pub old: Option<u8>,
    /// The new run's number; none means unknown.
    pub new: Option<u8>,
}

/// One comparison as data (`diff-report/1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Diff {
    /// Always `diff-report/1`.
    #[schemars(extend("const" = DIFF_SCHEMA_ID))]
    pub schema: &'static str,
    /// Accept when nothing new failed and nothing stopped being checked.
    pub verdict: Decision,
    /// The subject of both runs; none when both are empty.
    pub subject: Option<String>,
    /// The day (`YYYY-MM-DD`) the suppressions were judged on.
    pub today: String,
    /// The policy whose `[score]` table computed health; its accept rules are not applied.
    pub policy: PolicyRef,
    /// Health of the old and the new run.
    pub health: Change,
    /// Coverage of the old and the new run.
    pub coverage: Change,
    /// New `fail` records, in the new run's order.
    pub new_failures: Vec<CheckResult>,
    /// New `warn` records, in the new run's order.
    pub new_warnings: Vec<CheckResult>,
    /// Old findings that are gone and whose check now passes, in the old run's order.
    pub fixed: Vec<CheckResult>,
    /// Old findings whose check ran again without stating a pass, then old `unknown` and `error` records with no record
    /// now; each in the old run's order. A `fail` here rejects when its checker also reported passes. Written only when
    /// there is one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<CheckResult>,
    /// Old findings that are gone and whose check did not run again, in the old run's order.
    pub unverified: Vec<CheckResult>,
    /// New `unknown` and `error` records that the old run did not have, in the new run's order.
    pub unchecked: Vec<CheckResult>,
    /// Old passing records of checks that have no record at all in the new run, one per check and part, in the old
    /// run's order. A finding that is gone is in `fixed` or `unverified` instead.
    #[schemars(skip_serializing_if = "Vec::is_empty")]
    pub missing_checks: Vec<CheckResult>,
    /// New `n-a` and `info` records that replaced a pass, a finding or an unchecked record and have no suppression that
    /// holds, in the new run's order. Written only when there is one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_longer_checked: Vec<CheckResult>,
}

impl Diff {
    /// `0` for accept, `1` for reject.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self.verdict {
            Decision::Accept => 0,
            Decision::Reject => 1,
        }
    }

    /// Health of the new run minus health of the old one; none when either is unknown.
    #[must_use]
    pub fn health_delta(&self) -> Option<i16> {
        Some(i16::from(self.health.new?) - i16::from(self.health.old?))
    }
}

impl fmt::Display for Diff {
    /// The verdict line, then one line per record that can reject or is new.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let number = |v: Option<u8>| v.map_or_else(|| "unknown".to_owned(), |v| v.to_string());
        write!(
            f,
            "diff: {}; new failures {}; new warnings {}; fixed {}; unverified {}; newly unchecked {}; missing checks {}; health {} -> {}",
            match self.verdict {
                Decision::Accept => "accept",
                Decision::Reject => "reject",
            },
            self.new_failures.len(),
            self.new_warnings.len(),
            self.fixed.len(),
            self.unverified.len(),
            self.unchecked.len(),
            self.missing_checks.len(),
            number(self.health.old),
            number(self.health.new),
        )?;
        if let Some(d) = self.health_delta() {
            write!(f, " ({d:+})")?;
        }
        write!(
            f,
            "; coverage {} -> {}",
            number(self.coverage.old),
            number(self.coverage.new)
        )?;
        for (label, records) in [
            ("gone", &self.gone),
            ("no longer checked", &self.no_longer_checked),
        ] {
            if !records.is_empty() {
                write!(f, "; {label} {}", records.len())?;
            }
        }
        for (label, records) in [
            ("new failure", &self.new_failures),
            ("new warning", &self.new_warnings),
            ("unverified", &self.unverified),
            ("unchecked", &self.unchecked),
            ("missing", &self.missing_checks),
            ("no longer checked", &self.no_longer_checked),
            ("gone", &self.gone),
        ] {
            for r in records {
                write!(f, "\n  {label}: {}", r.check)?;
                if let Some(p) = &r.part {
                    write!(f, " [{}]", p.id)?;
                }
                if let Some(e) = &r.evidence {
                    write!(f, " - {e}")?;
                }
            }
        }
        Ok(())
    }
}

/// Why two runs cannot be compared.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DiffError {
    /// The records name more than one subject.
    #[error(transparent)]
    MixedSubjects(#[from] MixedSubjects),
    /// The new run is empty: nothing says that anything was checked.
    #[error("the new run has no records: nothing was checked")]
    NoRecords,
}

/// The end of the check id under which a findings-only tool says that its run finished.
const RUN_SUFFIX: &str = ".run";

/// What makes two findings of two runs "the same one".
fn key(r: &CheckResult) -> (&str, Option<(PartKind, &str)>) {
    (
        r.check.as_str(),
        r.part.as_ref().map(|p| (p.kind, p.id.as_str())),
    )
}

const fn is_unchecked(r: &CheckResult) -> bool {
    matches!(r.outcome, Outcome::Unknown | Outcome::Error)
}

/// Whether two records can be one finding: one check and part, and no two different `finding` ids.
fn one_finding(old: &CheckResult, new: &CheckResult) -> bool {
    key(old) == key(new)
        && old
            .finding
            .as_ref()
            .zip(new.finding.as_ref())
            .is_none_or(|(o, n)| o == n)
}

const fn same_id(old: &CheckResult, new: &CheckResult) -> bool {
    old.finding.is_some() && new.finding.is_some()
}

/// Whether two findings of one identity may be paired in this pass.
type Same = fn(&CheckResult, &CheckResult) -> bool;

/// Take, for every `new` record in order, the first free `old` record that `same` accepts.
fn pair(
    old: &[&CheckResult],
    new: &[&CheckResult],
    old_taken: &mut [bool],
    partner: &mut [Option<usize>],
    same: Same,
) {
    for (n, slot) in new.iter().zip(partner.iter_mut()) {
        if slot.is_some() {
            continue;
        }
        let found = old
            .iter()
            .zip(old_taken.iter_mut())
            .enumerate()
            .find(|(_, (o, taken))| !**taken && one_finding(o, n) && same(o, n));
        if let Some((i, (_, taken))) = found {
            *taken = true;
            *slot = Some(i);
        }
    }
}

/// The checker of a record without a trailing version.
fn checker_name(r: &CheckResult) -> Option<&str> {
    r.checker.as_deref().map(without_version)
}

/// A checker without a trailing version (`tool 1.2.0` and `tool 1.3.0` are one checker).
pub(crate) fn without_version(full: &str) -> &str {
    match full.rsplit_once(' ') {
        Some((name, version))
            if version
                .trim_start_matches('v')
                .starts_with(|c: char| c.is_ascii_digit()) =>
        {
            name
        }
        _ => full,
    }
}

/// True when the check behind `finding` did not really run in `new`: no checked record of that check or of its
/// checker, or an `unknown` or `error` of that check for the same part or for no part.
fn not_run_again(finding: &CheckResult, new: &[CheckResult]) -> bool {
    let (check, part) = key(finding);
    let failed_to_run = new
        .iter()
        .any(|r| is_unchecked(r) && r.check == check && (r.part.is_none() || key(r).1 == part));
    let ran = new.iter().filter(|r| !is_unchecked(r)).any(|r| {
        r.check == check || checker_name(finding).is_some_and(|c| checker_name(r) == Some(c))
    });
    failed_to_run || !ran
}

/// The new `unknown` and `error` records beyond those the old run already had for the same identity and outcome. An
/// old one under an active suppression was set aside then, so it covers no new one.
fn newly_unchecked(
    old: &[CheckResult],
    new: &[CheckResult],
    score: &ScoreParams,
    today: &str,
) -> Vec<CheckResult> {
    let mut taken = vec![false; old.len()];
    new.iter()
        .filter(|n| is_unchecked(n) && !score.suppresses(n, today))
        .filter(|n| {
            let found = old.iter().zip(taken.iter_mut()).find(|(o, taken)| {
                !**taken
                    && o.outcome == n.outcome
                    && key(o) == key(n)
                    && !score.suppresses(o, today)
            });
            match found {
                Some((_, taken)) => {
                    *taken = true;
                    false
                }
                None => true,
            }
        })
        .cloned()
        .collect()
}

/// Whether `now` speaks about the check and part of `was`.
fn same_thing(was: &CheckResult, now: &CheckResult) -> bool {
    now.check == was.check && (was.part.is_none() || now.part.is_none() || key(now).1 == key(was).1)
}

const fn is_good(r: &CheckResult) -> bool {
    matches!(r.outcome, Outcome::Pass | Outcome::Good)
}

/// Whether something states that the check behind `finding` passes now: a pass of that check, or, for a checker that
/// reports only findings (no pass in the old run but `<name>.run`), the pass of its run.
fn passes_now(finding: &CheckResult, old: &[CheckResult], new: &[CheckResult]) -> bool {
    if new.iter().any(|r| is_good(r) && same_thing(finding, r)) {
        return true;
    }
    let Some(checker) = checker_name(finding) else {
        return false;
    };
    let pass_of_checker = |r: &&CheckResult| is_good(r) && checker_name(r) == Some(checker);
    let run = |r: &CheckResult| r.check.ends_with(RUN_SUFFIX);
    !old.iter().filter(pass_of_checker).any(|r| !run(r))
        && new.iter().filter(pass_of_checker).any(run)
}

/// The old `unknown` and `error` records whose check has no record in `new` about their part.
fn vanished_unchecked(
    old: &[CheckResult],
    new: &[CheckResult],
    score: &ScoreParams,
    today: &str,
) -> Vec<CheckResult> {
    old.iter()
        .filter(|was| is_unchecked(was) && !score.suppresses(was, today))
        .filter(|was| !new.iter().any(|now| same_thing(was, now)))
        .cloned()
        .collect()
}

const fn is_silent(r: &CheckResult) -> bool {
    matches!(r.outcome, Outcome::Info | Outcome::NotApplicable)
}

/// Whether `new` speaks about `was` and only with `n-a` or `info`: the check was switched off.
fn turned_off(was: &CheckResult, new: &[CheckResult]) -> bool {
    let mut now = new.iter().filter(|now| same_thing(was, now)).peekable();
    now.peek().is_some() && now.all(is_silent)
}

/// Whether the checker of `finding` (records without one are one group) stated passes of single checks in `old`, so a
/// finding that is only gone is not how it says "fixed".
fn reports_passes(finding: &CheckResult, old: &[CheckResult]) -> bool {
    old.iter().any(|r| {
        is_good(r) && checker_name(r) == checker_name(finding) && !r.check.ends_with(RUN_SUFFIX)
    })
}

/// The new `n-a` and `info` records that replaced a pass, a finding or an unchecked record and have no suppression
/// that holds.
fn no_longer_checked(
    old: &[CheckResult],
    new: &[CheckResult],
    score: &ScoreParams,
    today: &str,
) -> Vec<CheckResult> {
    let asked: Vec<&CheckResult> = old
        .iter()
        .filter(|was| !is_silent(was) && !score.suppresses(was, today))
        .filter(|was| turned_off(was, new))
        .collect();
    new.iter()
        .filter(|now| !score.suppresses(now, today))
        .filter(|now| asked.iter().any(|was| same_thing(was, now)))
        .cloned()
        .collect()
}

/// The passes of `old` whose check says nothing in `new` about their part: no record of the check for the same part
/// and none without a part; for a pass without a part, no record of the check at all. Identities in `reported` are left
/// out.
fn missing_checks(
    old: &[CheckResult],
    new: &[CheckResult],
    reported: &[CheckResult],
    score: &ScoreParams,
    today: &str,
) -> Vec<CheckResult> {
    let mut seen: Vec<_> = reported.iter().map(key).collect();
    let mut missing = Vec::new();
    for o in old {
        if o.outcome.polarity() != Polarity::Good || score.suppresses(o, today) {
            continue;
        }
        let covered = new.iter().any(|n| same_thing(o, n));
        if !covered && !seen.contains(&key(o)) {
            seen.push(key(o));
            missing.push(o.clone());
        }
    }
    missing
}

/// Compare the records of an old and a new run of one subject. `today` (`YYYY-MM-DD`) decides which suppressions hold
/// in both.
///
/// # Errors
/// [`DiffError`] when the new run has no records at all, or the two runs together name more than one subject.
pub fn diff(
    old: &[CheckResult],
    new: &[CheckResult],
    policy: &Policy,
    today: &str,
) -> Result<Diff, DiffError> {
    if new.is_empty() {
        return Err(DiffError::NoRecords);
    }
    let health_old = aggregate(old, &policy.score, today)?;
    let health_new = aggregate(new, &policy.score, today)?;
    let subjects: Vec<CheckResult> = old
        .first()
        .into_iter()
        .chain(new.first())
        .cloned()
        .collect();
    one_subject(&subjects)?;

    let bad = |r: &&CheckResult| r.outcome.polarity() == Polarity::Bad;
    // An old finding under an active suppression was not counted then, so it cannot excuse a new one.
    let old_bad: Vec<&CheckResult> = old
        .iter()
        .filter(bad)
        .filter(|r| !policy.score.suppresses(r, today))
        .collect();
    let mut new_bad: Vec<&CheckResult> = new.iter().filter(bad).collect();
    // Unsuppressed records choose their partner first: a suppressed twin must not take it from them.
    new_bad.sort_by_key(|r| policy.score.suppresses(r, today));
    let mut taken = vec![false; old_bad.len()];
    let mut partner = vec![None; new_bad.len()];
    // `one_finding` holds in every pass, so two present ids are equal ones.
    let passes: [Same; 5] = [
        |o, n| same_id(o, n) && o.outcome == n.outcome,
        same_id,
        |o, n| o.outcome == n.outcome && o.evidence == n.evidence,
        |o, n| o.outcome == n.outcome,
        |_, _| true,
    ];
    for same in passes {
        pair(&old_bad, &new_bad, &mut taken, &mut partner, same);
    }

    let (mut new_failures, mut new_warnings) = (Vec::new(), Vec::new());
    for (n, partner) in new_bad.iter().zip(&partner) {
        if policy.score.suppresses(n, today) {
            continue;
        }
        let was = partner.and_then(|i| old_bad.get(i)).map(|o| o.outcome);
        match (n.outcome, was) {
            (Outcome::Fail, None | Some(Outcome::Warn)) => new_failures.push((*n).clone()),
            (Outcome::Warn, None) => new_warnings.push((*n).clone()),
            _ => {}
        }
    }
    let (unverified, ran_again): (Vec<CheckResult>, Vec<CheckResult>) = old_bad
        .iter()
        .zip(&taken)
        .filter(|(_, taken)| !**taken)
        .map(|(o, _)| (*o).clone())
        .partition(|o| not_run_again(o, new));
    // A finding whose check now says `n-a` or `info` is neither fixed nor gone: `no_longer_checked` judges it.
    let (fixed, mut gone): (Vec<CheckResult>, Vec<CheckResult>) = ran_again
        .into_iter()
        .filter(|o| !turned_off(o, new))
        .partition(|o| passes_now(o, old, new));
    let removed_failure = gone
        .iter()
        .any(|o| o.outcome == Outcome::Fail && reports_passes(o, old));
    gone.extend(vanished_unchecked(old, new, &policy.score, today));
    let unchecked = newly_unchecked(old, new, &policy.score, today);

    let missing_checks = missing_checks(old, new, &unverified, &policy.score, today);
    let no_longer_checked = no_longer_checked(old, new, &policy.score, today);

    let reject = !(new_failures.is_empty()
        && unverified.is_empty()
        && unchecked.is_empty()
        && missing_checks.is_empty()
        && no_longer_checked.is_empty()
        && !removed_failure);
    Ok(Diff {
        schema: DIFF_SCHEMA_ID,
        verdict: if reject {
            Decision::Reject
        } else {
            Decision::Accept
        },
        subject: subjects.first().map(|r| r.subject.clone()),
        today: today.to_owned(),
        policy: policy.reference(),
        health: Change {
            old: health_old.value,
            new: health_new.value,
        },
        coverage: Change {
            old: health_old.coverage,
            new: health_new.coverage,
        },
        new_failures,
        new_warnings,
        fixed,
        gone,
        unverified,
        unchecked,
        missing_checks,
        no_longer_checked,
    })
}
