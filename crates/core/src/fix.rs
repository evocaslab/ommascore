//! The minimal fix of a rejected set: which records, turned into a `pass`, make it accept.
//!
//! Start with every fixable record (`fail`, `warn`, `unknown`, `error`) fixed, then give records back one by one, the
//! smallest impact first, while the set still accepts. No record of the result can be given back, and when health is
//! the only rule that fails it is also the smallest such set; in general "smallest" is not promised.
//!
//! When fixing everything still rejects under `min_certainty`, the unsure `warn`, `unknown` and `error` records are
//! taken out of the start one at a time until it accepts. `None` then means that no start tried accepts, not that every
//! subset was tried.

use std::cmp::Reverse;

use crate::health::{MixedSubjects, ScoreParams, one_subject};
use crate::record::{CheckResult, Outcome};
use crate::verdict::{Policy, verdict};

const fn fixable(r: &CheckResult) -> bool {
    matches!(
        r.outcome,
        Outcome::Fail | Outcome::Warn | Outcome::Unknown | Outcome::Error
    )
}

/// How much fixing `r` can add: its weight times the credit it does not earn now.
fn impact(r: &CheckResult, params: &ScoreParams, today: &str) -> u64 {
    let unchecked = matches!(r.outcome, Outcome::Unknown | Outcome::Error);
    let confidence = if unchecked || !params.confidence_weighting {
        100
    } else {
        u64::from(r.confidence)
    };
    let credit = if r.outcome == Outcome::Warn && !params.suppresses(r, today) {
        params.warn_credit_permille()
    } else {
        0
    };
    u64::from(params.weight_of(r).max(1)) * confidence * (1000 - credit)
}

/// The records with those at `fixed` turned into a `pass` without a suppression.
fn apply(results: &[CheckResult], fixed: &[bool]) -> Vec<CheckResult> {
    results
        .iter()
        .zip(fixed)
        .map(|(r, fix)| {
            let mut r = r.clone();
            if *fix {
                r.outcome = Outcome::Pass;
                r.suppression = None;
            }
            r
        })
        .collect()
}

/// The order in which unsure records leave the fix.
const fn drop_rank(outcome: Outcome) -> u8 {
    match outcome {
        Outcome::Warn => 0,
        Outcome::Unknown => 1,
        _ => 2,
    }
}

/// A record that says little, turned into a pass, can pull certainty under `min`: stop fixing such records one at a
/// time until the set accepts. Warns go first, then unknowns, then errors (the kind most likely to need its fix goes
/// last); of one kind the lowest confidence first, then the later record. False when the set never accepts. An active
/// `fail` already counts its confidence, so fixing it changes no certainty; a suppressed one is not counted until it
/// is fixed.
fn drop_unsure(
    results: &[CheckResult],
    policy: &Policy,
    today: &str,
    min: u8,
    fixed: &mut [bool],
) -> Result<bool, MixedSubjects> {
    let mut unsure: Vec<(u8, u8, Reverse<usize>)> = results
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            let counted_already = r.outcome == Outcome::Fail && !policy.score.suppresses(r, today);
            fixable(r) && !counted_already && r.confidence < min
        })
        .map(|(i, r)| (drop_rank(r.outcome), r.confidence, Reverse(i)))
        .collect();
    unsure.sort_unstable();
    for (_, _, Reverse(i)) in unsure {
        if let Some(slot) = fixed.get_mut(i) {
            *slot = false;
        }
        if verdict(&apply(results, fixed), policy, today)?.accept {
            return Ok(true);
        }
    }
    Ok(false)
}

/// One pass over `order`: stop fixing each record the set still accepts without. True when any was given back.
///
/// The steps grow while they hold (a step that holds keeps the set accepted), so a large set costs few verdicts.
fn give_back(
    results: &[CheckResult],
    policy: &Policy,
    today: &str,
    order: &[usize],
    fixed: &mut Vec<bool>,
) -> Result<bool, MixedSubjects> {
    let (mut next, mut step, mut given) = (0, 1, false);
    while let Some(rest) = order.get(next..).filter(|rest| !rest.is_empty()) {
        let take = step.min(rest.len());
        let mut fewer = fixed.clone();
        for &i in rest.iter().take(take) {
            if let Some(slot) = fewer.get_mut(i) {
                *slot = false;
            }
        }
        if verdict(&apply(results, &fewer), policy, today)?.accept {
            *fixed = fewer;
            next += take;
            step *= 2;
            given = true;
        } else if take == 1 {
            next += 1;
        } else {
            step = take / 2;
        }
    }
    Ok(given)
}

/// The positions (input order) of the records to fix so that `policy` accepts: empty when it already does, `None` when
/// fixing records cannot get there (a required checker that sent nothing, no records).
///
/// # Errors
/// [`MixedSubjects`] when the records name more than one subject.
pub fn minimal_fix(
    results: &[CheckResult],
    policy: &Policy,
    today: &str,
) -> Result<Option<Vec<usize>>, MixedSubjects> {
    one_subject(results)?;
    if verdict(results, policy, today)?.accept {
        return Ok(Some(Vec::new()));
    }
    let min_certainty = policy.accept.min_certainty;
    let mut fixed: Vec<bool> = results.iter().map(fixable).collect();
    if !verdict(&apply(results, &fixed), policy, today)?.accept {
        let Some(min) = min_certainty else {
            return Ok(None);
        };
        if !drop_unsure(results, policy, today, min, &mut fixed)? {
            return Ok(None);
        }
    }
    let mut order: Vec<usize> = (0..results.len()).collect();
    order.sort_by_key(|&i| {
        (
            results.get(i).map(|r| impact(r, &policy.score, today)),
            Reverse(i),
        )
    });
    // Without `min_certainty`, fixing more never turns an accept into a reject and one pass is enough. With it, giving
    // one record back can free another, so pass again until nothing moves.
    loop {
        order.retain(|&i| fixed.get(i) == Some(&true));
        let given = give_back(results, policy, today, &order, &mut fixed)?;
        if !given || min_certainty.is_none() {
            break;
        }
    }
    Ok(Some(
        fixed
            .iter()
            .enumerate()
            .filter_map(|(i, fix)| fix.then_some(i))
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(outcome: &str, weight: u8) -> CheckResult {
        serde_json::from_value(serde_json::json!({
            "subject": "s", "check": "c", "outcome": outcome, "weight": weight, "confidence": 100,
        }))
        .unwrap()
    }

    #[test]
    fn health_alone_takes_the_heaviest_records() {
        let policy = Policy::builtin("strict@1").unwrap();
        let mut rs: Vec<CheckResult> = (0..100).map(|_| rec("pass", 10)).collect();
        rs.extend((0..10).map(|_| rec("warn", 10)));
        rs.extend((0..4).map(|_| rec("warn", 90)));
        let fix = minimal_fix(&rs, &policy, "2026-12-06").unwrap().unwrap();
        assert_eq!(fix, [110, 111]);
    }

    #[test]
    fn every_record_of_the_fix_is_needed() {
        let policy = Policy::builtin("strict@1").unwrap();
        let rs = [
            rec("pass", 50),
            rec("fail", 50),
            rec("warn", 30),
            rec("unknown", 80),
            rec("error", 10),
            rec("fail", 5),
            rec("info", 90),
        ];
        let fix = minimal_fix(&rs, &policy, "2026-12-06").unwrap().unwrap();
        let mut fixed = vec![false; rs.len()];
        for &i in &fix {
            fixed[i] = true;
        }
        assert!(
            verdict(&apply(&rs, &fixed), &policy, "2026-12-06")
                .unwrap()
                .accept
        );
        for &i in &fix {
            let mut fewer = fixed.clone();
            fewer[i] = false;
            let v = verdict(&apply(&rs, &fewer), &policy, "2026-12-06").unwrap();
            assert!(!v.accept, "{i} of {fix:?} is not needed");
        }
    }

    #[test]
    fn an_accept_needs_nothing_and_no_records_cannot_be_fixed() {
        let policy = Policy::builtin("strict@1").unwrap();
        assert_eq!(
            minimal_fix(&[rec("pass", 50)], &policy, "2026-12-06"),
            Ok(Some(Vec::new()))
        );
        assert_eq!(minimal_fix(&[], &policy, "2026-12-06"), Ok(None));
    }
}
