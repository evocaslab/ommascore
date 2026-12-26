//! The catalogue as data, `rule-catalogue/1`: what `rules --format json` prints.

use schemars::JsonSchema;
use serde::Serialize;

use crate::{Catalogue, Policy, Rule};

/// The schema id written into every export and into `schema/rule-catalogue-1.schema.json`.
pub const CATALOGUE_SCHEMA_ID: &str = "rule-catalogue/1";

/// The rules of one tool and what the config makes of them (`rule-catalogue/1`).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Export {
    /// Always `rule-catalogue/1`.
    #[schemars(extend("const" = CATALOGUE_SCHEMA_ID))]
    pub schema: &'static str,
    /// The name of the tool.
    #[schemars(length(min = 1))]
    pub tool: &'static str,
    /// Its version.
    #[schemars(length(min = 1))]
    pub version: &'static str,
    /// The rules, in report order.
    pub rules: Vec<ExportedRule>,
    /// The checks outside the catalogue that the config names, such as those of another tool.
    pub outside: Vec<ExportedOutside>,
}

/// One rule: its catalogue entry, and what the config of this run makes of it.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(
    deny_unknown_fields,
    extend("if" = {"properties": {"on": {"const": false}}}, "then" = {"required": ["reason"]}),
    extend("dependentRequired" = {"paths": ["reason"]})
)]
pub struct ExportedRule {
    /// The catalogue entry.
    #[serde(flatten)]
    pub rule: Rule,
    /// What the config makes of it.
    #[serde(flatten)]
    pub state: RuleState,
}

/// A check outside the catalogue, and what the config of this run makes of it.
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[schemars(
    deny_unknown_fields,
    extend("if" = {"properties": {"on": {"const": false}}}, "then" = {"required": ["reason"]}),
    extend("dependentRequired" = {"paths": ["reason"]})
)]
pub struct ExportedOutside {
    /// The id the config uses.
    #[schemars(length(min = 1))]
    pub id: String,
    /// What the config makes of it.
    #[serde(flatten)]
    pub state: RuleState,
}

/// What the config makes of a rule. A setting without a reason does not apply, so it is not here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RuleState {
    /// Whether the rule runs.
    pub on: bool,
    /// Why it is off or limited to some paths.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String", length(min = 1))]
    pub reason: Option<String>,
    /// The paths it is limited to; left out when it looks at all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(min = 1))]
    pub paths: Vec<String>,
    /// The paths whose findings the config skips; left out when there are none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(min = 1))]
    pub skips: Vec<ExportedSkip>,
}

/// A skip of the config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct ExportedSkip {
    /// The paths: `*` matches within one folder, `**` across folders.
    pub path: String,
    /// Why.
    #[schemars(length(min = 1))]
    pub reason: String,
    /// The day it was added, as the config says it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String")]
    pub added: Option<String>,
}

fn state(policy: &Policy, id: &str) -> RuleState {
    let off = policy.off(id);
    let limits = policy.limits(id).filter(|_| off.is_none());
    let skips = policy.path_skips(id).map(|(skip, reason)| ExportedSkip {
        path: skip.path.clone(),
        reason: reason.to_owned(),
        added: skip.added.clone(),
    });
    RuleState {
        on: off.is_none(),
        reason: off
            .or_else(|| limits.map(|(_, reason)| reason))
            .map(str::to_owned),
        paths: limits.map_or_else(Vec::new, |(paths, _)| paths.to_vec()),
        skips: skips.collect(),
    }
}

impl Catalogue {
    /// The rules as data; [`Policy::default`] has them all on.
    #[must_use]
    pub fn export(&self, policy: &Policy) -> Export {
        let rules = self.rules.iter().map(|&rule| ExportedRule {
            rule,
            state: state(policy, rule.id),
        });
        let outsiders = policy.outsiders(self).into_iter();
        let outside = outsiders.map(|id| ExportedOutside {
            id: id.to_owned(),
            state: state(policy, id),
        });
        Export {
            schema: CATALOGUE_SCHEMA_ID,
            tool: self.tool,
            version: self.version,
            rules: rules.collect(),
            outside: outside.collect(),
        }
    }
}
