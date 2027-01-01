//! One verdict, accept or reject, from a named and versioned policy file.
//!
//! A policy is a TOML file with a `[score]` table (how health is computed, see [`ScoreParams`]) and an `[accept]`
//! table (rules that must all hold). The built-in policies are `strict@2` (the default), `strict@1`, `standard@1`; each verdict
//! carries the policy name, version and the SHA-256 of the file text, so an old result can be re-judged and compared.
//! A looser policy says so: "looser than default strict@2".

use std::collections::BTreeMap;
use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::by_name::{self, Named};
use crate::diff::without_version;
use crate::health::{Areas, Health, MixedSubjects, ScoreParams, Weights, aggregate};
use crate::record::{CheckResult, MAX_SUPPRESSION_DAYS, Outcome, Polarity};

const STRICT_TOML: &str = include_str!("../policies/strict.toml");
const STRICT_2_TOML: &str = include_str!("../policies/strict-2.toml");
const STANDARD_TOML: &str = include_str!("../policies/standard.toml");

/// The default policy name and version.
pub const DEFAULT_POLICY: &str = "strict@2";

/// "No active fail from this weight and confidence up."
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FailBound {
    /// The lowest weight of a fail that rejects.
    pub min_severity: u8,
    /// The lowest confidence of a fail that rejects.
    pub min_confidence: u8,
}

/// What `required_members` asks of the checkers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RequiredMembers {
    /// Every checker ran: an `error` record rejects (fail closed).
    AllRan,
    /// Errors do not reject.
    Any,
}

impl Named for RequiredMembers {
    const EXPECTING: &'static str = "the name of a required_members rule";
}

/// What `suppressions` asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SuppressionRule {
    /// An expired or reasonless suppression on a bad result rejects (the record counts as its outcome too).
    Unexpired,
    /// Suppressions are not judged.
    Ignore,
}

impl Named for SuppressionRule {
    const EXPECTING: &'static str = "the name of a suppressions rule";
}

/// What a set with no counted result does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnknownHealth {
    /// No evidence, no accept.
    Reject,
    /// Accept.
    Accept,
}

impl Named for UnknownHealth {
    const EXPECTING: &'static str = "the name of a unknown_health rule";
}

/// The `[accept]` table: every rule must hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptRules {
    /// No active fail at or above this bound; none switches the rule off.
    #[serde(default)]
    pub no_fail_at: Option<FailBound>,
    /// The lowest health that accepts.
    pub min_health: u8,
    /// The lowest coverage (percent) that accepts.
    pub min_coverage: u8,
    /// Whether an `error` record rejects.
    #[serde(deserialize_with = "by_name::read")]
    pub required_members: RequiredMembers,
    /// Checkers (compared without a trailing version) that must have a counted record, also under `any`.
    #[serde(default)]
    pub required_checkers: Vec<String>,
    /// Check ids that must have a counted record, also under `any`.
    #[serde(default)]
    pub required_checks: Vec<String>,
    /// How suppressions are judged.
    #[serde(deserialize_with = "by_name::read")]
    pub suppressions: SuppressionRule,
    /// What no counted result does.
    #[serde(deserialize_with = "by_name::read")]
    pub unknown_health: UnknownHealth,
    /// The highest share (percent) of the weight that may be suppressed; none (the default) switches the rule off.
    #[serde(default)]
    pub max_suppressed_share: Option<u8>,
    /// The lowest health each checker's own records must have, so another checker's passes cannot dilute its
    /// findings; none (the default) switches the rule off.
    #[serde(default)]
    pub min_checker_health: Option<u8>,
    /// The lowest certainty (weighted mean confidence of the counted records) that accepts; none (the default)
    /// switches the rule off.
    #[serde(default)]
    pub min_certainty: Option<u8>,
}

/// Why a policy file is not usable.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PolicyError {
    /// The TOML did not parse into a policy.
    #[error("policy file is invalid: {0}")]
    Parse(String),
    /// `warn_credit` outside 0.0 to 1.0.
    #[error("warn_credit {0} is outside 0.0 to 1.0")]
    WarnCredit(String),
    /// A threshold above 100.
    #[error("{0} is above 100")]
    Threshold(&'static str),
    /// A `[score.suppression_days]` level above the 90 days of the standard.
    #[error("suppression_days {0} is above 90")]
    SuppressionDays(u8),
    /// A `[score.weights]` key that names nothing or the same checker twice.
    #[error("[score.weights]: {0}")]
    Weights(String),
    /// An `[areas]` entry with a blank key or area, or two keys that name one checker.
    #[error("[areas]: {0}")]
    Areas(String),
    /// A file with `extends` must name itself.
    #[error("policy file is invalid: a policy that extends another needs its own name and version")]
    Unnamed,
    /// `name@version` names no built-in policy.
    #[error("unknown policy {0:?}; built in: strict@2, strict@1, standard@1")]
    Unknown(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyFile {
    name: String,
    version: u32,
    score: ScoreParams,
    accept: AcceptRules,
    #[serde(default)]
    areas: Areas,
}

/// A named, versioned policy.
#[derive(Debug, Clone, PartialEq)]
pub struct Policy {
    /// The policy name (`strict`).
    pub name: String,
    /// The policy version (`1`).
    pub version: u32,
    /// SHA-256 of the file text, lowercase hex; with `extends`, of the base's text followed by the file's.
    pub hash: String,
    /// The built-in policy this one `extends`, if any.
    pub base: Option<String>,
    /// What the file changes in its base, in key order; empty without a base.
    pub changes: Vec<PolicyChange>,
    /// How health is computed.
    pub score: ScoreParams,
    /// The rules that must all hold.
    pub accept: AcceptRules,
    /// The area of each check or checker, for the health per area; empty in the built-in policies.
    pub areas: Areas,
}

impl Policy {
    /// Parse a policy file's text. A file with `extends = "name@version"` holds only its own name and version and
    /// the keys it changes in that built-in policy.
    ///
    /// # Errors
    /// [`PolicyError`] for invalid TOML, an unknown base, a `warn_credit` outside 0..=1 or a threshold above 100.
    pub fn parse(text: &str) -> Result<Self, PolicyError> {
        let own: toml::Table = toml::from_str(text).map_err(|e| invalid(&e))?;
        if own.contains_key("extends") {
            return Self::extending(text, own);
        }
        // Read from the text, not the table: the error then names the line.
        let file: PolicyFile = toml::from_str(text).map_err(|e| invalid(&e))?;
        Self::checked(file, sha256_hex(&[text]))
    }

    /// The policy of a file that extends a built-in one.
    fn extending(text: &str, mut own: toml::Table) -> Result<Self, PolicyError> {
        let Some(toml::Value::String(id)) = own.remove("extends") else {
            return Err(PolicyError::Parse("extends is not a text".to_owned()));
        };
        let base_text = builtin_text(&id)?;
        if !(own.contains_key("name") && own.contains_key("version")) {
            return Err(PolicyError::Unnamed);
        }
        let table: toml::Table = toml::from_str(base_text).map_err(|e| invalid(&e))?;
        let mut merged = table.clone();
        merge(&mut merged, &own);
        let file = read_table(merged)?;
        let mut policy = Self::checked(file, sha256_hex(&[base_text, text]))?;
        policy.changes = changes(&table, &own, &Self::parse(base_text)?);
        policy.base = Some(id);
        Ok(policy)
    }

    /// Refuse a value out of range.
    fn checked(f: PolicyFile, hash: String) -> Result<Self, PolicyError> {
        if !(0.0..=1.0).contains(&f.score.warn_credit) {
            return Err(PolicyError::WarnCredit(f.score.warn_credit.to_string()));
        }
        let over = |v: u8| v > 100;
        if over(f.accept.min_health) {
            return Err(PolicyError::Threshold("min_health"));
        }
        if over(f.accept.min_coverage) {
            return Err(PolicyError::Threshold("min_coverage"));
        }
        if f.accept.max_suppressed_share.is_some_and(over) {
            return Err(PolicyError::Threshold("max_suppressed_share"));
        }
        if f.accept.min_checker_health.is_some_and(over) {
            return Err(PolicyError::Threshold("min_checker_health"));
        }
        if f.accept.min_certainty.is_some_and(over) {
            return Err(PolicyError::Threshold("min_certainty"));
        }
        check_weights(&f.score.weights)?;
        check_areas(&f.areas)?;
        if let Some(days) = f
            .score
            .suppression_days
            .levels()
            .into_iter()
            .flatten()
            .find(|d| u16::from(*d) > MAX_SUPPRESSION_DAYS)
        {
            return Err(PolicyError::SuppressionDays(days));
        }
        if f.accept
            .no_fail_at
            .is_some_and(|b| over(b.min_severity) || over(b.min_confidence))
        {
            return Err(PolicyError::Threshold("no_fail_at"));
        }
        if f.score
            .critical_cap
            .is_some_and(|c| over(c.health_max) || over(c.min_severity) || over(c.min_confidence))
        {
            return Err(PolicyError::Threshold("critical_cap"));
        }
        Ok(Self {
            name: f.name,
            version: f.version,
            hash,
            base: None,
            changes: Vec::new(),
            score: f.score,
            accept: f.accept,
            areas: f.areas,
        })
    }

    /// A built-in policy by `name@version` (`strict@2`, `strict@1`, `standard@1`).
    ///
    /// # Errors
    /// [`PolicyError::Unknown`] for any other name.
    pub fn builtin(id: &str) -> Result<Self, PolicyError> {
        Self::parse(builtin_text(id)?)
    }

    /// The default policy, `strict@2`.
    ///
    /// # Panics
    /// Never in practice: a unit test parses the same file.
    #[must_use]
    pub fn strict() -> Self {
        #[expect(
            clippy::expect_used,
            reason = "the built-in file is parsed by a unit test"
        )]
        Self::builtin(DEFAULT_POLICY).expect("strict@2 is built in and valid")
    }

    /// Whether `[accept]` names any check or checker that must run.
    #[must_use]
    pub const fn lists_required(&self) -> bool {
        !self.accept.required_checkers.is_empty() || !self.accept.required_checks.is_empty()
    }

    /// `name@version`.
    #[must_use]
    pub fn id(&self) -> String {
        format!("{}@{}", self.name, self.version)
    }

    /// How this policy is named in every output.
    #[must_use]
    pub fn reference(&self) -> PolicyRef {
        PolicyRef {
            name: self.name.clone(),
            version: self.version,
            hash: self.hash.clone(),
            looser_than_default: self.is_looser_than_default(),
            base: self.base.clone(),
            changes: self.changes.clone(),
        }
    }

    /// True when some setting of this policy, in `[accept]` or `[score]`, is looser than the default policy's:
    /// it can accept, or score higher, what `strict@2` would not.
    #[must_use]
    pub fn is_looser_than_default(&self) -> bool {
        self.is_looser_than(&Self::strict())
    }

    /// True when some setting of this policy is looser than `base`'s: it can accept, or score higher, what `base`
    /// would not.
    #[must_use]
    pub fn is_looser_than(&self, base: &Self) -> bool {
        self.accept_is_looser(&base.accept) || self.score_is_looser(&base.score)
    }

    /// `[score]`: more credit for a warn, confidence weighting off, or a critical cap that is missing, higher or
    /// triggered by fewer fails.
    fn score_is_looser(&self, base: &ScoreParams) -> bool {
        let mine = &self.score;
        let cap_looser = match (mine.critical_cap, base.critical_cap) {
            (None, Some(_)) => true,
            (Some(own), Some(base)) => {
                own.health_max > base.health_max
                    || own.min_severity > base.min_severity
                    || own.min_confidence > base.min_confidence
            }
            _ => false,
        };
        // Any replaced weight: raising a pass lifts health, lowering a fail hides it.
        // A level left out holds the 90 days of the standard.
        let days = |p: &ScoreParams| {
            p.suppression_days
                .levels()
                .map(|d| d.map_or(MAX_SUPPRESSION_DAYS, u16::from))
        };
        let holds_longer = days(mine)
            .iter()
            .zip(days(base))
            .any(|(own, base)| *own > base);
        cap_looser
            || holds_longer
            || mine.weights.checks != base.weights.checks
            || checker_weights(&mine.weights) != checker_weights(&base.weights)
            || mine.warn_credit_permille() > base.warn_credit_permille()
            || (base.confidence_weighting && !mine.confidence_weighting)
    }

    /// `[accept]`: a rule that is off, lower or more forgiving.
    fn accept_is_looser(&self, strict: &AcceptRules) -> bool {
        let mine = &self.accept;
        let fail_bound_looser = match (mine.no_fail_at, strict.no_fail_at) {
            (None, Some(_)) => true,
            (Some(own), Some(base)) => {
                own.min_severity > base.min_severity || own.min_confidence > base.min_confidence
            }
            _ => false,
        };
        // An optional rule the base has: off, or more forgiving, is looser.
        let higher =
            |own: Option<u8>, base: Option<u8>| base.is_some_and(|b| own.is_none_or(|o| o > b));
        let lower =
            |own: Option<u8>, base: Option<u8>| base.is_some_and(|b| own.is_none_or(|o| o < b));
        // A checker is required whatever its version; a check by its id.
        let checker_dropped = strict.required_checkers.iter().any(|needed| {
            !mine
                .required_checkers
                .iter()
                .any(|own| without_version(own) == without_version(needed))
        });
        let check_dropped = strict
            .required_checks
            .iter()
            .any(|needed| !mine.required_checks.contains(needed));
        fail_bound_looser
            || checker_dropped
            || check_dropped
            || higher(mine.max_suppressed_share, strict.max_suppressed_share)
            || lower(mine.min_checker_health, strict.min_checker_health)
            || lower(mine.min_certainty, strict.min_certainty)
            || mine.min_health < strict.min_health
            || mine.min_coverage < strict.min_coverage
            || (mine.required_members == RequiredMembers::Any
                && strict.required_members == RequiredMembers::AllRan)
            || (mine.suppressions == SuppressionRule::Ignore
                && strict.suppressions == SuppressionRule::Unexpired)
            || (mine.unknown_health == UnknownHealth::Accept
                && strict.unknown_health == UnknownHealth::Reject)
    }
}

/// The text of a built-in policy.
fn builtin_text(id: &str) -> Result<&'static str, PolicyError> {
    match id {
        "strict@2" => Ok(STRICT_2_TOML),
        "strict@1" => Ok(STRICT_TOML),
        "standard@1" => Ok(STANDARD_TOML),
        other => Err(PolicyError::Unknown(other.to_owned())),
    }
}

fn invalid(error: &toml::de::Error) -> PolicyError {
    PolicyError::Parse(error.to_string())
}

fn read_table(table: toml::Table) -> Result<PolicyFile, PolicyError> {
    toml::Value::Table(table)
        .try_into()
        .map_err(|e| invalid(&e))
}

/// Put every key of `own` over `into`; tables are merged key by key, anything else replaces.
fn merge(into: &mut toml::Table, own: &toml::Table) {
    for (key, value) in own {
        match (into.get_mut(key), value) {
            (Some(toml::Value::Table(into)), toml::Value::Table(own)) => merge(into, own),
            _ => {
                into.insert(key.clone(), value.clone());
            }
        }
    }
}

/// The keys of `table` that are not tables, as paths, in key order.
fn leaves(table: &toml::Table) -> Vec<(Vec<String>, toml::Value)> {
    let mut out = Vec::new();
    for (key, value) in table {
        match value {
            toml::Value::Table(inner) => {
                out.extend(leaves(inner).into_iter().map(|(mut path, v)| {
                    path.insert(0, key.clone());
                    (path, v)
                }));
            }
            other => out.push((vec![key.clone()], other.clone())),
        }
    }
    out
}

/// What each key of the file's `[score]` and `[accept]` changes in the base; a key set to the base's own value is
/// left out. Each change is judged by itself: the base with only that key replaced.
fn changes(base_table: &toml::Table, own: &toml::Table, base: &Policy) -> Vec<PolicyChange> {
    let mut out = Vec::new();
    for (path, value) in leaves(own) {
        if !matches!(path.first().map(String::as_str), Some("score" | "accept")) {
            continue;
        }
        let single = path
            .iter()
            .rev()
            .fold(None, |inner: Option<toml::Table>, key| {
                let entry = inner.map_or_else(|| value.clone(), toml::Value::Table);
                Some(toml::Table::from_iter([(key.clone(), entry)]))
            });
        let mut table = base_table.clone();
        merge(&mut table, &single.unwrap_or_default());
        let only = read_table(table).and_then(|f| Policy::checked(f, String::new()));
        if only
            .as_ref()
            .is_ok_and(|p| p.score == base.score && p.accept == base.accept)
        {
            continue;
        }
        let from = path.split_first().and_then(|(first, rest)| {
            rest.iter()
                .try_fold(base_table.get(first)?, |at, key| at.get(key))
        });
        out.push(PolicyChange {
            key: path.join("."),
            from: from.map_or(serde_json::Value::Null, json),
            to: json(&value),
            looser: only.map_or(true, |p| p.is_looser_than(base)),
        });
    }
    out
}

/// A TOML value of a policy as JSON.
fn json(value: &toml::Value) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or_default()
}

/// SHA-256 of the texts one after another, lowercase hex.
fn sha256_hex(texts: &[&str]) -> String {
    let mut sha = Sha256::new();
    for text in texts {
        sha.update(text.as_bytes());
    }
    sha.finalize()
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            s.push(hex_digit(b >> 4));
            s.push(hex_digit(b & 0x0f));
            s
        })
}

/// Compare checker weights by the same names used when scoring.
fn checker_weights(weights: &Weights) -> BTreeMap<&str, u8> {
    weights
        .checkers
        .iter()
        .map(|(key, weight)| (without_version(key), *weight))
        .collect()
}

/// Refuse a weight above 100, a blank key and two keys that name one checker.
fn check_weights(weights: &Weights) -> Result<(), PolicyError> {
    let all = weights.checks.iter().chain(&weights.checkers);
    for (key, weight) in all {
        if key.trim().is_empty() {
            return Err(PolicyError::Weights("a key is blank".to_owned()));
        }
        if *weight > 100 {
            return Err(PolicyError::Threshold("weights"));
        }
    }
    one_key_per_checker(weights.checkers.keys()).map_err(PolicyError::Weights)
}

/// Refuse a blank key or area name and two keys that name one checker.
fn check_areas(areas: &Areas) -> Result<(), PolicyError> {
    for (key, area) in areas.checks.iter().chain(&areas.checkers) {
        if key.trim().is_empty() || area.trim().is_empty() {
            return Err(PolicyError::Areas("a key or an area is blank".to_owned()));
        }
    }
    one_key_per_checker(areas.checkers.keys()).map_err(PolicyError::Areas)
}

/// Two keys that differ only in a version would name one checker.
fn one_key_per_checker<'a>(keys: impl Iterator<Item = &'a String>) -> Result<(), String> {
    let mut names: Vec<&str> = Vec::new();
    for key in keys {
        let name = without_version(key);
        if names.contains(&name) {
            return Err(format!("two keys name the checker {name:?}"));
        }
        names.push(name);
    }
    Ok(())
}

/// One lowercase hex digit of a nibble (0..=15).
fn hex_digit(nibble: u8) -> char {
    char::from_digit(u32::from(nibble), 16).unwrap_or('0')
}

/// The result of one accept rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RuleResult {
    /// The rule name as in the policy file.
    pub rule: &'static str,
    /// Whether the rule holds.
    pub ok: bool,
    /// The numbers behind it, for a person.
    pub detail: String,
}

/// Which policy judged: name, version and file hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PolicyRef {
    /// The policy name.
    pub name: String,
    /// The policy version.
    pub version: u32,
    /// SHA-256 of the policy file text; with a base, of the base's text followed by the file's.
    pub hash: String,
    /// The policy accepts something the default policy rejects.
    pub looser_than_default: bool,
    /// The built-in policy the file extends; left out when it extends none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// What the file changes in its base; left out when nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<PolicyChange>,
}

/// One value a policy file changes in the built-in policy it extends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PolicyChange {
    /// The key, as `accept.min_health`.
    pub key: String,
    /// The base's value; `null` when the base does not set the key.
    pub from: serde_json::Value,
    /// The value the file sets.
    pub to: serde_json::Value,
    /// This change by itself is looser than the base.
    pub looser: bool,
}

/// The answer: accept or reject, with the rules and the health behind it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    /// True for accept.
    pub accept: bool,
    /// The policy that judged.
    pub policy: PolicyRef,
    /// Every rule, in policy order.
    pub rules: Vec<RuleResult>,
    /// The health the rules read.
    pub health: Health,
    /// Whether the policy lists anything that must run. Without a list, a check that never ran leaves no trace here.
    pub required_listed: bool,
}

impl Verdict {
    /// The rules that did not hold.
    pub fn failed(&self) -> impl Iterator<Item = &RuleResult> {
        self.rules.iter().filter(|r| !r.ok)
    }

    /// `0` for accept, `1` for reject (`2`, undecidable, is the caller's: bad input or a missing policy).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        if self.accept { 0 } else { 1 }
    }
}

impl fmt::Display for Verdict {
    /// One line: the verdict, the policy, the failed rules, health and coverage.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let p = &self.policy;
        write!(
            f,
            "verdict: {} (policy {}@{}",
            if self.accept { "accept" } else { "reject" },
            p.name,
            p.version
        )?;
        if p.looser_than_default {
            write!(f, ", looser than default {DEFAULT_POLICY}")?;
        }
        let failed: Vec<String> = self
            .failed()
            .map(|r| format!("{} - {}", r.rule, r.detail))
            .collect();
        if !failed.is_empty() {
            write!(f, "; failed: {}", failed.join("; "))?;
        }
        match self.health.value {
            Some(v) => {
                write!(f, "; health {v}")?;
                if let Some(c) = &self.health.cap {
                    write!(f, " (capped by rule {}: {} critical fail)", c.rule, c.fails)?;
                }
            }
            None => write!(f, "; health unknown")?,
        }
        match self.health.coverage {
            Some(c) => write!(
                f,
                "; coverage {c} %{}",
                if self.health.partial { " partial" } else { "" }
            )?,
            None => write!(f, "; coverage unknown")?,
        }
        if !self.required_listed {
            write!(f, "; {NO_REQUIRED_LIST}")?;
        }
        write!(f, ")")
    }
}

/// What every text form says when the policy lists nothing that must run.
pub(crate) const NO_REQUIRED_LIST: &str = "no required checks listed";

/// Whether `r` is a record of the checker a policy names; both sides are compared without a trailing version.
fn of_checker(r: &CheckResult, checker: &str) -> bool {
    r.checker
        .as_deref()
        .is_some_and(|c| without_version(c) == without_version(checker))
}

/// The required checkers and checks, in policy order, without any counted record (suppressed ones count as ran).
fn missing_required<'a>(
    results: &[CheckResult],
    accept: &'a AcceptRules,
) -> (Vec<&'a str>, Vec<&'a str>) {
    let ran = || results.iter().filter(|r| r.outcome.is_counted());
    let checkers = accept
        .required_checkers
        .iter()
        .map(String::as_str)
        .filter(|name| !ran().any(|r| of_checker(r, name)))
        .collect();
    let checks = accept
        .required_checks
        .iter()
        .map(String::as_str)
        .filter(|id| !ran().any(|r| r.check == *id))
        .collect();
    (checkers, checks)
}

/// The checker of a record without a trailing version; none for a record that names no checker.
fn checker_of(r: &CheckResult) -> Option<&str> {
    r.checker.as_deref().map(without_version)
}

/// A checker and one number of its own records; none when that number is unknown.
type CheckerNumber<'a> = (Option<&'a str>, Option<u8>);

/// The records grouped by checker, in the order the checkers first appear. Records without a checker are one group.
fn by_checker(results: &[CheckResult]) -> Vec<(Option<&str>, Vec<CheckResult>)> {
    let mut names: Vec<Option<&str>> = Vec::new();
    for r in results {
        if !names.contains(&checker_of(r)) {
            names.push(checker_of(r));
        }
    }
    names
        .into_iter()
        .map(|name| {
            let own = results
                .iter()
                .filter(|r| checker_of(r) == name)
                .cloned()
                .collect();
            (name, own)
        })
        .collect()
}

/// The checkers below the floor: those with a counted `fail` whose own health is below `min`, and those that have an
/// `unknown` or `error` and no counted record at all (health unknown). Warnings and info alone never put a checker
/// here.
fn checkers_below<'a>(
    results: &'a [CheckResult],
    params: &ScoreParams,
    min: u8,
    today: &str,
) -> Vec<CheckerNumber<'a>> {
    by_checker(results)
        .into_iter()
        .filter_map(|(name, own)| {
            let health = aggregate(&own, params, today).ok()?.value;
            let live = |wanted: fn(Outcome) -> bool| {
                own.iter()
                    .any(|r| wanted(r.outcome) && !params.suppresses(r, today))
            };
            let below = match health {
                // A floor of 0 never rejects.
                None => min > 0 && live(|o| matches!(o, Outcome::Unknown | Outcome::Error)),
                Some(h) => h < min && live(|o| o == Outcome::Fail),
            };
            below.then_some((name, health))
        })
        .collect()
}

/// The checkers whose own certainty, their warnings left out, is below `min`: an unsure warning alone does not reject.
fn checkers_unsure<'a>(
    results: &'a [CheckResult],
    params: &ScoreParams,
    min: u8,
    today: &str,
) -> Vec<CheckerNumber<'a>> {
    by_checker(results)
        .into_iter()
        .filter_map(|(name, mut own)| {
            own.retain(|r| r.outcome != Outcome::Warn);
            let certainty = aggregate(&own, params, today).ok()?.certainty?;
            (certainty < min).then_some((name, Some(certainty)))
        })
        .collect()
}

/// Each checker with its number, `unknown` for none.
fn named_checkers(numbers: &[CheckerNumber<'_>]) -> String {
    let named: Vec<String> = numbers
        .iter()
        .map(|(name, number)| {
            let number = number.map_or_else(|| "unknown".to_owned(), |n| n.to_string());
            format!("{} {number}", name.unwrap_or("(no checker)"))
        })
        .collect();
    named.join(", ")
}

/// The records that count against `rule`: what a reader has to look at when it does not hold. The one place that
/// says which record fails which rule, shared by [`verdict()`] and the report.
pub(crate) fn records_behind<'a>(
    rule: &str,
    results: &'a [CheckResult],
    policy: &Policy,
    today: &str,
) -> Vec<&'a CheckResult> {
    let accept = &policy.accept;
    let live = |r: &CheckResult| !policy.score.suppresses(r, today);
    let bad = |r: &CheckResult| r.outcome.polarity() == Polarity::Bad;
    let (checkers, checks) = if rule == "required_members" {
        missing_required(results, accept)
    } else {
        (Vec::new(), Vec::new())
    };
    let below = match accept.min_checker_health {
        Some(min) if rule == "min_checker_health" => {
            checkers_below(results, &policy.score, min, today)
        }
        _ => Vec::new(),
    };
    results
        .iter()
        .filter(|r| match rule {
            "no_fail_at" => accept.no_fail_at.is_some_and(|b| {
                r.outcome == Outcome::Fail
                    && live(r)
                    && policy.score.weight_of(r) >= b.min_severity
                    && r.confidence >= b.min_confidence
            }),
            "min_health" => live(r) && bad(r),
            "min_coverage" => live(r) && matches!(r.outcome, Outcome::Unknown | Outcome::Error),
            "required_members" => {
                r.outcome == Outcome::Error
                    || checkers.iter().any(|name| of_checker(r, name))
                    || checks.contains(&r.check.as_str())
            }
            "suppressions" => r.suppression.is_some() && live(r) && bad(r),
            // No record counted, so each of them is why.
            "unknown_health" => true,
            // The records whose suppression holds: what a reader has to look at.
            "max_suppressed_share" => accept.max_suppressed_share.is_some() && !live(r),
            "min_checker_health" => {
                live(r)
                    && (bad(r) || matches!(r.outcome, Outcome::Unknown | Outcome::Error))
                    && below.iter().any(|(name, _)| *name == checker_of(r))
            }
            "min_certainty" => {
                live(r)
                    && r.outcome.is_counted()
                    && accept.min_certainty.is_some_and(|min| r.confidence < min)
            }
            _ => false,
        })
        .collect()
}

/// The rules a policy has only when it sets them, in the order they follow the others.
fn optional_rules(
    results: &[CheckResult],
    policy: &Policy,
    health: &Health,
    today: &str,
) -> Vec<RuleResult> {
    let mut rules = Vec::new();
    if let Some(max) = policy.accept.max_suppressed_share {
        let share = health.suppressed_weight_share;
        rules.push(RuleResult {
            rule: "max_suppressed_share",
            ok: share <= max,
            detail: format!(
                "{share} % of the weight is suppressed ({} record(s)) <= {max}",
                health.suppressed_count
            ),
        });
    }
    if let Some(min) = policy.accept.min_checker_health {
        let below = checkers_below(results, &policy.score, min, today);
        let mut detail = format!("{} checker(s) below health {min}", below.len());
        if !below.is_empty() {
            detail = format!("{detail}: {}", named_checkers(&below));
        }
        rules.push(RuleResult {
            rule: "min_checker_health",
            ok: below.is_empty(),
            detail,
        });
    }
    if let Some(min) = policy.accept.min_certainty {
        // With no counted record the number is unknown: `unknown_health` decides, not this rule.
        // The mean over everything, and each checker's own: sure passes of one tool do not carry an unsure one.
        let (ok, detail) = match health.certainty {
            Some(c) => {
                let unsure = checkers_unsure(results, &policy.score, min, today);
                let mut detail = format!("certainty {c} >= {min}");
                if !unsure.is_empty() {
                    let named = named_checkers(&unsure);
                    detail = format!("{detail}; {} checker(s) below: {named}", unsure.len());
                }
                (c >= min && unsure.is_empty(), detail)
            }
            None => (true, "certainty unknown, see unknown_health".to_owned()),
        };
        rules.push(RuleResult {
            rule: "min_certainty",
            ok,
            detail,
        });
    }
    rules
}

/// Judge `results` (one subject) with `policy`. `today` (`YYYY-MM-DD`) decides which suppressions still hold.
///
/// # Errors
/// [`MixedSubjects`] when the records name more than one subject: there is no verdict, accept or reject.
pub fn verdict(
    results: &[CheckResult],
    policy: &Policy,
    today: &str,
) -> Result<Verdict, MixedSubjects> {
    let health = aggregate(results, &policy.score, today)?;
    let a = &policy.accept;
    let mut rules = Vec::with_capacity(8);

    if let Some(b) = a.no_fail_at {
        let hits = records_behind("no_fail_at", results, policy, today);
        let first = hits
            .first()
            .map_or_default(|r| format!(" [check {}]", r.check));
        rules.push(RuleResult {
            rule: "no_fail_at",
            ok: hits.is_empty(),
            detail: format!(
                "{} active fail at weight >= {} and confidence >= {}{first}",
                hits.len(),
                b.min_severity,
                b.min_confidence
            ),
        });
    }

    // With no counted result the number is unknown: `unknown_health` decides, not this rule.
    let (health_ok, health_detail) = match health.value {
        Some(v) => (v >= a.min_health, format!("health {v} >= {}", a.min_health)),
        None => (true, "health unknown, see unknown_health".to_owned()),
    };
    rules.push(RuleResult {
        rule: "min_health",
        ok: health_ok,
        detail: health_detail,
    });

    let cov = health.coverage.unwrap_or(0);
    rules.push(RuleResult {
        rule: "min_coverage",
        ok: cov >= a.min_coverage,
        detail: format!("coverage {cov} % >= {}", a.min_coverage),
    });

    let errors = results
        .iter()
        .filter(|r| r.outcome == Outcome::Error)
        .count();
    let (checkers, checks) = missing_required(results, a);
    let missing: Vec<String> = checkers
        .iter()
        .map(|name| format!("checker {name}"))
        .chain(checks.iter().map(|id| format!("check {id}")))
        .collect();
    let mut detail = format!("{errors} checker(s) did not run");
    if !missing.is_empty() {
        detail = format!("{detail}; missing required: {}", missing.join(", "));
    }
    rules.push(RuleResult {
        rule: "required_members",
        ok: (a.required_members == RequiredMembers::Any || errors == 0) && missing.is_empty(),
        detail,
    });

    let valid = results
        .iter()
        .filter(|r| policy.score.suppresses(r, today))
        .count();
    let behind = records_behind("suppressions", results, policy, today);
    let bad = behind.len();
    // With a reason but no start, a suppression never holds; "expired" alone would not say why.
    let undated = behind
        .iter()
        .filter_map(|r| r.suppression.as_ref())
        .filter(|s| s.added.is_none() && s.why.as_deref().is_some_and(|w| !w.trim().is_empty()))
        .count();
    let mut detail = format!("{valid} valid, {bad} expired or without a reason");
    if undated > 0 {
        detail = format!("{detail}; {undated} of them without an added date, so it cannot hold");
    }
    rules.push(RuleResult {
        rule: "suppressions",
        ok: a.suppressions == SuppressionRule::Ignore || bad == 0,
        detail,
    });

    rules.push(RuleResult {
        rule: "unknown_health",
        ok: health.value.is_some() || a.unknown_health == UnknownHealth::Accept,
        detail: if health.value.is_some() {
            "health known".to_owned()
        } else {
            "no counted result".to_owned()
        },
    });

    rules.extend(optional_rules(results, policy, &health, today));

    Ok(Verdict {
        required_listed: policy.lists_required(),
        accept: rules.iter().all(|r| r.ok),
        policy: policy.reference(),
        rules,
        health,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_area_or_one_checker_named_twice_is_refused_and_areas_are_never_looser() {
        let with = |areas: &str| Policy::parse(&format!("{STRICT_2_TOML}\n{areas}"));
        for bad in [
            "[areas.checks]\n\" \" = \"x\"",
            "[areas.checks]\n\"a\" = \" \"",
            "[areas.checkers]\n\"t 1.0\" = \"x\"\n\"t 2.0\" = \"y\"",
        ] {
            assert!(matches!(with(bad), Err(PolicyError::Areas(_))), "{bad}");
        }
        assert!(matches!(with("[areas.other]"), Err(PolicyError::Parse(_))));
        let named = with("[areas.checks]\n\"a\" = \"x\"").unwrap();
        assert!(!named.is_looser_than_default());
    }

    #[test]
    fn a_weight_over_100_or_with_a_blank_key_is_refused() {
        let with = |weights: &str| Policy::parse(&format!("{STRICT_2_TOML}\n{weights}"));
        for table in ["checks", "checkers"] {
            let over = with(&format!("[score.weights.{table}]\n\"a\" = 101"));
            assert!(
                matches!(over, Err(PolicyError::Threshold("weights"))),
                "{table}"
            );
            let blank = with(&format!("[score.weights.{table}]\n\" \" = 50"));
            assert!(matches!(blank, Err(PolicyError::Weights(_))), "{table}");
            with(&format!("[score.weights.{table}]\n\"a\" = 100")).unwrap();
        }
    }

    #[test]
    fn a_checker_cannot_have_weights_under_two_versions() {
        let text =
            format!("{STRICT_2_TOML}\n[score.weights.checkers]\n\"t 1.0\" = 50\n\"t 2.0\" = 90");
        assert!(matches!(Policy::parse(&text), Err(PolicyError::Weights(_))));
    }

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

    /// `verdict` over records of one subject.
    fn verdict(results: &[CheckResult], policy: &Policy, today: &str) -> Verdict {
        super::verdict(results, policy, today).unwrap()
    }

    #[test]
    fn records_of_different_subjects_get_no_verdict() {
        let mut other = rec(Outcome::Pass, 50, 100);
        other.subject = "t".into();
        let rs = [rec(Outcome::Pass, 50, 100), other];
        let e = super::verdict(&rs, &strict_1(), "2026-12-06").unwrap_err();
        assert_eq!((e.first.as_str(), e.other.as_str()), ("s", "t"));
    }

    #[test]
    fn the_built_in_policies_parse_and_strict_is_the_default() {
        let s = Policy::builtin("strict@2").unwrap();
        assert_eq!(s, Policy::strict());
        assert_eq!(s.id(), DEFAULT_POLICY);
        assert_eq!(s.hash.len(), 64);
        assert!(!s.is_looser_than_default());
        assert!(strict_1().is_looser_than_default());
        assert_eq!(
            Policy::builtin("nope@1"),
            Err(PolicyError::Unknown("nope@1".into()))
        );
    }

    #[test]
    fn a_policy_enum_written_as_a_table_is_refused() {
        for name in [r#""all-ran""#, r#""unexpired""#, r#""reject""#] {
            let value = name.trim_matches('"');
            let object = format!("{{ {value} = {{}} }}");
            assert!(STRICT_TOML.contains(name), "{name}");
            let text = STRICT_TOML.replacen(name, &object, 1);
            assert!(
                matches!(Policy::parse(&text), Err(PolicyError::Parse(_))),
                "{object}"
            );
        }
    }

    #[test]
    fn standard_is_looser_and_says_so_in_the_line() {
        let standard = Policy::builtin("standard@1").unwrap();
        assert!(standard.is_looser_than_default());
        let v = verdict(&[rec(Outcome::Pass, 50, 100)], &standard, "2026-12-06");
        assert!(v.accept);
        assert!(
            v.to_string().contains("looser than default strict@2"),
            "{v}"
        );
        let strict = verdict(
            &[rec(Outcome::Pass, 50, 100)],
            &Policy::strict(),
            "2026-12-06",
        );
        assert!(!strict.to_string().contains("looser"), "{strict}");
    }

    #[test]
    fn a_loosened_score_section_is_looser_than_default() {
        let strict = include_str!("../policies/strict.toml");
        let cap = "critical_cap = { health_max = 49, min_severity = 90, min_confidence = 70 }";
        let looser = |from: &str, to: &str| {
            assert!(strict.contains(from), "{from}");
            Policy::parse(&strict.replace(from, to))
                .unwrap()
                .is_looser_than(&strict_1())
        };
        assert!(looser("warn_credit = 0.5", "warn_credit = 0.9"));
        assert!(looser(
            "confidence_weighting = true",
            "confidence_weighting = false"
        ));
        assert!(looser(cap, ""));
        assert!(looser("health_max = 49", "health_max = 89"));
        assert!(looser("min_severity = 90", "min_severity = 95"));
        assert!(looser("min_confidence = 70", "min_confidence = 80"));
        // Tightening the same settings is not looser.
        assert!(!looser("warn_credit = 0.5", "warn_credit = 0.2"));
        assert!(!looser("health_max = 49", "health_max = 20"));
        assert!(!looser("min_severity = 90", "min_severity = 80"));
        assert!(!looser("min_confidence = 70", "min_confidence = 50"));
    }

    #[test]
    fn a_checker_that_did_not_run_rejects_under_strict() {
        let rs = [rec(Outcome::Pass, 50, 100), rec(Outcome::Error, 10, 100)];
        let v = verdict(&rs, &strict_1(), "2026-12-06");
        assert!(!v.accept);
        assert!(v.failed().any(|r| r.rule == "required_members"));
        assert_eq!(v.exit_code(), 1);
    }

    /// The policy the engine tests were written for.
    fn strict_1() -> Policy {
        Policy::builtin("strict@1").unwrap()
    }

    fn extending(rest: &str) -> Result<Policy, PolicyError> {
        Policy::parse(&format!(
            "name = \"mine\"\nversion = 1\nextends = \"strict@2\"\n{rest}"
        ))
    }

    #[test]
    fn a_policy_that_extends_changes_only_what_it_names() {
        let same = extending("").unwrap();
        assert_eq!(same.accept, Policy::strict().accept);
        assert_eq!(same.score, Policy::strict().score);
        assert_ne!(same.hash, Policy::strict().hash);
        assert!(same.changes.is_empty() && !same.is_looser_than_default());
        let p = extending(
            "[accept]\nmin_health = 80\nmin_coverage = 90\nmin_checker_health = 90\n[score]\nsuppression_days = { high = 14 }\n",
        )
        .unwrap();
        assert_eq!(p.base.as_deref(), Some("strict@2"));
        assert_eq!(p.accept.min_health, 80);
        assert_eq!(
            p.score.suppression_days.levels().first(),
            Policy::strict().score.suppression_days.levels().first()
        );
        let got: Vec<(&str, bool)> = p
            .changes
            .iter()
            .map(|c| (c.key.as_str(), c.looser))
            .collect();
        assert_eq!(
            got,
            [
                ("accept.min_coverage", false),
                ("accept.min_health", true),
                ("score.suppression_days.high", false),
            ]
        );
        assert!(p.is_looser_than_default());
    }

    #[test]
    fn a_policy_that_extends_is_refused_when_it_cannot_be_read() {
        let typo = extending("[accept]\nmin_helth = 80\n").unwrap_err();
        assert!(typo.to_string().contains("min_helth"), "{typo}");
        extending("[nothing]\n").unwrap_err();
        assert_eq!(
            extending("[accept]\nmin_health = 101\n"),
            Err(PolicyError::Threshold("min_health"))
        );
        assert_eq!(
            Policy::parse("name = \"m\"\nversion = 1\nextends = \"strict@9\"\n"),
            Err(PolicyError::Unknown("strict@9".to_owned()))
        );
        assert_eq!(
            Policy::parse("extends = \"strict@2\"\n"),
            Err(PolicyError::Unnamed)
        );
    }

    /// `strict@1` with extra `[accept]` lines.
    fn requiring(lines: &str) -> Policy {
        Policy::parse(&format!("{STRICT_TOML}{lines}\n")).unwrap()
    }

    /// A passing record of `check` by `checker`.
    fn by(check: &str, checker: &str, outcome: Outcome) -> CheckResult {
        let mut r = rec(outcome, 50, 100);
        r.check = check.into();
        r.checker = Some(checker.into());
        r
    }

    fn members(v: &Verdict) -> &RuleResult {
        v.rules
            .iter()
            .find(|r| r.rule == "required_members")
            .unwrap()
    }

    #[test]
    fn a_required_checker_is_compared_without_its_version() {
        let policy = requiring(r#"required_checkers = ["tool 1.0", "other"]"#);
        let rs = [
            by("a", "tool v2.5.1", Outcome::Pass),
            by("b", "other 3", Outcome::Warn),
        ];
        let v = verdict(&rs, &policy, "2026-12-06");
        assert!(members(&v).ok, "{v}");
        assert_eq!(members(&v).detail, "0 checker(s) did not run");
        let v = verdict(&rs[..1], &policy, "2026-12-06");
        assert!(!v.accept);
        assert_eq!(
            members(&v).detail,
            "0 checker(s) did not run; missing required: checker other"
        );
    }

    #[test]
    fn a_missing_required_check_rejects_and_checkers_are_named_first() {
        let policy = requiring("required_checks = [\"z\", \"a\"]\nrequired_checkers = [\"t\"]");
        let v = verdict(&[rec(Outcome::Pass, 50, 100)], &policy, "2026-12-06");
        assert!(!v.accept);
        assert_eq!(
            members(&v).detail,
            "0 checker(s) did not run; missing required: checker t, check z, check a"
        );
        assert!(!policy.is_looser_than(&strict_1()));
    }

    #[test]
    fn a_required_check_with_no_counted_record_is_missing() {
        let policy = requiring(r#"required_checks = ["a"]"#);
        for outcome in [
            Outcome::Unknown,
            Outcome::Info,
            Outcome::NotApplicable,
            Outcome::Error,
        ] {
            let rs = [rec(Outcome::Pass, 50, 100), by("a", "t", outcome)];
            let v = verdict(&rs, &policy, "2026-12-06");
            assert!(!members(&v).ok, "{outcome}: {v}");
            assert_eq!(
                records_behind("required_members", &rs, &policy, "2026-12-06"),
                [&rs[1]],
                "{outcome}"
            );
        }
    }

    #[test]
    fn a_suppressed_record_counts_as_ran() {
        let policy = requiring(r#"required_checks = ["a"]"#);
        let mut suppressed = by("a", "t", Outcome::Fail);
        suppressed.suppression = Some(crate::record::Suppression {
            why: Some("r".into()),
            added: Some("2026-12-01".into()),
            ..Default::default()
        });
        let v = verdict(&[suppressed], &policy, "2026-12-06");
        assert!(members(&v).ok, "{v}");
    }

    #[test]
    fn any_still_asks_for_the_required_checkers() {
        let text = STRICT_TOML.replace(r#""all-ran""#, r#""any""#);
        let policy = Policy::parse(&format!("{text}required_checkers = [\"t\"]\n")).unwrap();
        let rs = [
            rec(Outcome::Pass, 50, 100),
            by("e", "x", Outcome::Error),
            by("u", "t 1", Outcome::Unknown),
        ];
        let v = verdict(&rs, &policy, "2026-12-06");
        assert!(!members(&v).ok, "{v}");
        assert_eq!(
            records_behind("required_members", &rs, &policy, "2026-12-06"),
            [&rs[1], &rs[2]]
        );
        let ran = [rs[1].clone(), by("p", "t", Outcome::Pass)];
        assert!(members(&verdict(&ran, &policy, "2026-12-06")).ok);
    }

    #[test]
    fn no_counted_result_rejects_under_strict() {
        let v = verdict(&[rec(Outcome::Info, 50, 100)], &strict_1(), "2026-12-06");
        assert!(!v.accept);
        assert!(v.failed().any(|r| r.rule == "unknown_health"));
    }

    #[test]
    fn an_expired_suppression_counts_as_an_active_fail() {
        let mut f = rec(Outcome::Fail, 60, 100);
        f.suppression = Some(crate::record::Suppression {
            why: Some("r".into()),
            added: Some("2026-11-01".into()),
            until: Some("2026-12-01".into()),
            ..Default::default()
        });
        let rs = [
            rec(Outcome::Pass, 60, 100),
            rec(Outcome::Pass, 60, 100),
            rec(Outcome::Pass, 60, 100),
            f,
        ];
        let v = verdict(&rs, &strict_1(), "2026-12-06");
        assert!(v.failed().any(|r| r.rule == "no_fail_at"));
        assert!(v.failed().any(|r| r.rule == "suppressions"));
        // The same records with a suppression that still holds accept.
        let v = verdict(&rs, &strict_1(), "2026-11-30");
        assert!(v.accept, "{v}");
    }

    #[test]
    fn a_suppressed_share_over_the_policy_maximum_rejects() {
        let suppressed = |weight| {
            let mut f = rec(Outcome::Fail, weight, 100);
            f.suppression = Some(crate::record::Suppression {
                why: Some("r".into()),
                added: Some("2026-12-01".into()),
                until: Some("2026-12-31".into()),
                ..Default::default()
            });
            f
        };
        // 30 of 130 weight is suppressed: 23 % (half up).
        let rs = [rec(Outcome::Pass, 100, 100), suppressed(30)];
        let text = STRICT_TOML.replace(
            "unknown_health = \"reject\"",
            "unknown_health = \"reject\"\nmax_suppressed_share = 22",
        );
        let capped = Policy::parse(&text).unwrap();
        let v = verdict(&rs, &capped, "2026-12-06");
        assert_eq!(
            (v.health.suppressed_count, v.health.suppressed_weight_share),
            (1, 23)
        );
        assert!(!v.accept);
        let failed: Vec<_> = v.failed().map(|r| r.rule).collect();
        assert_eq!(failed, ["max_suppressed_share"]);
        assert!(!capped.is_looser_than(&strict_1()));
        // 23 holds; the default policy has no such rule and accepts.
        let at = Policy::parse(&text.replace("= 22", "= 23")).unwrap();
        assert!(verdict(&rs, &at, "2026-12-06").accept);
        let plain = verdict(&rs, &strict_1(), "2026-12-06");
        assert!(plain.accept && plain.rules.len() == 6);
        let over = text.replace("= 22", "= 101");
        assert_eq!(
            Policy::parse(&over),
            Err(PolicyError::Threshold("max_suppressed_share"))
        );
    }

    #[test]
    fn a_checker_floor_is_not_diluted_by_another_checker() {
        let mut rs: Vec<CheckResult> = (0..200).map(|_| by("p", "noisy", Outcome::Pass)).collect();
        rs.push(by("w", "quiet 1.0", Outcome::Warn));
        let policy = requiring("min_checker_health = 90");
        assert!(
            verdict(&rs, &policy, "2026-12-06").accept,
            "a warning alone"
        );
        let mut low = by("f", "quiet 1.0", Outcome::Fail);
        low.weight = 30;
        rs.push(low);
        let plain = verdict(&rs, &strict_1(), "2026-12-06");
        assert!(plain.accept, "{plain}");
        let v = verdict(&rs, &policy, "2026-12-06");
        assert!(!v.accept);
        assert_eq!(
            v.rules.last().map(|r| r.detail.as_str()),
            Some("1 checker(s) below health 90: quiet 31")
        );
        assert_eq!(
            records_behind("min_checker_health", &rs, &policy, "2026-12-06"),
            [&rs[200], &rs[201]]
        );
        assert!(!policy.is_looser_than(&strict_1()));
        assert!(verdict(&rs, &requiring("min_checker_health = 31"), "2026-12-06").accept);
        assert_eq!(
            Policy::parse(&format!("{STRICT_TOML}min_checker_health = 101\n")),
            Err(PolicyError::Threshold("min_checker_health"))
        );
    }

    #[test]
    fn a_policy_shortens_a_suppression_by_severity() {
        let with =
            |days: &str| Policy::parse(&format!("{STRICT_TOML}[score.suppression_days]\n{days}\n"));
        let policy = with("critical = 14\nhigh = 14").unwrap();
        let suppressed = |weight| {
            let mut f = rec(Outcome::Fail, weight, 100);
            f.suppression = Some(crate::record::Suppression {
                why: Some("r".into()),
                added: Some("2026-12-01".into()),
                ..Default::default()
            });
            [rec(Outcome::Pass, 100, 100), f]
        };
        for weight in [70, 90] {
            assert!(verdict(&suppressed(weight), &policy, "2026-12-15").accept);
            let v = verdict(&suppressed(weight), &policy, "2026-12-16");
            assert!(v.failed().any(|r| r.rule == "suppressions"), "{v}");
            assert!(verdict(&suppressed(weight), &strict_1(), "2026-12-16").accept);
        }
        // A level left out keeps the 90 days.
        assert!(verdict(&suppressed(39), &policy, "2027-03-01").accept);
        assert!(!policy.is_looser_than(&strict_1()));
        assert_eq!(with("low = 91"), Err(PolicyError::SuppressionDays(91)));
    }

    #[test]
    fn rejudging_with_the_same_policy_gives_the_same_answer_and_hash() {
        let rs = [rec(Outcome::Pass, 50, 100), rec(Outcome::Fail, 50, 100)];
        let a = verdict(&rs, &strict_1(), "2026-12-06");
        let b = verdict(&rs, &strict_1(), "2026-12-06");
        assert_eq!(a, b);
        assert_eq!(a.policy.hash, strict_1().hash);
    }

    #[test]
    fn a_bad_policy_file_is_refused() {
        assert!(matches!(
            Policy::parse("name = 1"),
            Err(PolicyError::Parse(_))
        ));
        let text = include_str!("../policies/strict.toml")
            .replace("warn_credit = 0.5", "warn_credit = 1.5");
        assert!(matches!(
            Policy::parse(&text),
            Err(PolicyError::WarnCredit(_))
        ));
        let text =
            include_str!("../policies/strict.toml").replace("min_health = 90", "min_health = 190");
        assert_eq!(
            Policy::parse(&text),
            Err(PolicyError::Threshold("min_health"))
        );
    }

    #[test]
    fn a_no_fail_at_bound_above_100_is_refused() {
        let strict = include_str!("../policies/strict.toml");
        for (from, to) in [
            ("min_severity = 40", "min_severity = 101"),
            ("min_confidence = 0 }", "min_confidence = 101 }"),
        ] {
            assert!(strict.contains(from), "{from}");
            assert_eq!(
                Policy::parse(&strict.replace(from, to)),
                Err(PolicyError::Threshold("no_fail_at")),
                "{to}"
            );
        }
    }

    #[test]
    fn a_critical_cap_value_above_100_is_refused() {
        let strict = include_str!("../policies/strict.toml");
        for (from, to) in [
            ("health_max = 49", "health_max = 101"),
            ("min_severity = 90", "min_severity = 101"),
            ("min_confidence = 70", "min_confidence = 101"),
        ] {
            assert!(strict.contains(from), "{from}");
            assert_eq!(
                Policy::parse(&strict.replace(from, to)),
                Err(PolicyError::Threshold("critical_cap")),
                "{to}"
            );
        }
    }

    #[test]
    fn comparing_weights_ignores_only_the_checker_version() {
        let weighted = |key: &str, weight: u8| {
            let text = format!("{STRICT_2_TOML}\n[score.weights.checkers]\n\"{key}\" = {weight}");
            Policy::parse(&text).unwrap()
        };
        let base = weighted("clippy 1.0", 50);
        assert!(!weighted("clippy 2.0", 50).is_looser_than(&base));
        assert!(!weighted("clippy", 50).is_looser_than(&base));
        assert!(weighted("clippy 2.0", 60).is_looser_than(&base));
        assert!(weighted("ruff", 50).is_looser_than(&base));
    }

    #[test]
    fn dropping_a_requirement_or_a_weight_is_looser() {
        let weighted =
            STRICT_TOML.replace("[accept]", "[score.weights.checks]\n\"a\" = 90\n\n[accept]");
        let bases = [
            requiring(r#"required_checkers = ["clippy"]"#),
            requiring(r#"required_checks = ["sec"]"#),
            Policy::parse(&weighted).unwrap(),
        ];
        let plain = requiring("");
        for base in &bases {
            assert!(plain.is_looser_than(base));
        }
        // a checker's version is not part of the requirement
        let versioned = requiring(r#"required_checkers = ["clippy 1.0"]"#);
        assert!(!versioned.is_looser_than(&bases[0]));
    }
}
