//! The command line: `verdict` and `schema`. Reads, prints and returns an exit code; the judging is in the core crate.
//!
//! Exit codes: 0 accept, 1 reject, 2 the tool could not decide (bad input or date, records of more than one subject,
//! unknown or missing policy, bad usage).

use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use ommascore_core::{
    CheckResult, Policy, check_result_schema, is_calendar_date, report, verdict,
    verdict_report_schema,
};

const USAGE: &str = "usage:
  ommascore verdict [--json] [--policy NAME@VERSION | --policy-file FILE] [--today YYYY-MM-DD] [FILE|-]
      FILE holds one check-result/1 record per line (JSON lines), all of one subject; - or no FILE reads stdin.
      prints one line, or with --json one verdict-report/1 object with the records behind each failed rule;
      exit 0 accept, 1 reject, 2 undecidable (nothing on stdout)
  ommascore schema [record|verdict]
      prints the JSON Schema of one record (the default) or of the --json report
  ommascore --version
      prints the version and the commit it was built from
  ommascore --help
      prints this text";

/// `X.Y.Z (sha[-dirty])`; the commit is `unknown` when the build had no git checkout (build.rs).
const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("OMMASCORE_COMMIT"),
    ")"
);

/// Run one command. `read_file` reads a path (a seam for tests), `stdin` is the fallback input.
pub fn run(
    args: &[String],
    read_file: &dyn Fn(&str) -> std::io::Result<String>,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    match args.first().map(String::as_str) {
        Some("--version") => say(out, &format!("ommascore {VERSION}"), 0),
        Some("--help" | "-h" | "help") => say(out, USAGE, 0),
        Some("verdict" | "schema") if args[1..].iter().any(|a| a == "--help" || a == "-h") => {
            say(out, USAGE, 0)
        }
        Some("schema") => {
            let schema = match args[1..] {
                [] => check_result_schema(),
                [ref which] if which == "record" => check_result_schema(),
                [ref which] if which == "verdict" => verdict_report_schema(),
                _ => return say(err, USAGE, 2),
            };
            let text = serde_json::to_string_pretty(&schema).unwrap_or_default();
            say(out, &text, 0)
        }
        Some("verdict") => match verdict_command(&args[1..], read_file, stdin) {
            Ok(v) => say(out, &v.line, v.code),
            Err(msg) => say(err, &format!("ommascore: {msg}"), 2),
        },
        _ => say(err, USAGE, 2),
    }
}

/// Print one line and return `code`; a stream that cannot be written to is "undecidable" (2).
fn say(w: &mut dyn Write, text: &str, code: u8) -> u8 {
    if writeln!(w, "{text}").is_err() {
        return 2;
    }
    code
}

struct Done {
    line: String,
    code: u8,
}

fn verdict_command(
    args: &[String],
    read_file: &dyn Fn(&str) -> std::io::Result<String>,
    stdin: &mut dyn Read,
) -> Result<Done, String> {
    let (mut policy_id, mut policy_file, mut today, mut input) = (None, None, None, None);
    let mut json = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match a.as_str() {
            "--json" => json = true,
            "--policy" => policy_id = Some(value("--policy")?),
            "--policy-file" => policy_file = Some(value("--policy-file")?),
            "--today" => today = Some(value("--today")?),
            other if other.starts_with("--") => {
                return Err(format!("unknown option {other}\n{USAGE}"));
            }
            other => {
                if input.replace(other.to_owned()).is_some() {
                    return Err(format!("more than one input file: {other}\n{USAGE}"));
                }
            }
        }
    }
    if policy_id.is_some() && policy_file.is_some() {
        return Err("--policy and --policy-file together".to_owned());
    }
    let policy = match (policy_id, policy_file) {
        (Some(id), None) => Policy::builtin(&id).map_err(|e| e.to_string())?,
        (None, Some(path)) => {
            let text = read_file(&path).map_err(|e| format!("policy file {path}: {e}"))?;
            Policy::parse(&text).map_err(|e| e.to_string())?
        }
        _ => Policy::strict(),
    };
    let today = today.map_or_else(today_utc, Ok)?;
    if !is_calendar_date(&today) {
        return Err(format!(
            "--today {today:?} is not a YYYY-MM-DD calendar date"
        ));
    }
    let text = match input.as_deref() {
        None | Some("-") => {
            let mut s = String::new();
            stdin
                .read_to_string(&mut s)
                .map_err(|e| format!("stdin: {e}"))?;
            s
        }
        Some(path) => read_file(path).map_err(|e| format!("{path}: {e}"))?,
    };
    let mut results = Vec::new();
    for (n, line) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let r: CheckResult =
            serde_json::from_str(line).map_err(|e| format!("line {}: {e}", n + 1))?;
        r.validate().map_err(|e| format!("line {}: {e}", n + 1))?;
        results.push(r);
    }
    if json {
        let r = report(&results, &policy, &today).map_err(|e| e.to_string())?;
        return Ok(Done {
            code: r.exit_code(),
            line: serde_json::to_string(&r).map_err(|e| format!("report: {e}"))?,
        });
    }
    let v = verdict(&results, &policy, &today).map_err(|e| e.to_string())?;
    Ok(Done {
        line: v.to_string(),
        code: v.exit_code(),
    })
}

/// Today's date in UTC as `YYYY-MM-DD` (days since the epoch to a civil date, H. Hinnant's algorithm).
fn today_utc() -> Result<String, String> {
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

    const PASS: &str =
        r#"{"subject":"r","check":"a","outcome":"pass","weight":50,"confidence":100}"#;
    const FAIL: &str =
        r#"{"subject":"r","check":"b","outcome":"fail","weight":80,"confidence":100}"#;

    fn go(args: &[&str], stdin: &str) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let read = |p: &str| -> std::io::Result<String> {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("{p} not found"),
            ))
        };
        let code = run(&args, &read, &mut stdin.as_bytes(), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn exit_0_on_accept() {
        let (code, out, _) = go(&["verdict", "--today", "2026-12-06"], PASS);
        assert_eq!(code, 0, "{out}");
        assert!(out.starts_with("verdict: accept (policy strict@1"), "{out}");
    }

    #[test]
    fn exit_1_on_reject_and_the_line_names_the_policy_and_rule() {
        let (code, out, _) = go(
            &["verdict", "--today", "2026-12-06"],
            &format!("{PASS}\n{FAIL}\n"),
        );
        assert_eq!(code, 1);
        assert!(
            out.contains("policy strict@1") && out.contains("no_fail_at"),
            "{out}"
        );
    }

    #[test]
    fn exit_2_when_it_cannot_decide() {
        for (args, stdin) in [
            (vec!["verdict", "--policy", "nope@9"], PASS),
            (vec!["verdict", "--policy-file", "missing.toml"], PASS),
            (vec!["verdict"], "not json"),
            (vec!["verdict", "--bogus"], PASS),
            (vec!["frobnicate"], ""),
        ] {
            let (code, out, err) = go(&args, stdin);
            assert_eq!(code, 2, "{args:?}: {out} {err}");
            assert_eq!(out, "");
        }
    }

    #[test]
    fn exit_2_on_a_date_that_is_not_a_real_calendar_date() {
        for today in ["", "today", "2026-9-30", "2026-02-30"] {
            let (code, out, err) = go(&["verdict", "--today", today], PASS);
            assert_eq!(code, 2, "--today {today:?}: {out}");
            assert!(err.contains("--today"), "{err}");
        }
        for until in ["never", "2026-9-30", ""] {
            let record = format!(
                r#"{{"subject":"r","check":"b","outcome":"fail","weight":80,"confidence":100,"suppression":{{"why":"r","until":"{until}"}}}}"#
            );
            let (code, out, err) = go(
                &["verdict", "--today", "2026-12-06"],
                &format!("{PASS}\n{record}"),
            );
            assert_eq!(code, 2, "until {until:?}: {out}");
            assert!(err.contains("line 2: suppression.until"), "{err}");
        }
    }

    #[test]
    fn exit_2_on_records_of_different_subjects() {
        let other = PASS.replace(r#""subject":"r""#, r#""subject":"q""#);
        let (code, out, err) = go(
            &["verdict", "--today", "2026-12-06"],
            &format!("{PASS}\n{other}"),
        );
        assert_eq!(code, 2, "{out}");
        assert_eq!(out, "");
        assert!(err.contains("different subjects"), "{err}");
    }

    #[test]
    fn exit_2_on_a_second_input_file() {
        // Both files are readable, so only the argument check can refuse them.
        let read = |_: &str| -> std::io::Result<String> { Ok(PASS.to_owned()) };
        for files in [["a.jsonl", "b.jsonl"], ["-", "b.jsonl"]] {
            let args: Vec<String> = ["verdict", "--today", "2026-12-06", files[0], files[1]]
                .map(str::to_owned)
                .to_vec();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = run(&args, &read, &mut PASS.as_bytes(), &mut out, &mut err);
            assert_eq!(code, 2, "{files:?}");
            assert!(out.is_empty(), "{files:?}");
            let err = String::from_utf8(err).unwrap();
            assert!(err.contains("more than one input file"), "{err}");
        }
    }

    #[test]
    fn a_looser_policy_prints_its_distance() {
        let heavy = PASS.replace("50", "100");
        let (code, out, _) = go(
            &["verdict", "--policy", "standard@1", "--today", "2026-12-06"],
            &format!("{heavy}\n{FAIL}"),
        );
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("looser than default strict@1"), "{out}");
    }

    #[test]
    fn the_clock_gives_an_iso_date() {
        let d = today_utc().unwrap();
        assert_eq!(d.len(), 10);
        assert!(d.as_str() >= "2026-12-06", "{d}");
    }

    #[test]
    fn version_prints_the_crate_version_and_the_commit() {
        let (code, out, err) = go(&["--version"], "");
        assert_eq!(code, 0, "{err}");
        let commit = out
            .strip_prefix(concat!("ommascore ", env!("CARGO_PKG_VERSION"), " ("))
            .and_then(|rest| rest.strip_suffix(")\n"))
            .unwrap_or_else(|| panic!("unexpected line: {out:?}"));
        let sha = commit.strip_suffix("-dirty").unwrap_or(commit);
        assert!(
            sha == "unknown" || (sha.len() >= 7 && sha.chars().all(|c| c.is_ascii_hexdigit())),
            "{out}"
        );
    }

    #[test]
    fn json_prints_the_report_with_the_records_behind_each_failed_rule() {
        let (code, out, err) = go(
            &["verdict", "--json", "--today", "2026-12-06"],
            &format!("{PASS}\n{FAIL}"),
        );
        assert_eq!(code, 1, "{err}");
        let r: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(r["schema"], "verdict-report/1");
        assert_eq!(r["verdict"], "reject");
        assert_eq!(r["failed"][0]["rule"], "no_fail_at");
        assert_eq!(r["failed"][0]["records"][0]["check"], "b");
        let (code, out, _) = go(&["verdict", "--json", "--today", "2026-12-06"], PASS);
        assert_eq!(code, 0, "{out}");
        let r: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(r["verdict"], "accept");
        assert_eq!(r["failed"], serde_json::json!([]));
    }

    #[test]
    fn json_prints_nothing_when_it_cannot_decide() {
        let (code, out, err) = go(&["verdict", "--json"], "not json");
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
    }

    #[test]
    fn help_prints_the_usage_and_exits_0() {
        for args in [
            vec!["--help"],
            vec!["-h"],
            vec!["help"],
            vec!["verdict", "--help"],
            vec!["schema", "-h"],
        ] {
            let (code, out, err) = go(&args, "");
            assert_eq!(code, 0, "{args:?}: {err}");
            assert!(out.starts_with("usage:"), "{args:?}: {out}");
        }
    }

    #[test]
    fn schema_names_the_record_or_the_report() {
        let (_, record, _) = go(&["schema"], "");
        let (_, named, _) = go(&["schema", "record"], "");
        assert_eq!(record, named);
        let (code, report, _) = go(&["schema", "verdict"], "");
        assert_eq!(code, 0);
        assert!(report.contains("verdict-report/1"), "{report}");
        let (code, out, _) = go(&["schema", "nope"], "");
        assert_eq!((code, out.as_str()), (2, ""));
    }

    #[test]
    fn schema_prints_json() {
        let (code, out, _) = go(&["schema"], "");
        assert_eq!(code, 0);
        serde_json::from_str::<serde_json::Value>(&out).unwrap();
    }
}
