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

    /// The records of the rules that have none in `found`, so that a rule which says nothing is never left out:
    /// `info` with the reason when it is off or limited away from `path`, `unknown` when `not_run` gives a reason,
    /// else `pass`. A check outside the catalogue that the config turns off gets its `info` too.
    #[must_use]
    pub fn quiet(
        &self,
        policy: &Policy,
        path: Option<&str>,
        found: &[CheckResult],
        not_run: impl Fn(&str) -> Option<String>,
    ) -> Vec<CheckResult> {
        let own = self
            .catalogue
            .rules
            .iter()
            .filter(|rule| !found.iter().any(|record| record.check == rule.id))
            .map(|rule| {
                let outside = path.and_then(|path| policy.outside(rule.id, path));
                let (outcome, evidence) = if let Some(reason) = policy.off(rule.id) {
                    (Outcome::Info, Some(format!("off: {reason}")))
                } else if let Some(reason) = outside {
                    let evidence = format!("not applied to this path: {reason}");
                    (Outcome::Info, Some(evidence))
                } else if let Some(reason) = not_run(rule.id) {
                    (Outcome::Unknown, Some(format!("not run: {reason}")))
                } else {
                    (Outcome::Pass, None)
                };
                self.record(rule.id, outcome, path, evidence)
            });
        let others = policy
            .turned_off()
            .filter(|(id, _)| self.catalogue.find(id).is_none())
            .map(|(id, reason)| {
                self.record(id, Outcome::Info, path, Some(format!("off: {reason}")))
            });
        own.chain(others).collect()
    }
}
