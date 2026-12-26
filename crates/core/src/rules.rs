//! The documentation of each accept rule, from `rules.md`: the one source of the page and of `explain-rule`.

/// The page: one section, headed by the rule id, for each accept rule.
pub const RULES_DOC: &str = include_str!("../rules.md");

/// Each rule's id and section, in page order.
pub fn rule_docs() -> impl Iterator<Item = (&'static str, &'static str)> {
    RULES_DOC.split("\n## ").skip(1).filter_map(|section| {
        let (heading, body) = section.split_once('\n')?;
        Some((heading.trim_matches('`'), body.trim()))
    })
}

/// The section of one rule.
#[must_use]
pub fn rule_doc(id: &str) -> Option<&'static str> {
    rule_docs()
        .find(|(rule, _)| *rule == id)
        .map(|(_, body)| body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::CheckResult;
    use crate::verdict::{Policy, verdict};

    /// The records of the `json` block after `label`.
    fn example(body: &str, label: &str) -> Vec<CheckResult> {
        let after = body.split_once(label).unwrap().1;
        let block = after.split_once("```json\n").unwrap().1;
        let block = block.split_once("\n```").unwrap().0;
        block
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn every_key_of_the_accept_table_is_documented() {
        let accept = serde_json::to_value(Policy::strict().accept).unwrap();
        let members = rule_doc("required_members").unwrap();
        for key in accept.as_object().unwrap().keys() {
            assert!(
                rule_doc(key).is_some() || members.contains(key.as_str()),
                "no entry for {key}"
            );
        }
    }

    #[test]
    fn every_rule_of_a_verdict_has_an_entry_and_its_examples_hold() {
        let policy = Policy::strict();
        let rules = verdict(&[], &policy, "2026-12-06").unwrap().rules;
        assert_eq!(rule_docs().count(), rules.len());
        for rule in rules {
            let body = rule_doc(rule.rule).unwrap_or_else(|| panic!("no entry for {}", rule.rule));
            for part in ["**Checks:**", "**Why:**", "**Change it:**"] {
                assert!(body.contains(part), "{}: {part}", rule.rule);
            }
            for (label, holds) in [("**Passes:**", true), ("**Fails:**", false)] {
                let judged = verdict(&example(body, label), &policy, "2026-12-06").unwrap();
                let got = judged
                    .rules
                    .iter()
                    .find(|r| r.rule == rule.rule)
                    .unwrap()
                    .ok;
                assert_eq!(got, holds, "{}: {label}", rule.rule);
            }
        }
    }
}
