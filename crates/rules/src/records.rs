//! Findings, skips and silent rules as `check-result/1` records.

use ommascore_core::{CheckResult, Outcome, Part, PartKind, Suppression, is_calendar_date};

use crate::{Catalogue, Origin, Policy, Skip};

/// The weight of a check that is not in the catalogue, such as a finding of another tool.
const OTHER_WEIGHT: u8 = 50;

/// Writes the records of one run about one subject.
#[derive(Debug, Clone, Copy)]
pub struct Records<'a> {
    /// The rules; also the tool and version named in each record.
    pub catalogue: &'a Catalogue,
    /// The repo, scan or thing that was checked.
    pub subject: &'a str,
    /// The path of the config file, when one was read.
    pub config: Option<&'a str>,
}

impl Records<'_> {
    /// One record. `check` is a rule id with or without the prefix, or the id of a check outside the catalogue, which
    /// gets weight 50; `path` is the file it is about. The confidence is 0 for `unknown` and `error`, else 100.
    #[must_use]
    pub fn record(
        &self,
        check: &str,
        outcome: Outcome,
        path: Option<&str>,
        evidence: Option<String>,
    ) -> CheckResult {
        let rule = self.catalogue.find(check);
        let checked = !matches!(outcome, Outcome::Unknown | Outcome::Error);
        CheckResult {
            subject: self.subject.to_owned(),
            check: rule.map_or(check, |rule| rule.id).to_owned(),
            checker: Some(format!(
                "{} {}",
                self.catalogue.tool, self.catalogue.version
            )),
            outcome,
            weight: rule.map_or(OTHER_WEIGHT, |rule| rule.weight),
            confidence: if checked { 100 } else { 0 },
            evidence,
            part: path.map(|path| Part {
                kind: PartKind::File,
                id: path.to_owned(),
                parent: None,
            }),
            suppression: None,
            schema: None,
            finding: None,
            location: None,
            fix: None,
            url: None,
        }
    }

    /// The record of a skipped finding: it keeps its outcome and says who skipped it and why. A date that is not a
    /// calendar date is left out, and a suppression without a date never holds in a verdict.
    #[must_use]
    pub fn skipped(&self, record: CheckResult, skip: &Skip) -> CheckResult {
        let (who, location) = match skip.origin {
            Origin::Comment(line) => (
                "inline comment",
                record
                    .part
                    .as_ref()
                    .map(|part| format!("inline:{}:{line}", part.id)),
            ),
            Origin::Config => (
                "config file",
                self.config.map(|config| format!("file:{config}")),
            ),
            // `check-result/1` has no `where` for a flag.
            Origin::CommandLine => ("command line", None),
        };
        CheckResult {
            suppression: Some(Suppression {
                who: Some(who.to_owned()),
                why: Some(skip.reason.clone()),
                added: skip.added.clone().filter(|day| is_calendar_date(day)),
                until: None,
                location,
                state: None,
            }),
            ..record
        }
    }

    /// The records that say what the findings do not, so that no rule and no dropped finding is silent:
    ///
    /// - `info` with the reason for a rule that is off or limited away from `path`, also for a check outside the
    ///   catalogue that the config names;
    /// - without a `path`, `info` for every rule that is limited to paths, even when it has a record in `found`:
    ///   what it found elsewhere was dropped;
    /// - for the other rules without a record in `found`, `unknown` when `not_run` gives a reason, else `pass`.
    ///
    /// With a `path`, only the records in `found` about that file count.
    #[must_use]
    pub fn quiet(
        &self,
        policy: &Policy,
        path: Option<&str>,
        found: &[CheckResult],
        not_run: impl Fn(&str) -> Option<String>,
    ) -> Vec<CheckResult> {
        let here = |record: &CheckResult| {
            path.is_none_or(|path| {
                let part = record.part.as_ref();
                part.is_some_and(|part| part.kind == PartKind::File && part.id == path)
            })
        };
        let limited = |id: &str| {
            let (paths, reason) = policy.limits(id).filter(|_| path.is_none())?;
            Some(format!("applied only to {}: {reason}", paths.join(", ")))
        };
        let own = self.catalogue.rules.iter().filter_map(|rule| {
            let has_record = found
                .iter()
                .any(|record| record.check == rule.id && here(record));
            let (outcome, evidence) = if let Some(why) = policy.dropped(rule.id, path) {
                (Outcome::Info, Some(why))
            } else if let Some(why) = not_run(rule.id).filter(|_| !has_record) {
                (Outcome::Unknown, Some(format!("not run: {why}")))
            } else if let Some(why) = limited(rule.id) {
                (Outcome::Info, Some(why))
            } else if has_record {
                return None;
            } else {
                (Outcome::Pass, None)
            };
            Some(self.record(rule.id, outcome, path, evidence))
        });
        let outsiders = policy.outsiders(self.catalogue).into_iter();
        let others = outsiders.filter_map(|id| {
            let why = policy.dropped(id, path).or_else(|| limited(id))?;
            Some(self.record(id, Outcome::Info, path, Some(why)))
        });
        own.chain(others).collect()
    }
}
