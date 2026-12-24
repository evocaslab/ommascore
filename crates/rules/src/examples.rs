//! For the tests of a tool: does its catalogue tell the truth?

use crate::{Autofix, Basis, Catalogue, Example, Rule, SKIP_NO_REASON, SKIP_UNUSED};

/// What is wrong with a catalogue, one line each; a tool asserts in a test that this is empty.
///
/// - `load` makes the input of the tool from an example: a text, a folder.
/// - `raised` gives the ids of the rules that an input breaks, those about skips included.
/// - `fix` applies the safe fixes; `T::clone` for a tool that has none.
///
/// Each `bad` example must raise its rule and each `good` one must not. A second fix must change nothing. The fix of
/// a `bad` example must end the finding of a rule with [`Autofix::Safe`] and of no other rule, and an example that
/// raises nothing must stay as it is. The entries themselves are checked too: unique kebab-case ids with the prefix,
/// texts, weights, links, and the two rules about skips.
pub fn example_problems<T: PartialEq>(
    catalogue: &Catalogue,
    load: impl Fn(&Example) -> T,
    raised: impl Fn(&T) -> Vec<String>,
    fix: impl Fn(&T) -> T,
) -> Vec<String> {
    let mut problems = entry_problems(catalogue);
    for rule in catalogue.rules {
        let breaks_it = |input: &T| {
            raised(input)
                .iter()
                .any(|id| catalogue.find(id).is_some_and(|found| found.id == rule.id))
        };
        let mut say = |what: &str| problems.push(format!("{}: {what}", rule.id));
        let (bad, good) = (load(&rule.bad), load(&rule.good));
        if !breaks_it(&bad) {
            say("the bad example does not raise it");
        }
        if breaks_it(&good) {
            say("the good example raises it");
        }
        let (fixed_bad, fixed_good) = (fix(&bad), fix(&good));
        if fix(&fixed_bad) != fixed_bad {
            say("a second fix of the bad example changes it again");
        }
        if fix(&fixed_good) != fixed_good {
            say("a second fix of the good example changes it again");
        }
        if fixed_good != good && raised(&good).is_empty() {
            say("a fix changes the good example, which raises nothing");
        }
        match (rule.autofix, breaks_it(&fixed_bad)) {
            (Autofix::Safe, true) => say("the safe fix does not end the finding"),
            (Autofix::Unsafe | Autofix::No, false) if fixed_bad != bad => {
                say("a fix ends the finding, but the entry promises no safe fix");
            }
            _ => {}
        }
    }
    problems
}

fn is_kebab(id: &str) -> bool {
    id.split('-').all(|word| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

fn entry_problems(catalogue: &Catalogue) -> Vec<String> {
    let mut problems = Vec::new();
    for id in [SKIP_NO_REASON, SKIP_UNUSED] {
        if catalogue.find(id).is_none() {
            problems.push(format!("{id}: no entry"));
        }
    }
    for (index, rule) in catalogue.rules.iter().enumerate() {
        let mut say = |what: &str| problems.push(format!("{}: {what}", rule.id));
        if !is_kebab(rule.id) || !rule.id.starts_with(catalogue.prefix) {
            say("the id is not kebab-case with the prefix of the catalogue");
        }
        let mut before = catalogue.rules.iter().take(index);
        if before.any(|other| other.id == rule.id) {
            say("the id is used twice");
        }
        if rule.weight > 100 {
            say("the weight is above 100");
        }
        if texts(rule).iter().any(|text| text.trim().is_empty()) {
            say("a text is empty");
        }
        if matches!(rule.basis, Basis::Sourced(link) if !link.starts_with("https://")) {
            say("the source is not an https link");
        }
    }
    problems
}

const fn texts(rule: &Rule) -> [&'static str; 6] {
    let basis = match rule.basis {
        Basis::Sourced(detail) | Basis::Measured(detail) => detail,
        Basis::Judgment => "judgment",
    };
    [rule.name, rule.what, rule.why, rule.fix, rule.since, basis]
}
