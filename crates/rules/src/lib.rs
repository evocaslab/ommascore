//! `ommascore-rules`: what every checker needs around its own rules, by `docs/rule-shape.md`.
//!
//! A tool keeps its rules, its parsers and its fixes. This crate has the rest:
//!
//! - [`Catalogue`] and [`Rule`]: one entry per rule; the rule list, `explain`, the Markdown page and the
//!   `rule-catalogue/1` export are read from it.
//! - [`Config`] and [`Policy`]: every rule is on until a config or a skip with a reason narrows it; a skip without a
//!   reason, or one that matches nothing, is a [`Problem`].
//! - [`Records`]: findings, skips and silent rules as `check-result/1` records.
//! - [`Change`]: the diff and the atomic write of a fixed file.
//! - [`example_problems`]: the test that every example behaves as it says and that fixing twice changes nothing more.
//!
//! Only [`Change::write`] touches the file system; nothing reads a clock.

mod catalogue;
mod config;
mod examples;
mod export;
mod fix;
mod glob;
mod policy;
mod records;
mod render;

pub use catalogue::{Autofix, Basis, Catalogue, Example, Rule};
pub use config::{Config, ConfigError, PathSkip, RuleConfig};
pub use examples::example_problems;
pub use export::{
    CATALOGUE_SCHEMA_ID, Export, ExportedOutside, ExportedRule, ExportedSkip, RuleState,
};
pub use fix::Change;
pub use policy::{
    Comment, Judged, Located, Origin, Policy, Problem, RunSkip, SKIP_NO_REASON, SKIP_UNUSED, Skip,
    Usage,
};
pub use records::Records;
