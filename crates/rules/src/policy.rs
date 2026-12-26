//! Which findings count: a config that narrows the rules, and skips that always need a reason.
//!
//! [`Policy::new`] turns the short names in a config and in the skips of a run into ids. Everything else (findings,
//! comments, the arguments of the methods) names a rule by its full id.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use crate::config::{Config, ConfigError, PathSkip};
use crate::render::plain;
use crate::{Catalogue, glob};

/// The rule a skip without a reason raises.
pub const SKIP_NO_REASON: &str = "skip-no-reason";
/// The rule a skip that matches nothing raises.
pub const SKIP_UNUSED: &str = "skip-unused";

/// A comment that skips rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// Where the comment is.
    pub line: usize,
    /// The lines whose findings it skips; empty when it is attached to nothing.
    pub covers: RangeInclusive<usize>,
    /// The rules it names.
    pub rules: Vec<String>,
    /// True for a short marker that names a group: one match of any rule uses it.
    pub group: bool,
    /// Why, when it says.
    pub reason: Option<String>,
    /// The day it was added (`YYYY-MM-DD`), when it says.
    pub added: Option<String>,
}

/// Who skipped a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A comment on this line.
    Comment(usize),
    /// The config file.
    Config,
    /// An option of this run.
    CommandLine,
}

/// Why a finding is accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skip {
    /// Why.
    pub reason: String,
    /// Who.
    pub origin: Origin,
    /// The day the skip was added, when it says.
    pub added: Option<String>,
}

/// A skip for one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSkip {
    /// The rule.
    pub rule: String,
    /// Why, when given.
    pub reason: Option<String>,
}

/// A finding the policy itself raises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// [`SKIP_NO_REASON`] or [`SKIP_UNUSED`].
    pub rule: &'static str,
    /// The line of the comment, for a comment.
    pub line: Option<usize>,
    /// What is wrong, safe to print: control characters are escaped.
    pub detail: String,
}

/// What a finding tells the policy.
pub trait Located {
    /// The rule id.
    fn rule(&self) -> &str;
    /// The 1-based line, when it has one.
    fn line(&self) -> Option<usize>;
}

/// What the skips of the config and of the run have matched, gathered over all subjects.
#[derive(Debug, Clone, Default)]
pub struct Usage {
    config_used: BTreeSet<usize>,
    config_judged: BTreeSet<usize>,
    run_used: BTreeSet<usize>,
    run_judged: BTreeSet<usize>,
}

/// The findings of one subject after the policy.
#[derive(Debug, Clone)]
pub struct Judged<T> {
    /// The findings that count.
    pub kept: Vec<T>,
    /// The accepted ones.
    pub skipped: Vec<(T, Skip)>,
    /// The findings of a rule that the config turns off or limits to other paths, each with the reason:
    /// `off: ...` or `not applied to this path: ...`.
    pub dropped: Vec<(T, String)>,
    /// Comments without a reason or without a match.
    pub problems: Vec<Problem>,
}

/// A config and the skips of this run. The default has every rule on and skips nothing.
#[derive(Debug, Clone, Default)]
pub struct Policy {
    config: Config,
    run: Vec<RunSkip>,
}

/// Which comment matched which rule; a group comment is recorded once, under the empty rule.
type Used = BTreeSet<(usize, String)>;

/// The reason, unless it is missing or blank.
fn given(reason: Option<&String>) -> Option<&str> {
    reason.map(|r| r.trim()).filter(|r| !r.is_empty())
}

/// The id a config or a run means by `name`, when it may be narrowed.
fn full_id(
    catalogue: &Catalogue,
    name: &str,
    outside: impl Fn(&str) -> bool,
) -> Result<String, ConfigError> {
    let rule = catalogue.find(name);
    let about_skips = [SKIP_NO_REASON, SKIP_UNUSED]
        .iter()
        .any(|&id| name == id || (rule.is_some() && rule == catalogue.find(id)));
    match rule {
        _ if about_skips => Err(ConfigError::SkipRule(name.to_owned())),
        Some(rule) => Ok(rule.id.to_owned()),
        None if outside(name) => Ok(name.to_owned()),
        None => Err(ConfigError::UnknownRule(name.to_owned())),
    }
}

impl Policy {
    /// Join a config with the skips of this run. Both may name a rule of the catalogue by its id or its short name;
    /// `outside` says whether any other id is a check the tool knows, such as one of another tool.
    ///
    /// # Errors
    ///
    /// Any [`ConfigError`] but [`ConfigError::Read`].
    pub fn new(
        catalogue: &Catalogue,
        mut config: Config,
        mut run: Vec<RunSkip>,
        outside: impl Fn(&str) -> bool,
    ) -> Result<Self, ConfigError> {
        for (name, settings) in std::mem::take(&mut config.rules) {
            let id = full_id(catalogue, &name, &outside)?;
            let options = catalogue.find(&id).map_or(&[][..], |rule| rule.options);
            let mut keys = settings.options.keys();
            if let Some(option) = keys.find(|key| !options.contains(&key.as_str())) {
                return Err(ConfigError::UnknownOption {
                    rule: id,
                    option: option.clone(),
                });
            }
            if config.rules.contains_key(&id) {
                return Err(ConfigError::SetTwice(id));
            }
            config.rules.insert(id, settings);
        }
        let skipped = config.skip.iter_mut().map(|skip| &mut skip.rule);
        for rule in skipped.chain(run.iter_mut().map(|skip| &mut skip.rule)) {
            *rule = full_id(catalogue, rule, &outside)?;
        }
        Ok(Self { config, run })
    }

    /// The reason `rule` is off for every subject.
    #[must_use]
    pub fn off(&self, rule: &str) -> Option<&str> {
        let config = self.config.rules.get(rule)?;
        if config.enabled == Some(false) {
            given(config.reason.as_ref())
        } else {
            None
        }
    }

    /// The rules that are off for every subject, with their reasons.
    pub fn turned_off(&self) -> impl Iterator<Item = (&str, &str)> {
        self.config
            .rules
            .keys()
            .filter_map(|rule| self.off(rule).map(|reason| (rule.as_str(), reason)))
    }

    /// The paths the config limits `rule` to and the reason, when it does.
    pub(crate) fn limits(&self, rule: &str) -> Option<(&[String], &str)> {
        let config = self.config.rules.get(rule)?;
        let reason = given(config.reason.as_ref())?;
        (!config.paths.is_empty()).then_some((&config.paths, reason))
    }

    /// The skips of the config for `rule` that apply, with their reasons.
    pub(crate) fn path_skips(&self, rule: &str) -> impl Iterator<Item = (&PathSkip, &str)> {
        let own = self
            .config
            .skip
            .iter()
            .filter(move |skip| skip.rule == rule);
        own.filter_map(|skip| given(skip.reason.as_ref()).map(|reason| (skip, reason)))
    }

    /// The checks outside the catalogue that the config names.
    pub(crate) fn outsiders(&self, catalogue: &Catalogue) -> BTreeSet<&str> {
        let skipped = self.config.skip.iter().map(|skip| &skip.rule);
        let named = self.config.rules.keys().chain(skipped);
        named
            .map(String::as_str)
            .filter(|id| catalogue.find(id).is_none())
            .collect()
    }

    /// The reason `rule` does not look at `path`, when the config limits it to other paths.
    #[must_use]
    pub fn outside(&self, rule: &str, path: &str) -> Option<&str> {
        let (paths, reason) = self.limits(rule)?;
        (!paths.iter().any(|pattern| glob::matches(pattern, path))).then_some(reason)
    }

    /// Why the findings of `rule` do not count: it is off, or limited to other paths than `path`.
    pub(crate) fn dropped(&self, rule: &str, path: Option<&str>) -> Option<String> {
        if let Some(reason) = self.off(rule) {
            return Some(format!("off: {reason}"));
        }
        let reason = self.outside(rule, path?)?;
        Some(format!("not applied to this path: {reason}"))
    }

    /// The values of one option of `rule`.
    #[must_use]
    pub fn option(&self, rule: &str, key: &str) -> &[String] {
        self.config
            .rules
            .get(rule)
            .and_then(|config| config.options.get(key))
            .map_or(&[], Vec::as_slice)
    }

    /// Sort the findings of the subject `path` into those that count, those that are accepted and those dropped
    /// because their rule is off or limited to other paths. [`crate::Records::quiet`] has the record of such a rule.
    ///
    /// `ran` says whether a rule was evaluated here, so that a skip of a rule that could not run is not called unused.
    pub fn judge<T: Located>(
        &self,
        path: &str,
        found: Vec<T>,
        comments: &[Comment],
        ran: impl Fn(&str) -> bool,
        usage: &mut Usage,
    ) -> Judged<T> {
        for (index, skip) in self.config.skip.iter().enumerate() {
            if ran(&skip.rule) && glob::matches(&skip.path, path) {
                usage.config_judged.insert(index);
            }
        }
        for (index, skip) in self.run.iter().enumerate() {
            if ran(&skip.rule) {
                usage.run_judged.insert(index);
            }
        }
        let mut used = Used::new();
        let mut kept = Vec::new();
        let mut skipped = Vec::new();
        let mut dropped = Vec::new();
        for finding in found {
            let rule = finding.rule();
            if let Some(why) = self.dropped(rule, Some(path)) {
                dropped.push((finding, why));
                continue;
            }
            // All three are asked, so that each skip that matches is marked as used.
            let by_comment = skip_by_comment(rule, finding.line(), comments, &mut used);
            let by_config = self.skip_by_config(path, rule, usage);
            let by_run = self.skip_by_run(rule, usage);
            match by_comment.or(by_config).or(by_run) {
                Some(skip) => skipped.push((finding, skip)),
                None => kept.push(finding),
            }
        }
        Judged {
            kept,
            skipped,
            dropped,
            problems: comment_problems(comments, &used, ran),
        }
    }

    fn skip_by_config(&self, path: &str, rule: &str, usage: &mut Usage) -> Option<Skip> {
        let mut accepted = None;
        for (index, skip) in self.config.skip.iter().enumerate() {
            let Some(reason) = given(skip.reason.as_ref()) else {
                continue;
            };
            if skip.rule == rule && glob::matches(&skip.path, path) {
                usage.config_used.insert(index);
                accepted.get_or_insert_with(|| Skip {
                    reason: reason.to_owned(),
                    origin: Origin::Config,
                    added: skip.added.clone(),
                });
            }
        }
        accepted
    }

    fn skip_by_run(&self, rule: &str, usage: &mut Usage) -> Option<Skip> {
        let mut accepted = None;
        for (index, skip) in self.run.iter().enumerate() {
            let Some(reason) = given(skip.reason.as_ref()) else {
                continue;
            };
            if skip.rule == rule {
                usage.run_used.insert(index);
                accepted.get_or_insert_with(|| Skip {
                    reason: reason.to_owned(),
                    origin: Origin::CommandLine,
                    added: None,
                });
            }
        }
        accepted
    }

    /// Problems of the config file, then of the options of this run, after every subject was judged.
    #[must_use]
    pub fn problems(&self, usage: &Usage) -> (Vec<Problem>, Vec<Problem>) {
        let mut config = Vec::new();
        for (rule, settings) in &self.config.rules {
            let narrows = settings.enabled == Some(false) || !settings.paths.is_empty();
            if narrows && given(settings.reason.as_ref()).is_none() {
                config.push(no_reason(&format!("[rules.{rule}]")));
            }
        }
        for (index, skip) in self.config.skip.iter().enumerate() {
            let what = format!("skip of {} for {}", skip.rule, skip.path);
            if given(skip.reason.as_ref()).is_none() {
                config.push(no_reason(&what));
            } else if usage.config_judged.contains(&index) && !usage.config_used.contains(&index) {
                config.push(unused(&what));
            }
        }
        let mut run = Vec::new();
        for (index, skip) in self.run.iter().enumerate() {
            let what = format!("--skip {}", skip.rule);
            if given(skip.reason.as_ref()).is_none() {
                run.push(no_reason(&what));
            } else if usage.run_judged.contains(&index) && !usage.run_used.contains(&index) {
                run.push(unused(&what));
            }
        }
        (config, run)
    }
}

fn no_reason(what: &str) -> Problem {
    Problem {
        rule: SKIP_NO_REASON,
        line: None,
        detail: plain(&format!("{what} gives no reason, so it does not apply")),
    }
}

fn unused(what: &str) -> Problem {
    Problem {
        rule: SKIP_UNUSED,
        line: None,
        detail: plain(&format!("{what} matches no finding; remove it")),
    }
}

/// The comment that accepts a finding. Every comment that matches is marked as used, the first one is returned.
fn skip_by_comment(
    rule: &str,
    line: Option<usize>,
    comments: &[Comment],
    used: &mut Used,
) -> Option<Skip> {
    let mut accepted = None;
    for (index, comment) in comments.iter().enumerate() {
        let names = comment.rules.iter().any(|r| r == rule);
        let covers = line.is_some_and(|line| comment.covers.contains(&line));
        let Some(reason) = given(comment.reason.as_ref()) else {
            continue;
        };
        if names && covers {
            let key = if comment.group { "" } else { rule };
            used.insert((index, key.to_owned()));
            accepted.get_or_insert_with(|| Skip {
                reason: reason.to_owned(),
                origin: Origin::Comment(comment.line),
                added: comment.added.clone(),
            });
        }
    }
    accepted
}

fn comment_problems(comments: &[Comment], used: &Used, ran: impl Fn(&str) -> bool) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, comment) in comments.iter().enumerate() {
        let line = Some(comment.line);
        if given(comment.reason.as_ref()).is_none() {
            problems.push(Problem {
                rule: SKIP_NO_REASON,
                line,
                detail: plain(&format!(
                    "the skip of {} gives no reason",
                    comment.rules.join(", ")
                )),
            });
            continue;
        }
        let matched = |rule: &str| {
            let key = if comment.group { "" } else { rule };
            used.contains(&(index, key.to_owned()))
        };
        // A group marker with a rule that could not run cannot be judged.
        let judged = !comment.group || comment.rules.iter().all(|rule| ran(rule));
        let stale: Vec<&str> = comment
            .rules
            .iter()
            .map(String::as_str)
            .filter(|rule| judged && ran(rule) && !matched(rule))
            .collect();
        if !stale.is_empty() {
            let why = if comment.covers.is_empty() {
                "is attached to nothing; put it directly above what it skips"
            } else {
                "matches no finding here; remove it"
            };
            problems.push(Problem {
                rule: SKIP_UNUSED,
                line,
                detail: plain(&format!("the skip of {} {why}", stale.join(", "))),
            });
        }
    }
    problems
}
