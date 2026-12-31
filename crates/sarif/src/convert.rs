//! The mapping itself. The log is read as plain JSON: SARIF has hundreds of optional fields and tools add their own,
//! so only the fields used here are looked at, and each of those is checked for its type.

use std::collections::HashSet;

use ommascore_core::{CheckResult, Outcome, Part, PartKind, SCHEMA_ID_2};
use serde_json::Value;

/// The only SARIF version read.
const VERSION: &str = "2.1.0";
/// The weight of a record about a whole run (no results, a broken tool): high, so it is not drowned by passes.
const RUN_WEIGHT: u8 = 80;
/// Confidence when the tool states none.
const DEFAULT_CONFIDENCE: u8 = 70;
/// The longest evidence line, in characters.
const EVIDENCE_CHARS: usize = 200;

/// How to convert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The `subject` of every record.
    pub subject: String,
    /// Count each rule a tool lists and reported nothing for as a pass. Off unless the caller knows the tool lists
    /// the rules it ran: many tools list every rule they have, or only the ones that hit.
    pub listed_rules_pass: bool,
    /// Write `check-result/2`: the line is `location` and the part the file, and `finding`, `fix` and `url` are filled
    /// where the log states them. Only for a consumer that reads version 2.
    pub version_2: bool,
}

/// Why a log gives no records at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    /// The text is not JSON.
    #[error("not JSON: {0}")]
    Json(String),
    /// `version` is not the one read.
    #[error("not SARIF {VERSION}: version is {0}")]
    Version(String),
    /// There is no run, so nothing was checked.
    #[error("no runs: nothing was checked")]
    NoRuns,
    /// The subject is blank.
    #[error("the subject is empty")]
    Subject,
}

/// Turn a SARIF log into records, in the order of its runs and results.
///
/// # Errors
/// [`ConvertError`] when the log as a whole cannot be read; there are no records then.
pub fn convert(log: &str, options: &Options) -> Result<Vec<CheckResult>, ConvertError> {
    if options.subject.trim().is_empty() {
        return Err(ConvertError::Subject);
    }
    let log: Value = serde_json::from_str(log).map_err(|e| ConvertError::Json(e.to_string()))?;
    if log["version"].as_str() != Some(VERSION) {
        return Err(ConvertError::Version(log["version"].to_string()));
    }
    let runs = log["runs"]
        .as_array()
        .filter(|runs| !runs.is_empty())
        .ok_or(ConvertError::NoRuns)?;
    Ok(runs
        .iter()
        .flat_map(|run| Run::new(run, options).records(options.listed_rules_pass))
        .collect())
}

/// One entry of `runs`.
struct Run<'a> {
    json: &'a Value,
    subject: &'a str,
    checker: Option<String>,
    version_2: bool,
}

impl<'a> Run<'a> {
    fn new(json: &'a Value, options: &'a Options) -> Self {
        let driver = &json["tool"]["driver"];
        let checker = driver["name"].as_str().map(|name| {
            driver["version"]
                .as_str()
                .or_else(|| driver["semanticVersion"].as_str())
                .map_or_else(|| name.to_owned(), |v| format!("{name} {v}"))
        });
        Self {
            json,
            subject: &options.subject,
            checker,
            version_2: options.version_2,
        }
    }

    fn record(&self, check: &str, outcome: Outcome, weight: u8, confidence: u8) -> CheckResult {
        CheckResult {
            schema: self.version_2.then(|| SCHEMA_ID_2.to_owned()),
            finding: None,
            location: None,
            fix: None,
            url: None,
            subject: self.subject.to_owned(),
            check: check.to_owned(),
            checker: self.checker.clone(),
            outcome,
            weight,
            confidence,
            evidence: None,
            part: None,
            suppression: None,
        }
    }

    /// Say which part, and in version 2 which line of it, a record is about.
    fn place(&self, record: &mut CheckResult, result: &Value) {
        let (part, location) = part(result, self.version_2);
        record.part = part;
        record.location = location;
    }

    /// A record about the run itself.
    fn about_run(&self, check: &str, outcome: Outcome, why: &str) -> CheckResult {
        let mut r = self.record(check, outcome, RUN_WEIGHT, 100);
        r.evidence = Some(one_line(why));
        r
    }

    fn records(&self, listed_rules_pass: bool) -> Vec<CheckResult> {
        let mut out = self.tool_failures();
        let tool_ok = out.is_empty();
        let Some(results) = self.json["results"].as_array() else {
            out.push(self.about_run(
                "sarif.run",
                Outcome::Error,
                "the run has no results array: the tool did not finish",
            ));
            return out;
        };
        out.extend(results.iter().map(|result| self.result(result)));
        // A result that could not be read may belong to any rule, so no rule is known to be quiet.
        let all_read = out.iter().all(|r| r.outcome != Outcome::Error);
        let passes = if listed_rules_pass && all_read {
            self.quiet_rules(results)
        } else {
            Vec::new()
        };
        if results.is_empty() && passes.is_empty() && tool_ok {
            out.push(self.about_run(
                "sarif.no-results",
                Outcome::Unknown,
                "the run reports no results, which does not say that anything was checked",
            ));
        }
        out.extend(passes);
        out
    }

    /// What the invocations say went wrong.
    fn tool_failures(&self) -> Vec<CheckResult> {
        let mut out = Vec::new();
        for invocation in list(&self.json["invocations"]) {
            if invocation["executionSuccessful"] == Value::Bool(false) {
                out.push(self.about_run(
                    "sarif.run",
                    Outcome::Error,
                    "the tool says its execution was not successful",
                ));
            }
            for key in [
                "toolExecutionNotifications",
                "toolConfigurationNotifications",
            ] {
                for note in list(&invocation[key]) {
                    if note["level"].as_str() == Some("error") {
                        let text = note["message"]["text"].as_str().unwrap_or("no message");
                        out.push(self.about_run("sarif.notification", Outcome::Error, text));
                    }
                }
            }
        }
        out
    }

    /// The rules of the driver and of every extension.
    fn all_rules(&self) -> impl Iterator<Item = &'a Value> {
        let tool = &self.json["tool"];
        std::iter::once(&tool["driver"])
            .chain(list(&tool["extensions"]))
            .flat_map(|component| list(&component["rules"]))
    }

    /// The rule a result points at: by index in the driver or an extension, else by id. A hierarchical `ruleId`
    /// (`CA1000/1`) tries the exact id first and then drops trailing `/component` parts.
    fn rule_of(&self, result: &Value) -> Option<&'a Value> {
        let tool = &self.json["tool"];
        let component = result["rule"]["toolComponent"]["index"]
            .as_u64()
            .and_then(|i| tool["extensions"].get(usize::try_from(i).ok()?))
            .unwrap_or_else(|| &tool["driver"]);
        let by_index = result["ruleIndex"]
            .as_u64()
            .or_else(|| result["rule"]["index"].as_u64())
            .and_then(|i| component["rules"].get(usize::try_from(i).ok()?));
        let id = result["ruleId"]
            .as_str()
            .or_else(|| result["rule"]["id"].as_str());
        let Some(id) = id else {
            return by_index;
        };
        rule_id_prefixes(id).find_map(|candidate| {
            by_index
                .filter(|rule| rule["id"].as_str() == Some(candidate))
                .or_else(|| {
                    self.all_rules()
                        .find(|rule| rule["id"].as_str() == Some(candidate))
                })
        })
    }

    /// One result. Anything that cannot be read gives an `error` record, never a guess.
    fn result(&self, result: &Value) -> CheckResult {
        let rule = self.rule_of(result);
        let id = result["ruleId"]
            .as_str()
            .or_else(|| result["rule"]["id"].as_str())
            .or_else(|| rule.and_then(|r| r["id"].as_str()))
            .filter(|id| !id.trim().is_empty());
        let Some(id) = id else {
            return self.about_run(
                "sarif.unreadable-result",
                Outcome::Error,
                &format!("a result names no rule: {}", message(result, None)),
            );
        };
        match self.judged(id, result, rule) {
            Ok(record) => record,
            Err(why) => {
                let mut r = self.about_run(id, Outcome::Error, &format!("unreadable: {why}"));
                self.place(&mut r, result);
                r
            }
        }
    }

    fn judged(
        &self,
        id: &str,
        result: &Value,
        rule: Option<&Value>,
    ) -> Result<CheckResult, String> {
        let properties = &result["properties"];
        let rule_properties = rule.map_or(&Value::Null, |r| &r["properties"]);
        let security = match security_weight(properties)? {
            Some(w) => Some(w),
            None => security_weight(rule_properties)?,
        };
        let rule_level = level(rule.map_or(&Value::Null, |r| &r["defaultConfiguration"]["level"]))?;
        let kind = text(&result["kind"], "kind")?.unwrap_or("fail");
        let by_level = |l: Level| security.unwrap_or_else(|| l.weight());
        let (mut outcome, mut weight) = match kind {
            "fail" => {
                let found = level(&result["level"])?
                    .or(rule_level)
                    .unwrap_or(Level::Warning);
                (found.outcome(security), by_level(found))
            }
            "pass" => (
                Outcome::Pass,
                by_level(rule_level.unwrap_or(Level::Warning)),
            ),
            "open" | "review" => (
                Outcome::Unknown,
                by_level(rule_level.unwrap_or(Level::Warning)),
            ),
            "informational" => (Outcome::Info, 0),
            "notApplicable" => (Outcome::NotApplicable, 0),
            other => return Err(format!("unknown kind {other:?}")),
        };
        if let Some(w) = percent(&properties["severity"], "properties.severity")? {
            weight = w;
        }
        // A producer of ours says which of its passes are optional practices and which fails are minor.
        match (properties["outcome"].as_str(), outcome) {
            (Some("good"), Outcome::Pass) => outcome = Outcome::Good,
            (Some("warn"), Outcome::Fail) => outcome = Outcome::Warn,
            _ => {}
        }
        let confidence = match percent(&properties["confidence"], "properties.confidence")? {
            Some(c) => c,
            None => precision(rule_properties),
        };
        let mut evidence = message(result, rule);
        if result["baselineState"].as_str() == Some("absent") {
            outcome = Outcome::Info;
            evidence = format!("gone since the baseline: {evidence}");
        }
        if list(&result["suppressions"]).next().is_some() {
            // A SARIF suppression has no start date, so it cannot hold here; the record counts as its outcome.
            evidence = format!("suppressed in the log, counted: {evidence}");
        }
        let mut record = self.record(id, outcome, weight, confidence);
        record.evidence = Some(one_line(&evidence)).filter(|e| !e.is_empty());
        self.place(&mut record, result);
        if self.version_2 {
            record.finding = fingerprint(result);
            record.fix = text_line(&result["fixes"][0]["description"]["text"]);
            record.url = text_line(rule.map_or(&Value::Null, |r| &r["helpUri"]));
        }
        Ok(record)
    }

    /// A pass for each listed rule, switched on, that no result names.
    fn quiet_rules(&self, results: &[Value]) -> Vec<CheckResult> {
        let hit: HashSet<&str> = results
            .iter()
            .filter_map(|r| {
                self.rule_of(r)
                    .and_then(|rule| rule["id"].as_str())
                    .or_else(|| r["ruleId"].as_str())
                    .or_else(|| r["rule"]["id"].as_str())
            })
            .collect();
        self.all_rules()
            .filter(|rule| rule["defaultConfiguration"]["enabled"] != Value::Bool(false))
            .filter_map(|rule| {
                let id = rule["id"].as_str().filter(|id| !id.trim().is_empty())?;
                if hit.contains(id) {
                    return None;
                }
                let found = level(&rule["defaultConfiguration"]["level"])
                    .ok()?
                    .unwrap_or(Level::Warning);
                let weight = security_weight(&rule["properties"])
                    .ok()?
                    .unwrap_or_else(|| found.weight());
                let mut r = self.record(id, Outcome::Pass, weight, precision(&rule["properties"]));
                r.evidence = Some("listed by the tool, no result".to_owned());
                Some(r)
            })
            .collect()
    }
}

/// A SARIF `level`.
#[derive(Debug, Clone, Copy)]
enum Level {
    Error,
    Warning,
    Note,
    None,
}

impl Level {
    const fn weight(self) -> u8 {
        match self {
            Self::Error => 80,
            Self::Warning => 55,
            Self::Note => 25,
            Self::None => 0,
        }
    }

    /// The outcome of a result of kind `fail`. A security severity makes even a note or a `none` a finding.
    const fn outcome(self, security: Option<u8>) -> Outcome {
        match self {
            Self::Error | Self::Warning => Outcome::Fail,
            Self::Note => Outcome::Warn,
            Self::None if security.is_some() => Outcome::Warn,
            Self::None => Outcome::Info,
        }
    }
}

/// A SARIF `ruleId` and its hierarchical parents, most specific first (`a/b/c`, `a/b`, `a`).
fn rule_id_prefixes(id: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(id), |current| {
        current
            .rsplit_once('/')
            .map(|(prefix, _)| prefix)
            .filter(|prefix| !prefix.is_empty())
    })
}

/// The items of an array; anything else is empty.
fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// A string field that may be absent.
fn text<'v>(value: &'v Value, name: &str) -> Result<Option<&'v str>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s)),
        other => Err(format!("{name} {other} is not a string")),
    }
}

fn level(value: &Value) -> Result<Option<Level>, String> {
    text(value, "level")?
        .map(|l| match l {
            "error" => Ok(Level::Error),
            "warning" => Ok(Level::Warning),
            "note" => Ok(Level::Note),
            "none" => Ok(Level::None),
            other => Err(format!("unknown level {other:?}")),
        })
        .transpose()
}

/// A whole number 0-100 that may be absent.
fn percent(value: &Value, name: &str) -> Result<Option<u8>, String> {
    if value.is_null() {
        return Ok(None);
    }
    value
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .filter(|n| *n <= 100)
        .map(Some)
        .ok_or_else(|| format!("{name} {value} is not a whole number from 0 to 100"))
}

/// `security-severity` (0.0 to 10.0, a string or a number) as a weight; 0 and absent say nothing.
fn security_weight(properties: &Value) -> Result<Option<u8>, String> {
    let value = &properties["security-severity"];
    if value.is_null() {
        return Ok(None);
    }
    let score = value
        .as_f64()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse().ok()))
        .filter(|n| (0.0..=10.0).contains(n))
        .ok_or_else(|| format!("security-severity {value} is not a number from 0 to 10"))?;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "0.0 to 10.0 was checked just above"
    )]
    let weight = (score * 10.0).round() as u8;
    Ok((weight > 0).then_some(weight))
}

/// The confidence a rule's `precision` stands for.
fn precision(rule_properties: &Value) -> u8 {
    match rule_properties["precision"].as_str() {
        Some("very-high") => 95,
        Some("high") => 80,
        Some("medium") => 65,
        Some("low") => 35,
        _ => DEFAULT_CONFIDENCE,
    }
}

/// The message of a result: its text, else the rule's message string, else the rule's short description.
fn message(result: &Value, rule: Option<&Value>) -> String {
    let message = &result["message"];
    message["text"]
        .as_str()
        .or_else(|| {
            let id = message["id"].as_str()?;
            rule?["messageStrings"][id]["text"].as_str()
        })
        .or_else(|| rule?["shortDescription"]["text"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// The first line, cut to [`EVIDENCE_CHARS`].
fn one_line(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(EVIDENCE_CHARS)
        .collect()
}

/// A string as one line, none when absent or blank.
fn text_line(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(one_line)
        .filter(|t| !t.trim().is_empty())
}

/// An id of the finding that stays when lines move: the tool's fingerprints, else the line hash `CodeQL` writes.
fn fingerprint(result: &Value) -> Option<String> {
    result["fingerprints"]
        .as_object()
        .and_then(|all| all.values().find_map(text_line))
        .or_else(|| text_line(&result["partialFingerprints"]["primaryLocationLineHash"]))
}

/// The file of the first location, else its first logical package. In version 2 the line is the second value instead
/// of a part of the id.
fn part(result: &Value, version_2: bool) -> (Option<Part>, Option<String>) {
    let location = &result["locations"][0];
    let uri = location["physicalLocation"]["artifactLocation"]["uri"].as_str();
    if let Some(uri) = uri {
        let path = uri.strip_prefix("file://").unwrap_or(uri);
        let path = path.strip_prefix("./").unwrap_or(path);
        let line = location["physicalLocation"]["region"]["startLine"].as_u64();
        let at = line.map(|l| format!("{path}:{l}"));
        let (id, location) = if version_2 {
            (path.to_owned(), at)
        } else {
            (at.unwrap_or_else(|| path.to_owned()), None)
        };
        let part = Part {
            kind: PartKind::File,
            id,
            parent: None,
        };
        return (Some(part), location);
    }
    let package = list(&location["logicalLocations"])
        .find(|l| l["kind"].as_str() == Some("package"))
        .and_then(|p| {
            p["fullyQualifiedName"]
                .as_str()
                .or_else(|| p["name"].as_str())
        })
        .map(|id| Part {
            kind: PartKind::Dependency,
            id: id.to_owned(),
            parent: None,
        });
    (package, None)
}
