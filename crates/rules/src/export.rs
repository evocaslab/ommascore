//! The catalogue as data, `rule-catalogue/1`: what `rules --format json` prints.

use schemars::JsonSchema;
use serde::Serialize;

use crate::{Catalogue, Policy, Rule};

/// The schema id written into every export and into `schema/rule-catalogue-1.schema.json`.
pub const CATALOGUE_SCHEMA_ID: &str = "rule-catalogue/1";

/// The rules of one tool and whether each is on (`rule-catalogue/1`).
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
    /// Whether the rule runs.
    pub on: bool,
    /// Why it is off or limited to some paths.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String", length(min = 1))]
    pub reason: Option<String>,
    /// The paths it is limited to; left out when it looks at all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
}

impl Catalogue {
    /// The rules as data; [`Policy::default`] has them all on.
    #[must_use]
    pub fn export(&self, policy: &Policy) -> Export {
        let rules = self
            .rules
            .iter()
            .map(|&rule| {
                let off = policy.off(rule.id);
                let limits = policy.limits(rule.id).filter(|_| off.is_none());
                ExportedRule {
                    rule,
                    on: off.is_none(),
                    reason: off
                        .or_else(|| limits.map(|(_, reason)| reason))
                        .map(str::to_owned),
                    paths: limits.map_or_else(Vec::new, |(paths, _)| paths.to_vec()),
                }
            })
            .collect();
        Export {
            schema: CATALOGUE_SCHEMA_ID,
            tool: self.tool,
            version: self.version,
            rules,
        }
    }
}
