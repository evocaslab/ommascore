//! One HTML page from a verdict, for a person: accepted or not, why, and what to do next.
//!
//! The page is one file with no script and no request. Layout is in `templates/`, wording in `texts/`; this file
//! only sorts the records into groups. A record without an answer (`unknown`, `error`) never gets into "passed".

use minijinja::syntax::SyntaxConfig;
use minijinja::value::Serde;
use minijinja::{AutoEscape, Environment, UndefinedBehavior};
use ommascore_core::{
    CheckResult, Decision, MixedSubjects, Outcome, Policy, Report, minimal_fix, report,
};
use serde_json::{Value, json};

/// The layout every report shares: the style, the policy against scripts and requests, the empty blocks.
pub const SHELL: &str = include_str!("../templates/shell.html");
/// The pieces of a report: a text of a checked project, a card of a record.
pub const PARTS: &str = include_str!("../templates/parts.html");
const VERDICT: &str = include_str!("../templates/verdict.html");
const ENGLISH: &str = include_str!("../texts/en.json");

/// How many checks the first screen names; all of them follow below it.
const SHOWN: usize = 3;

/// Why there is no page.
#[derive(Debug, thiserror::Error)]
pub enum PageError {
    /// The records name more than one subject: there is no verdict.
    #[error(transparent)]
    Subjects(#[from] MixedSubjects),
    /// The template and the data do not fit.
    #[error("page: {0}")]
    Template(#[from] minijinja::Error),
    /// The texts or the report are not the JSON the page needs.
    #[error("page: {0}")]
    Json(#[from] serde_json::Error),
}

/// Where a record stands on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Todo,
    Problems,
    NotRun,
    SetAside,
    Passed,
    Notes,
}

impl Group {
    /// The name in the texts, the colour, and whether it is shown without a click.
    const ALL: [(Self, &'static str, &'static str, bool); 6] = [
        (Self::Todo, "todo", "bad", true),
        (Self::Problems, "problems", "bad", true),
        (Self::NotRun, "not_run", "open", true),
        (Self::SetAside, "set_aside", "open", false),
        (Self::Passed, "passed", "good", false),
        (Self::Notes, "notes", "quiet", false),
    ];

    const fn of(outcome: Outcome, set_aside: bool, needed: bool) -> Self {
        if needed {
            return Self::Todo;
        }
        match outcome {
            Outcome::Info | Outcome::NotApplicable => Self::Notes,
            _ if set_aside => Self::SetAside,
            Outcome::Pass | Outcome::Good => Self::Passed,
            Outcome::Fail | Outcome::Warn => Self::Problems,
            Outcome::Unknown | Outcome::Error => Self::NotRun,
        }
    }
}

/// The one sentence under "do this next".
fn next_step(t: &Value, r: &Report, fix: Option<&[usize]>, unanswered: bool) -> String {
    let key = match (r.verdict, fix) {
        (Decision::Accept, _) if unanswered => "next_open",
        (Decision::Accept, _) => "next_none",
        (Decision::Reject, None) => "next_missing",
        (Decision::Reject, Some([_])) => "next_one",
        (Decision::Reject, Some(f)) if f.len() > SHOWN => "next_more",
        (Decision::Reject, Some(_)) => "next_many",
    };
    let count = fix.map_or(0, <[usize]>::len).to_string();
    t[key]
        .as_str()
        .unwrap_or(key)
        .replace("{n}", &count)
        .replace("{shown}", &SHOWN.to_string())
}

/// Judge `results` by `policy` on `today` (`YYYY-MM-DD`) and write the page.
///
/// # Errors
/// [`PageError`] when the records name more than one subject.
pub fn page(results: &[CheckResult], policy: &Policy, today: &str) -> Result<String, PageError> {
    let judged = report(results, policy, today)?;
    let fix = minimal_fix(results, policy, today)?;
    let t: Value = serde_json::from_str(ENGLISH)?;

    let place = |(i, r): (usize, &CheckResult)| {
        let needed = fix.as_ref().is_some_and(|f| f.contains(&i));
        Group::of(r.outcome, policy.score.suppresses(r, today), needed)
    };
    let places: Vec<Group> = results.iter().enumerate().map(place).collect();
    let groups: Vec<Value> = Group::ALL
        .iter()
        .filter(|(group, ..)| places.contains(group))
        .map(|(group, name, tone, open)| {
            let records: Vec<&CheckResult> = results
                .iter()
                .zip(&places)
                .filter_map(|(r, p)| (p == group).then_some(r))
                .collect();
            let text = &t["groups"][*name];
            json!({"title": text["title"], "text": text["text"], "tone": tone, "open": open, "records": records})
        })
        .collect();

    // What is still to do keeps its own kind in the counts: a broken checker to fix has given no answer either.
    let kinds: Vec<Group> = results
        .iter()
        .map(|r| Group::of(r.outcome, policy.score.suppresses(r, today), false))
        .collect();
    let counts: Vec<Value> = Group::ALL
        .iter()
        .filter(|(_, name, ..)| !t["counts"][*name].is_null())
        .map(|(group, name, tone, _)| {
            let count = kinds.iter().filter(|k| *k == group).count();
            json!({"count": count, "text": t["counts"][*name], "tone": if count == 0 { "quiet" } else { tone }})
        })
        .collect();

    let todo: Vec<&CheckResult> = results
        .iter()
        .zip(&places)
        .filter_map(|(r, p)| (*p == Group::Todo).then_some(r))
        .take(SHOWN)
        .collect();
    let unanswered = kinds.contains(&Group::NotRun);
    let (headline, tone) = match judged.verdict {
        Decision::Reject => ("rejected", "bad"),
        Decision::Accept if unanswered => ("accepted_open", "open"),
        Decision::Accept => ("accepted", "good"),
    };
    let data = json!({
        "lang": "en",
        "subject": judged.subject.as_deref().map_or_else(|| t["no_subject"].clone(), Value::from),
        "headline": t[headline],
        "tone": tone,
        "next": next_step(&t, &judged, fix.as_deref(), unanswered),
        "todo": todo,
        "counts": counts,
        "groups": groups,
        "report": judged,
        "t": t,
    });

    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| AutoEscape::Html);
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_syntax(
        SyntaxConfig::builder()
            .trim_blocks(true)
            .lstrip_blocks(true)
            .build()?,
    );
    env.add_template("shell.html", SHELL)?;
    env.add_template("parts.html", PARTS)?;
    env.add_template("verdict.html", VERDICT)?;
    Ok(env.get_template("verdict.html")?.render(Serde(data))?)
}
