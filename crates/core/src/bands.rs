//! Bands: a level and an integer score 0-100, the score wins on conflict.
//!
//! Moved here from a scanner with its tests and alias table; the scanner re-exports it.
//! Pure. Ranges (CVSS x 10): critical 90-100, high 70-89, medium 40-69, low 1-39, info 0.
//! An unknown label is `None` (unknown) in lenient mode and an error in strict mode; it never becomes info.
//! The same ranges label the weight of a failing record (`check-result/1`).

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

use serde::Deserialize;

/// Highest valid score.
pub const MAX_SCORE: u8 = 100;

/// A normalized severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Score 0.
    Info,
    /// Scores 1-39.
    Low,
    /// Scores 40-69.
    Medium,
    /// Scores 70-89.
    High,
    /// Scores 90-100.
    Critical,
}

impl Level {
    /// All levels, ascending.
    pub const ALL: [Self; 5] = [
        Self::Info,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Critical,
    ];

    /// Inclusive score range of the level.
    #[must_use]
    pub fn range(self) -> (u8, u8) {
        match self {
            Self::Info => (0, 0),
            Self::Low => (1, 39),
            Self::Medium => (40, 69),
            Self::High => (70, 89),
            Self::Critical => (90, 100),
        }
    }

    /// The score a level without a score gets.
    #[must_use]
    pub fn default_score(self) -> u8 {
        match self {
            Self::Info => 0,
            Self::Low => 25,
            Self::Medium => 55,
            Self::High => 80,
            Self::Critical => 95,
        }
    }

    /// The level of a score, or an error above 100 (never clamped).
    ///
    /// # Errors
    /// [`SeverityError::ScoreOutOfRange`] when `score` > 100.
    pub fn from_score(score: u8) -> Result<Self, SeverityError> {
        match score {
            0 => Ok(Self::Info),
            1..=39 => Ok(Self::Low),
            40..=69 => Ok(Self::Medium),
            70..=89 => Ok(Self::High),
            90..=MAX_SCORE => Ok(Self::Critical),
            _ => Err(SeverityError::ScoreOutOfRange(score)),
        }
    }

    /// Parse a canonical level name (case-insensitive).
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "info" => Some(Self::Info),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "critical" => Some(Self::Critical),
            _ => None,
        }
    }
}

/// Why a severity could not be normalized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeverityError {
    /// Score above 100.
    ScoreOutOfRange(u8),
    /// Strict mode and the label is neither a level nor an alias.
    UnknownLabel(String),
}

impl fmt::Display for SeverityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ScoreOutOfRange(s) => write!(f, "severity score {s} is above {MAX_SCORE}"),
            Self::UnknownLabel(l) => write!(f, "unknown severity label {l:?}"),
        }
    }
}

impl std::error::Error for SeverityError {}

/// The result of normalizing; `level` and `score` are `None` when nothing was given (unknown, not info).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Normalized {
    /// The level, or `None` when nothing was given.
    pub level: Option<Level>,
    /// The score, or `None` when nothing was given.
    pub score: Option<u8>,
    /// A level and a score were given and disagree; the score won.
    pub conflict: bool,
}

/// Normalize a level and/or a score. The score wins; a missing score gets the level's default.
///
/// # Errors
/// [`SeverityError::ScoreOutOfRange`] when `score` > 100.
pub fn normalize_severity(
    level: Option<Level>,
    score: Option<u8>,
) -> Result<Normalized, SeverityError> {
    match (level, score) {
        (_, Some(s)) => {
            let from_score = Level::from_score(s)?;
            Ok(Normalized {
                level: Some(from_score),
                score: Some(s),
                conflict: level.is_some_and(|l| l != from_score),
            })
        }
        (Some(l), None) => Ok(Normalized {
            level: Some(l),
            score: Some(l.default_score()),
            conflict: false,
        }),
        (None, None) => Ok(Normalized {
            level: None,
            score: None,
            conflict: false,
        }),
    }
}

/// Resolve a label (canonical name or alias, case-insensitive) to a level.
///
/// Unknown: `Ok(None)` when lenient, an error when `strict`.
///
/// # Errors
/// [`SeverityError::UnknownLabel`] in strict mode.
pub fn resolve_label(label: &str, strict: bool) -> Result<Option<Level>, SeverityError> {
    let key = label.trim().to_ascii_lowercase();
    if let Some(l) = Level::parse(&key).or_else(|| aliases().get(key.as_str()).map(|a| a.level)) {
        return Ok(Some(l));
    }
    if strict {
        Err(SeverityError::UnknownLabel(label.to_owned()))
    } else {
        Ok(None)
    }
}

/// Normalize a raw label and score from a tool.
///
/// # Errors
/// Score above 100, or an unknown label in strict mode.
pub fn normalize_label(
    label: Option<&str>,
    score: Option<u8>,
    strict: bool,
) -> Result<Normalized, SeverityError> {
    let level = match label {
        Some(l) => resolve_label(l, strict)?,
        None => None,
    };
    normalize_severity(level, score)
}

/// One row of the alias table.
#[derive(Debug, Clone, Deserialize)]
pub struct Alias {
    /// The foreign label, lowercase.
    pub label: String,
    /// The level it maps to.
    pub level: Level,
    /// Where the label is defined (URL or name).
    pub source: String,
}

#[derive(Deserialize)]
struct Table {
    alias: Vec<Alias>,
}

fn table() -> &'static Vec<Alias> {
    static T: OnceLock<Vec<Alias>> = OnceLock::new();
    // A file that does not parse gives an empty table; the unit test `alias_table_parses_and_every_alias_resolves`
    // parses the same file and fails first.
    T.get_or_init(|| {
        toml::from_str::<Table>(include_str!("../data/severity-aliases.toml"))
            .map_or_else(|_| Vec::new(), |t| t.alias)
    })
}

fn aliases() -> &'static HashMap<&'static str, &'static Alias> {
    static M: OnceLock<HashMap<&'static str, &'static Alias>> = OnceLock::new();
    M.get_or_init(|| table().iter().map(|a| (a.label.as_str(), a)).collect())
}

/// The alias table rows.
#[must_use]
pub fn alias_table() -> &'static [Alias] {
    table()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_have_no_gap_or_overlap() {
        let mut expected_next = 0_u8;
        for l in Level::ALL {
            let (lo, hi) = l.range();
            assert_eq!(
                lo, expected_next,
                "{l:?} must start right after the previous level"
            );
            assert!(lo <= hi);
            expected_next = hi.saturating_add(1);
        }
        assert_eq!(Level::Critical.range().1, MAX_SCORE);
    }

    #[test]
    fn every_score_maps_to_exactly_one_level() {
        for s in 0..=MAX_SCORE {
            let hits: Vec<Level> = Level::ALL
                .into_iter()
                .filter(|l| (l.range().0..=l.range().1).contains(&s))
                .collect();
            assert_eq!(hits.len(), 1, "score {s}");
            assert_eq!(Level::from_score(s), Ok(hits[0]));
        }
    }

    #[test]
    fn score_is_monotonic() {
        let mut prev = Level::Info;
        for s in 0..=MAX_SCORE {
            let l = Level::from_score(s).unwrap_or(Level::Info);
            assert!(l >= prev);
            prev = l;
        }
    }

    #[test]
    fn score_above_100_is_an_error_not_clamped() {
        for s in 101..=u8::MAX {
            assert_eq!(Level::from_score(s), Err(SeverityError::ScoreOutOfRange(s)));
            normalize_severity(Some(Level::High), Some(s)).unwrap_err();
            normalize_severity(None, Some(s)).unwrap_err();
        }
    }

    #[test]
    fn default_score_lies_in_its_own_range() {
        for l in Level::ALL {
            let (lo, hi) = l.range();
            assert!((lo..=hi).contains(&l.default_score()));
            let n = normalize_severity(Some(l), None);
            assert_eq!(
                n,
                Ok(Normalized {
                    level: Some(l),
                    score: Some(l.default_score()),
                    conflict: false
                })
            );
        }
    }

    #[test]
    fn score_wins_and_conflict_is_flagged() {
        let n = normalize_severity(Some(Level::Low), Some(95));
        assert_eq!(
            n,
            Ok(Normalized {
                level: Some(Level::Critical),
                score: Some(95),
                conflict: true
            })
        );
        let n = normalize_severity(Some(Level::High), Some(70));
        assert_eq!(
            n,
            Ok(Normalized {
                level: Some(Level::High),
                score: Some(70),
                conflict: false
            })
        );
    }

    #[test]
    fn exhaustive_level_score_pairs() {
        for l in Level::ALL {
            for s in 0..=MAX_SCORE {
                let n = normalize_severity(Some(l), Some(s)).unwrap();
                assert_eq!(n.level, Level::from_score(s).ok());
                assert_eq!(n.conflict, n.level != Some(l));
            }
        }
    }

    #[test]
    fn nothing_given_is_unknown_not_info() {
        let n = normalize_severity(None, None);
        assert_eq!(
            n,
            Ok(Normalized {
                level: None,
                score: None,
                conflict: false
            })
        );
    }

    #[test]
    fn alias_table_parses_and_every_alias_resolves() {
        assert!(!alias_table().is_empty());
        for a in alias_table() {
            assert_eq!(
                resolve_label(&a.label, true),
                Ok(Some(a.level)),
                "{}",
                a.label
            );
            assert_eq!(
                resolve_label(&a.label.to_uppercase(), true),
                Ok(Some(a.level))
            );
        }
    }

    #[test]
    fn alias_rows_are_clean() {
        let mut seen = std::collections::HashSet::new();
        for a in alias_table() {
            assert_eq!(
                a.label,
                a.label.trim().to_ascii_lowercase(),
                "label must be lowercase"
            );
            assert!(seen.insert(a.label.clone()), "duplicate {}", a.label);
            assert!(
                Level::parse(&a.label).is_none(),
                "{} is a canonical level, not an alias",
                a.label
            );
            assert!(
                a.source.starts_with("https://"),
                "{} needs a source URL",
                a.label
            );
        }
    }

    #[test]
    fn canonical_names_resolve() {
        for (name, l) in [
            ("critical", Level::Critical),
            ("High", Level::High),
            (" medium ", Level::Medium),
            ("LOW", Level::Low),
            ("info", Level::Info),
        ] {
            assert_eq!(resolve_label(name, true), Ok(Some(l)));
        }
    }

    #[test]
    fn known_aliases() {
        assert_eq!(resolve_label("moderate", true), Ok(Some(Level::Medium)));
        assert_eq!(resolve_label("blocker", true), Ok(Some(Level::Critical)));
        assert_eq!(resolve_label("warn", true), Ok(Some(Level::Medium)));
        assert_eq!(resolve_label("note", true), Ok(Some(Level::Low)));
    }

    #[test]
    fn unknown_label_is_unknown_lenient_error_strict_never_info() {
        for l in ["bogus", "", "severe-ish", "0"] {
            assert_eq!(resolve_label(l, false), Ok(None));
            assert_eq!(
                resolve_label(l, true),
                Err(SeverityError::UnknownLabel(l.to_owned()))
            );
            assert_eq!(
                normalize_label(Some(l), None, false),
                Ok(Normalized {
                    level: None,
                    score: None,
                    conflict: false
                })
            );
            normalize_label(Some(l), None, true).unwrap_err();
        }
    }

    #[test]
    fn label_and_score_combine() {
        let n = normalize_label(Some("moderate"), Some(10), true);
        assert_eq!(
            n,
            Ok(Normalized {
                level: Some(Level::Low),
                score: Some(10),
                conflict: true
            })
        );
        assert_eq!(
            normalize_label(None, Some(0), true).map(|n| n.level),
            Ok(Some(Level::Info))
        );
    }
}
