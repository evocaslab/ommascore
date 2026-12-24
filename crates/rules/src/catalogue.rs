//! The catalogue: one entry per rule, kept in the code of the tool.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Serialize, Serializer};

/// What a rule rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", content = "detail", rename_all = "lowercase")]
#[schemars(deny_unknown_fields)]
pub enum Basis {
    /// A published source: its link.
    Sourced(&'static str),
    /// A measurement: what was measured.
    Measured(&'static str),
    /// A choice of the authors.
    Judgment,
}

/// Whether the tool can fix a finding of a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Autofix {
    /// The result behaves the same: applied on request.
    Safe,
    /// The result may behave differently: only shown.
    Unsafe,
    /// No automatic fix.
    #[serde(rename = "none")]
    No,
}

impl Autofix {
    /// As the list, the page and the export name it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Unsafe => "unsafe",
            Self::No => "none",
        }
    }
}

/// An input small enough to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum Example {
    /// One text, for a tool that checks single files.
    Text {
        /// The text.
        text: &'static str,
    },
    /// A small file tree, for a tool that checks a folder or a repository.
    Files {
        /// The text of each file by its path.
        #[serde(serialize_with = "as_map")]
        #[schemars(with = "BTreeMap<String, String>")]
        files: &'static [(&'static str, &'static str)],
        /// The arguments of the check command.
        args: &'static [&'static str],
    },
}

impl Example {
    /// One text.
    #[must_use]
    pub const fn text(text: &'static str) -> Self {
        Self::Text { text }
    }

    /// A file tree, checked without arguments.
    #[must_use]
    pub const fn files(files: &'static [(&'static str, &'static str)]) -> Self {
        Self::Files { files, args: &[] }
    }
}

fn as_map<S: Serializer>(
    files: &&'static [(&'static str, &'static str)],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_map(files.iter().copied())
}

/// The catalogue entry of one rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Rule {
    /// Stable, kebab-case, never reused; the `check` of the rule's records.
    #[schemars(regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$"))]
    pub id: &'static str,
    /// A few words.
    #[schemars(length(min = 1))]
    pub name: &'static str,
    /// What it finds.
    #[schemars(length(min = 1))]
    pub what: &'static str,
    /// Why that matters.
    #[schemars(length(min = 1))]
    pub why: &'static str,
    /// An example that raises the rule.
    pub bad: Example,
    /// An example that does not.
    pub good: Example,
    /// What to do about a finding.
    #[schemars(length(min = 1))]
    pub fix: &'static str,
    /// Whether the tool can do it.
    pub autofix: Autofix,
    /// 0 to 100, the `weight` of the rule's records.
    #[schemars(range(min = 0, max = 100))]
    pub weight: u8,
    /// What the rule rests on.
    pub basis: Basis,
    /// The version of the tool that added it.
    #[schemars(length(min = 1))]
    pub since: &'static str,
    /// The keys a config may set for it.
    pub options: &'static [&'static str],
}

/// All rules of one tool.
#[derive(Debug, Clone, Copy)]
pub struct Catalogue {
    /// The name of the tool.
    pub tool: &'static str,
    /// Its version.
    pub version: &'static str,
    /// What every rule id starts with, or `""`; [`Catalogue::find`] also takes an id without it.
    pub prefix: &'static str,
    /// The language of the text examples in the Markdown page.
    pub language: &'static str,
    /// The rules, in report order, [`crate::SKIP_NO_REASON`] and [`crate::SKIP_UNUSED`] included.
    pub rules: &'static [Rule],
}

impl Catalogue {
    /// The entry of a rule, by its id with or without the prefix.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&'static Rule> {
        self.rules
            .iter()
            .find(|rule| rule.id == id || rule.id.strip_prefix(self.prefix) == Some(id))
    }
}
