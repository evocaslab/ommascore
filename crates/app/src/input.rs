//! What a command is given: its options, the policy, the day and the record files.

use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

use ommascore_core::{CheckResult, Policy, is_calendar_date};

/// How `verdict --by` splits the records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// One verdict, with the health of each part beside it.
    Part,
    /// One verdict per subject.
    Subject,
}

/// How `verdict` prints: `--format`, or `--json` for [`Format::Json`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// One line (the default).
    Line,
    /// One `verdict-report/1` object.
    Json,
    /// Why the verdict is what it is and what would change it.
    Explain,
    /// A Markdown summary for a pull request.
    Markdown,
    /// A SARIF 2.1.0 log of the failures.
    Sarif,
    /// A shields.io endpoint object.
    Badge,
    /// One offline HTML page for a person.
    Html,
}

/// The arguments of `verdict` and `diff`.
pub struct Options {
    pub json: bool,
    pub format: Format,
    pub by: Option<By>,
    pub policy: Policy,
    pub today: String,
    /// The arguments that are not options, in order.
    pub files: Vec<String>,
}

impl Options {
    /// Parse `args`; `read_file` reads a `--policy-file`.
    pub fn parse(
        args: &[String],
        read_file: &dyn Fn(&str) -> std::io::Result<String>,
    ) -> Result<Self, String> {
        let (mut policy_id, mut policy_file, mut today, mut by) = (None, None, None, None);
        let mut json = false;
        let mut format = None;
        let mut files = Vec::new();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let mut value = |name: &str| {
                it.next()
                    .cloned()
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            match a.as_str() {
                "--json" => json = true,
                "--format" => {
                    format = Some(match value("--format")?.as_str() {
                        "line" => Format::Line,
                        "json" => Format::Json,
                        "explain" => Format::Explain,
                        "markdown" => Format::Markdown,
                        "sarif" => Format::Sarif,
                        "badge" => Format::Badge,
                        "html" => Format::Html,
                        other => {
                            return Err(format!(
                                "--format takes line, json, explain, markdown, sarif, badge or html, not {other:?}"
                            ));
                        }
                    });
                }
                "--policy" => policy_id = Some(value("--policy")?),
                "--policy-file" => policy_file = Some(value("--policy-file")?),
                "--today" => today = Some(value("--today")?),
                "--by" => {
                    by = Some(match value("--by")?.as_str() {
                        "part" => By::Part,
                        "subject" => By::Subject,
                        other => return Err(format!("--by takes part or subject, not {other:?}")),
                    });
                }
                other if other.starts_with("--") => return Err(format!("unknown option {other}")),
                other => files.push(other.to_owned()),
            }
        }
        let policy = match (policy_id, policy_file) {
            (Some(_), Some(_)) => return Err("--policy and --policy-file together".to_owned()),
            (Some(id), None) => Policy::builtin(&id).map_err(|e| e.to_string())?,
            (None, Some(path)) => {
                let text = read_file(&path).map_err(|e| format!("policy file {path}: {e}"))?;
                Policy::parse(&text).map_err(|e| e.to_string())?
            }
            (None, None) => Policy::strict(),
        };
        let today = today.map_or_else(today_utc, Ok)?;
        if !is_calendar_date(&today) {
            return Err(format!(
                "--today {today:?} is not a YYYY-MM-DD calendar date"
            ));
        }
        if json && format.is_some_and(|f| f != Format::Json) {
            return Err("--json and --format together".to_owned());
        }
        if by.is_some() && format == Some(Format::Html) {
            return Err("--format html is one page about one subject, without --by".to_owned());
        }
        let format = format.unwrap_or(if json { Format::Json } else { Format::Line });
        if by == Some(By::Part) && !matches!(format, Format::Line | Format::Json) {
            return Err("--by part is shown by --format line and json only".to_owned());
        }
        Ok(Self {
            json: format == Format::Json,
            format,
            by,
            policy,
            today,
            files,
        })
    }
}

/// The records of one input: a file, or `stdin` for none or `-`. One record per line, blank lines skipped.
pub fn records(
    input: Option<&str>,
    read_file: &dyn Fn(&str) -> std::io::Result<String>,
    stdin: &mut dyn Read,
) -> Result<Vec<CheckResult>, String> {
    let (name, text) = match input {
        None | Some("-") => {
            let mut s = String::new();
            stdin
                .read_to_string(&mut s)
                .map_err(|e| format!("stdin: {e}"))?;
            ("stdin", s)
        }
        Some(path) => (path, read_file(path).map_err(|e| format!("{path}: {e}"))?),
    };
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(n, line)| {
            let at = |e: String| format!("{name} line {}: {e}", n + 1);
            let r: CheckResult = serde_json::from_str(line).map_err(|e| at(e.to_string()))?;
            r.validate().map_err(|e| at(e.to_string()))?;
            Ok(r)
        })
        .collect()
}

/// Today's date in UTC as `YYYY-MM-DD` (days since the epoch to a civil date, H. Hinnant's algorithm).
pub fn today_utc() -> Result<String, String> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("clock: {e}"))?
        .as_secs();
    let z = i64::try_from(secs / 86_400).map_err(|e| format!("clock: {e}"))? + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_gives_an_iso_date() {
        let d = today_utc().unwrap();
        assert_eq!(d.len(), 10);
        assert!(d.as_str() >= "2026-12-06", "{d}");
    }
}
