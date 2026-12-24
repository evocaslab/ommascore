//! The config file. Every rule is on unless it says otherwise, and unknown keys are errors.

use std::collections::BTreeMap;

use serde::Deserialize;

/// A config or a skip that cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// Not TOML, or an unknown key.
    #[error("{0}")]
    Read(#[from] toml::de::Error),
    /// A rule id nobody knows.
    #[error("unknown rule id `{0}`")]
    UnknownRule(String),
    /// One of the two rules about skips: nothing narrows them.
    #[error("rule `{0}` is about skips, so it cannot be set, turned off or skipped")]
    SkipRule(String),
    /// A rule with two entries, by its id and by its short name.
    #[error("rule `{0}` is set twice, by its id and by its short name")]
    SetTwice(String),
    /// An option the rule does not have.
    #[error("rule `{rule}` has no option `{option}`")]
    UnknownOption {
        /// The rule.
        rule: String,
        /// The key.
        option: String,
    },
}

/// The settings of one rule.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleConfig {
    /// `false` turns the rule off.
    pub enabled: Option<bool>,
    /// Why it is off or limited.
    pub reason: Option<String>,
    /// The paths it looks at; all when empty.
    #[serde(default)]
    pub paths: Vec<String>,
    /// Its options.
    #[serde(default)]
    pub options: BTreeMap<String, Vec<String>>,
}

/// A skip of one rule for some paths.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathSkip {
    /// The rule.
    pub rule: String,
    /// The paths: `*` matches within one folder, `**` across folders.
    pub path: String,
    /// Why.
    pub reason: Option<String>,
    /// The day it was added (`YYYY-MM-DD`).
    pub added: Option<String>,
}

/// The rule settings of a tool: its whole config file, or a part that the tool fills in itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Per rule.
    #[serde(default)]
    pub rules: BTreeMap<String, RuleConfig>,
    /// Per path.
    #[serde(default)]
    pub skip: Vec<PathSkip>,
}

impl Config {
    /// Read the text of a config file. The rules and options it names are checked by [`crate::Policy::new`].
    ///
    /// # Errors
    ///
    /// [`ConfigError::Read`] for bad TOML or an unknown key.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        Ok(toml::from_str(text)?)
    }
}
