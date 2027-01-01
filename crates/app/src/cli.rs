//! The command line: `verdict`, `diff`, `explain-rule`, `propose-required` and `schema`. Reads, prints and returns an exit code; the judging is in the core
//! crate.
//!
//! Exit codes: 0 accept, 1 reject, 2 the tool could not decide (bad input or date, records of more than one subject,
//! unknown or missing policy, bad usage).

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::path::Path;

use ommascore_core::render::{area_line, badge, explain, fix_hint, markdown, sarif};
use ommascore_core::rules::{rule_doc, rule_docs};
use ommascore_core::{
    CheckResult, PartHealth, Report, by_area, by_part, by_subject, check_result_2_schema,
    check_result_schema, diff, diff_report_schema, minimal_fix, report, verdict,
    verdict_report_schema, weakest_area,
};

use ommascore_page::page;
use serde_json::Value;

use crate::input::{By, Format, Options, records};
use crate::propose::propose;

const USAGE: &str = "usage:
  ommascore verdict [--json] [--by part|subject] [--policy NAME@VERSION | --policy-file FILE] [--today YYYY-MM-DD]
                    [FILE|-]
      FILE holds one check-result/1 record per line (JSON lines), all of one subject; - or no FILE reads stdin.
      prints one line, or with --json one verdict-report/1 object with the records behind each failed rule;
      --by part adds the health of each part (line and json only); --by subject judges every subject of a mixed
      file, one line each (sarif: one log with a run per subject);
      exit 0 accept, 1 reject, 2 undecidable (nothing on stdout)
      a policy file with [areas] adds the health of each area and names the weakest one
  ommascore verdict --format line|json|explain|markdown|sarif|badge|html ...
      the same verdict as: one line, a verdict-report/1 object, a plain-text explanation (why, and what would change
      it), a Markdown summary for a pull request, a SARIF 2.1.0 log of the failures, a shields.io badge endpoint,
      or one HTML page for a person (offline, no script; one subject)
  ommascore explain [verdict options] [FILE|-]
      the same as verdict --format explain
  ommascore explain-rule [ID]
      prints what one accept rule checks, why, a passing and a failing example and how to change it;
      without ID, lists the rule ids
  ommascore diff [--json] [--policy NAME@VERSION | --policy-file FILE] [--today YYYY-MM-DD] OLD NEW
      compares two runs of one subject (- for one of them reads stdin): prints the new, fixed and unverified findings,
      the checks that are gone and the health change, or with --json one diff-report/1 object;
      exit 0 nothing new, 1 a new failure or something no longer checked, 2 undecidable
  ommascore schema [record|record-2|verdict|diff]
      prints the JSON Schema of one record (the default, version 1), of a version 2 record, of the verdict or diff report
  ommascore propose-required [DIR]
      reads the hook and CI files of DIR (default .) and prints a policy file whose required_checkers names the
      checks they run; what it cannot recognise is listed in comments; exit 2 when it finds no such file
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

type ReadFile<'a> = &'a dyn Fn(&str) -> std::io::Result<String>;

/// Run one command. `read_file` reads a path (a seam for tests), `stdin` is the fallback input.
pub fn run(
    args: &[String],
    read_file: ReadFile<'_>,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let command = args.first().map(String::as_str);
    let result = match command {
        Some("--version") => return say(out, &format!("ommascore {VERSION}"), 0),
        Some("--help" | "-h" | "help") => return say(out, USAGE, 0),
        Some("verdict" | "explain" | "explain-rule" | "propose-required" | "diff" | "schema")
            if args[1..].iter().any(|a| a == "--help" || a == "-h") =>
        {
            return say(out, USAGE, 0);
        }
        Some("schema") => {
            let schema = match args[1..] {
                [] => check_result_schema(),
                [ref which] if which == "record" => check_result_schema(),
                [ref which] if which == "record-2" => check_result_2_schema(),
                [ref which] if which == "verdict" => verdict_report_schema(),
                [ref which] if which == "diff" => diff_report_schema(),
                _ => return say(err, USAGE, 2),
            };
            let text = serde_json::to_string_pretty(&schema).unwrap_or_default();
            return say(out, &text, 0);
        }
        Some("explain-rule") => match explain_rule(&args[1..]) {
            Ok(text) => return say(out, &text, 0),
            Err(msg) => return say(err, &format!("ommascore: {msg}"), 2),
        },
        Some("propose-required") => match propose_required(&args[1..]) {
            Ok(text) => return say(out, &text, 0),
            Err(msg) => return say(err, &format!("ommascore: {msg}"), 2),
        },
        Some("verdict") => verdict_command(&args[1..], read_file, stdin),
        Some("explain") => {
            // `explain` is `verdict --format explain`.
            let mut rest = vec!["--format".to_owned(), "explain".to_owned()];
            rest.extend_from_slice(&args[1..]);
            verdict_command(&rest, read_file, stdin)
        }
        Some("diff") => diff_command(&args[1..], read_file, stdin),
        _ => return say(err, USAGE, 2),
    };
    match result {
        Ok(v) => say(out, &v.text, v.code),
        Err(msg) => say(err, &format!("ommascore: {msg}"), 2),
    }
}

/// The entry of one accept rule, or the list of ids.
fn explain_rule(args: &[String]) -> Result<String, String> {
    let ids = || rule_docs().map(|(id, _)| id).collect::<Vec<_>>().join("\n");
    match args {
        [] => Ok(ids()),
        [id] => rule_doc(id)
            .map(|body| format!("{id}\n\n{body}"))
            .ok_or_else(|| format!("unknown rule {id:?}; the rules are:\n{}", ids())),
        _ => Err(format!("explain-rule takes one rule id\n{USAGE}")),
    }
}

fn propose_required(args: &[String]) -> Result<String, String> {
    match args {
        [] => propose(Path::new(".")),
        [dir] if !dir.starts_with('-') => propose(Path::new(dir)),
        _ => Err(format!("propose-required takes one folder\n{USAGE}")),
    }
}

/// Print one text and return `code`; a stream that cannot be written to is "undecidable" (2).
fn say(w: &mut dyn Write, text: &str, code: u8) -> u8 {
    if writeln!(w, "{text}").is_err() {
        return 2;
    }
    code
}

struct Done {
    text: String,
    code: u8,
}

fn verdict_command(
    args: &[String],
    read_file: ReadFile<'_>,
    stdin: &mut dyn Read,
) -> Result<Done, String> {
    let o = Options::parse(args, read_file)?;
    if let [_, second, ..] = o.files.as_slice() {
        return Err(format!("more than one input file: {second}\n{USAGE}"));
    }
    let results = records(o.files.first().map(String::as_str), read_file, stdin)?;
    if o.by != Some(By::Subject) {
        return judge(&results, &o);
    }
    let mut groups = by_subject(&results);
    if groups.is_empty() {
        // No record is no subject: judged once, so an empty file is not an accept by default.
        groups.push(Vec::new());
    }
    let mut all = Done {
        text: String::new(),
        code: 0,
    };
    for group in &groups {
        let one = judge(group, &o)?;
        if !all.text.is_empty() {
            all.text.push('\n');
        }
        // A prefix would break the other formats: they name the subject themselves, a badge in its label.
        if let Some(first) = group.first().filter(|_| o.format == Format::Line) {
            all.text.push_str(&first.subject);
            all.text.push_str(": ");
        }
        all.text.push_str(&one.text);
        all.code = all.code.max(one.code);
    }
    // One log per line is not a SARIF file.
    if o.format == Format::Sarif {
        all.text = one_sarif_log(&all.text).map_err(|e| format!("report: {e}"))?;
    }
    Ok(all)
}

/// The SARIF logs of `logs` as one log, which holds the runs of all of them.
fn one_sarif_log(logs: &str) -> serde_json::Result<String> {
    let mut logs = serde_json::Deserializer::from_str(logs).into_iter::<Value>();
    let mut all = logs.next().transpose()?.unwrap_or_default();
    for log in logs {
        let mut log = log?;
        let more = log.get_mut("runs").and_then(Value::as_array_mut);
        if let (Some(runs), Some(more)) = (all.get_mut("runs").and_then(Value::as_array_mut), more)
        {
            runs.append(more);
        }
    }
    serde_json::to_string(&all)
}

/// The badge endpoint as JSON; under `--by subject` its label names the subject, or several badges look the same.
fn badge_json(r: &Report, by_subject: bool) -> serde_json::Result<String> {
    let badge = badge(r);
    match r.subject.as_deref().filter(|_| by_subject) {
        Some(subject) => {
            let mut value = serde_json::to_value(&badge)?;
            if let Some(label) = value.get_mut("label") {
                *label = format!("{} {subject}", badge.label).into();
            }
            serde_json::to_string(&value)
        }
        None => serde_json::to_string(&badge),
    }
}

/// The verdict on the records of one subject, as a line or a JSON report.
fn judge(results: &[CheckResult], o: &Options) -> Result<Done, String> {
    let parts = (o.by == Some(By::Part))
        .then(|| by_part(results, &o.policy.score, &o.today))
        .transpose()
        .map_err(|e| e.to_string())?;
    if o.format == Format::Html {
        let v = verdict(results, &o.policy, &o.today).map_err(|e| e.to_string())?;
        return Ok(Done {
            text: page(results, &o.policy, &o.today).map_err(|e| e.to_string())?,
            code: v.exit_code(),
        });
    }
    if o.format != Format::Line {
        let mut r = report(results, &o.policy, &o.today).map_err(|e| e.to_string())?;
        r.parts = parts;
        let text = match o.format {
            Format::Explain if r.exit_code() != 0 => {
                let fix = minimal_fix(results, &o.policy, &o.today).map_err(|e| e.to_string())?;
                Ok(format!(
                    "{}\n\n{}",
                    explain(&r).trim_end(),
                    fix_hint(results, fix.as_deref())
                ))
            }
            Format::Explain => Ok(explain(&r).trim_end().to_owned()),
            Format::Markdown => Ok(markdown(&r).trim_end().to_owned()),
            Format::Sarif => serde_json::to_string(&sarif(&r)),
            Format::Badge => badge_json(&r, o.by == Some(By::Subject)),
            Format::Json | Format::Line | Format::Html => serde_json::to_string(&r),
        }
        .map_err(|e| format!("report: {e}"))?;
        return Ok(Done {
            code: r.exit_code(),
            text,
        });
    }
    let v = verdict(results, &o.policy, &o.today).map_err(|e| e.to_string())?;
    let mut text = v.to_string();
    let areas =
        by_area(results, &o.policy.areas, &o.policy.score, &o.today).map_err(|e| e.to_string())?;
    for area in &areas {
        write!(text, "\n  {}", area_line(area)).map_err(|e| e.to_string())?;
    }
    if let Some(name) = weakest_area(&areas).and_then(|a| a.area.as_ref()) {
        write!(text, "\n  weakest area: {name}").map_err(|e| e.to_string())?;
    }
    for part in parts.iter().flatten() {
        write!(text, "\n  {}", part_line(part)).map_err(|e| e.to_string())?;
    }
    Ok(Done {
        text,
        code: v.exit_code(),
    })
}

/// `crate core: health 80; coverage 100 %`.
fn part_line(p: &PartHealth) -> String {
    let name = match (p.kind, &p.id) {
        (Some(kind), Some(id)) => {
            let kind = serde_json::to_value(kind).unwrap_or_default();
            format!("{} {id}", kind.as_str().unwrap_or("part"))
        }
        _ => "(no part)".to_owned(),
    };
    let health = p
        .health
        .map_or_else(|| "health unknown".to_owned(), |h| format!("health {h}"));
    let coverage = p.coverage.map_or_else(
        || "coverage unknown".to_owned(),
        |c| format!("coverage {c} %"),
    );
    let partial = if p.partial { " partial" } else { "" };
    format!("{name}: {health}; {coverage}{partial}")
}

fn diff_command(
    args: &[String],
    read_file: ReadFile<'_>,
    stdin: &mut dyn Read,
) -> Result<Done, String> {
    let o = Options::parse(args, read_file)?;
    if o.by.is_some() {
        return Err("--by is an option of verdict".to_owned());
    }
    if !matches!(o.format, Format::Line | Format::Json) {
        return Err("diff prints a line or --json; --format is an option of verdict".to_owned());
    }
    let [old, new] = o.files.as_slice() else {
        return Err(format!("diff takes two files, OLD and NEW\n{USAGE}"));
    };
    if old == "-" && new == "-" {
        return Err("only one of OLD and NEW can be stdin".to_owned());
    }
    let old = records(Some(old), read_file, stdin)?;
    let new = records(Some(new), read_file, stdin)?;
    let d = diff(&old, &new, &o.policy, &o.today).map_err(|e| e.to_string())?;
    Ok(Done {
        code: d.exit_code(),
        text: if o.json {
            serde_json::to_string(&d).map_err(|e| format!("report: {e}"))?
        } else {
            d.to_string()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASS: &str =
        r#"{"subject":"r","check":"a","outcome":"pass","weight":50,"confidence":100}"#;
    const FAIL: &str =
        r#"{"subject":"r","check":"b","outcome":"fail","weight":80,"confidence":100}"#;

    fn go(args: &[&str], stdin: &str) -> (u8, String, String) {
        go_with(&[], args, stdin)
    }

    /// Run with `files` (name, text) readable and nothing else.
    fn go_with(files: &[(&str, &str)], args: &[&str], stdin: &str) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let read = |p: &str| -> std::io::Result<String> {
            files
                .iter()
                .find(|(name, _)| *name == p)
                .map(|(_, text)| (*text).to_owned())
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::NotFound, format!("{p} not found"))
                })
        };
        let code = run(&args, &read, &mut stdin.as_bytes(), &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn both() -> String {
        format!("{PASS}\n{FAIL}\n")
    }

    #[test]
    fn explain_is_a_verdict_format_and_keeps_the_exit_code() {
        let (code, out, _) = go(&["explain", "--today", "2026-12-06"], &both());
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("Not held: no_fail_at"), "{out}");
        assert!(
            out.contains("Minimal fix: make these 1 record(s) pass"),
            "{out}"
        );
        let (code2, out2, _) = go(
            &["verdict", "--format", "explain", "--today", "2026-12-06"],
            &both(),
        );
        assert_eq!((code2, out2), (1, out));
    }

    #[test]
    fn a_verdict_that_cannot_be_written_is_not_an_accept() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let args = ["verdict", "--today", "2026-12-06"].map(str::to_owned);
        let read = |p: &str| -> std::io::Result<String> { Ok(p.to_owned()) };
        let run_into =
            |out: &mut dyn Write| run(&args, &read, &mut PASS.as_bytes(), out, &mut Vec::new());
        assert_eq!(run_into(&mut Vec::new()), 0, "the same input is an accept");
        assert_eq!(run_into(&mut Closed), 2);
    }

    #[test]
    fn the_markdown_format_prints_a_summary() {
        let (code, out, _) = go(
            &["verdict", "--format", "markdown", "--today", "2026-12-06"],
            &both(),
        );
        assert_eq!(code, 1, "{out}");
        assert!(out.starts_with("### ❌ OmmaScore: reject"), "{out}");
    }

    #[test]
    fn the_sarif_format_prints_one_json_log() {
        let (code, out, _) = go(
            &["verdict", "--format", "sarif", "--today", "2026-12-06"],
            &both(),
        );
        assert_eq!(code, 1, "{out}");
        let log: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(log["version"], "2.1.0");
        assert_eq!(log["runs"][0]["properties"]["verdict"], "reject");
    }

    #[test]
    fn the_badge_format_prints_a_shields_endpoint() {
        let (code, out, _) = go(
            &["verdict", "--format", "badge", "--today", "2026-12-06"],
            PASS,
        );
        assert_eq!(code, 0, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            (v["schemaVersion"].as_u64(), v["label"].as_str()),
            (Some(1), Some("ommascore"))
        );
        assert_eq!(v["message"], "accept 100");
    }

    #[test]
    fn the_html_format_prints_a_page_with_the_same_exit_code() {
        let args = ["verdict", "--format", "html", "--today", "2026-12-06"];
        let (code, out, err) = go(&args, PASS);
        assert_eq!(code, 0, "{err}");
        assert!(out.starts_with("<!doctype html>"), "{out}");
        let (code, out, err) = go(&args, &format!("{PASS}\n{FAIL}"));
        assert_eq!(code, 1, "{err}");
        assert!(out.contains("Not accepted"), "{out}");
    }

    #[test]
    fn the_html_format_refuses_by() {
        let (code, out, err) = go(&["verdict", "--format", "html", "--by", "subject"], PASS);
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
    }

    #[test]
    fn a_bad_format_and_a_format_on_diff_are_refused() {
        let (code, _, err) = go(&["verdict", "--format", "pdf"], PASS);
        assert_eq!(code, 2, "{err}");
        let (code, _, err) = go(&["verdict", "--json", "--format", "sarif"], PASS);
        assert_eq!(code, 2, "{err}");
        let files = [("a", PASS), ("b", PASS)];
        let (code, _, err) = go_with(&files, &["diff", "--format", "sarif", "a", "b"], "");
        assert_eq!(code, 2, "{err}");
    }

    #[test]
    fn exit_0_on_accept() {
        let (code, out, _) = go(&["verdict", "--today", "2026-12-06"], PASS);
        assert_eq!(code, 0, "{out}");
        assert!(out.starts_with("verdict: accept (policy strict@2"), "{out}");
    }

    #[test]
    fn exit_1_on_reject_and_the_line_names_the_policy_and_rule() {
        let (code, out, _) = go(
            &["verdict", "--today", "2026-12-06"],
            &format!("{PASS}\n{FAIL}\n"),
        );
        assert_eq!(code, 1);
        assert!(
            out.contains("policy strict@2") && out.contains("no_fail_at"),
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
            (vec!["verdict", "--by", "owner"], PASS),
            (vec!["diff"], ""),
            (vec!["diff", "-", "-"], PASS),
            (vec!["diff", "--by", "part", "-", "b"], PASS),
            (vec!["diff", "-", "missing.jsonl"], PASS),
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
    fn by_subject_judges_each_subject_and_one_reject_rejects() {
        let other = FAIL.replace(r#""subject":"r""#, r#""subject":"q""#);
        let input = format!("{PASS}\n{other}");
        let args = ["verdict", "--by", "subject", "--today", "2026-12-06"];
        let (code, out, err) = go(&args, &input);
        assert_eq!(code, 1, "{err}");
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines[0].starts_with("r: verdict: accept"), "{out}");
        assert!(lines[1].starts_with("q: verdict: reject"), "{out}");
        let (_, out, _) = go(&[&args[..], &["--json"]].concat(), &input);
        let subjects: Vec<serde_json::Value> = out
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["subject"].clone())
            .collect();
        assert_eq!(subjects, ["r", "q"]);
    }

    #[test]
    fn by_subject_prints_one_sarif_log_with_a_run_per_subject() {
        let other = FAIL.replace(r#""subject":"r""#, r#""subject":"q""#);
        let args = ["verdict", "--by", "subject", "--format", "sarif"];
        let (code, out, err) = go(
            &[&args[..], &["--today", "2026-12-06"]].concat(),
            &format!("{PASS}\n{other}"),
        );
        assert_eq!(code, 1, "{err}");
        let log: serde_json::Value = serde_json::from_str(&out).unwrap();
        let subjects: Vec<&serde_json::Value> = log["runs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|run| &run["properties"]["subject"])
            .collect();
        assert_eq!(subjects, ["r", "q"], "{out}");
    }

    #[test]
    fn by_part_is_refused_by_the_formats_that_drop_the_parts() {
        for format in ["explain", "markdown", "sarif", "badge"] {
            let (code, out, err) = go(&["verdict", "--format", format, "--by", "part"], PASS);
            assert_eq!((code, out.as_str()), (2, ""), "{format}: {err}");
            assert!(err.contains("--by part"), "{format}: {err}");
        }
    }

    #[test]
    fn propose_required_refuses_flags_and_extra_folders() {
        for args in [
            vec!["propose-required", "--json"],
            vec!["propose-required", ".", "."],
        ] {
            let (code, out, err) = go(&args, "");
            assert_eq!((code, out.as_str()), (2, ""), "{args:?}: {err}");
            assert!(err.contains("propose-required takes one folder"), "{err}");
        }
    }

    #[test]
    fn by_subject_does_not_accept_an_empty_file() {
        let whole = go(&["verdict", "--today", "2026-12-06"], "");
        let grouped = go(&["verdict", "--by", "subject", "--today", "2026-12-06"], "");
        assert_eq!(grouped, whole);
        assert_eq!(grouped.0, 1, "{}", grouped.1);
    }

    #[test]
    fn a_policy_with_areas_adds_each_area_and_names_the_weakest() {
        let records = concat!(
            r#"{"subject":"r","check":"a","checker":"ruff 1.0","outcome":"pass","weight":10,"confidence":100}"#,
            "\n",
            r#"{"subject":"r","check":"b","checker":"gitleaks","outcome":"fail","weight":30,"confidence":100}"#,
            "\n",
            r#"{"subject":"r","check":"c","outcome":"pass","weight":60,"confidence":100}"#,
        );
        let policy = "name = \"p\"\nversion = 1\nextends = \"strict@2\"\n\n\
                      [areas.checkers]\nruff = \"style\"\ngitleaks = \"security\"\n";
        let read = |_: &str| -> std::io::Result<String> { Ok(policy.to_owned()) };
        let args = ["--policy-file", "p.toml", "--today", "2026-12-06"].map(str::to_owned);
        let done = verdict_command(&args, &read, &mut records.as_bytes()).unwrap();
        let lines: Vec<&str> = done.text.lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "  area style: health 100; coverage 100 %; 1 record(s)",
                "  area security: health 0; coverage 100 %; 1 record(s)",
                "  no area given: health 100; coverage 100 %; 1 record(s)",
                "  weakest area: security",
            ],
            "{}",
            done.text
        );
    }

    #[test]
    fn by_part_adds_the_health_of_each_part() {
        let in_core = FAIL.replace('}', r#","part":{"kind":"component","id":"core"}}"#);
        let input = format!("{PASS}\n{in_core}");
        let args = ["verdict", "--by", "part", "--today", "2026-12-06"];
        let (code, out, err) = go(&args, &input);
        assert_eq!(code, 1, "{err}");
        assert!(out.contains("\n  (no part): health 100;"), "{out}");
        assert!(out.contains("\n  component core: health 0;"), "{out}");
        let (_, out, _) = go(&[&args[..], &["--json"]].concat(), &input);
        let r: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(r["parts"][1]["id"], "core");
        assert_eq!(r["parts"][1]["health"], 0);
    }

    #[test]
    fn diff_exits_0_on_old_debt_and_1_on_a_new_failure() {
        let debt = format!("{PASS}\n{FAIL}");
        let worse = format!("{debt}\n{}", FAIL.replace(r#""b""#, r#""c""#));
        let files = [("old", debt.as_str()), ("new", worse.as_str())];
        let args = ["diff", "--today", "2026-12-06", "old"];
        let (code, out, err) = go_with(&files, &[&args[..], &["old"]].concat(), "");
        assert_eq!(code, 0, "{out}{err}");
        assert!(out.starts_with("diff: accept; new failures 0"), "{out}");
        let (code, out, err) = go_with(&files, &[&args[..], &["new"]].concat(), "");
        assert_eq!(code, 1, "{out}{err}");
        assert!(out.contains("\n  new failure: c"), "{out}");
        let (code, out, _) = go_with(&files, &[&args[..], &["new", "--json"]].concat(), "");
        assert_eq!(code, 1);
        let r: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(r["schema"], "diff-report/1");
        assert_eq!(r["new_failures"][0]["check"], "c");
    }

    #[test]
    fn diff_cannot_decide_on_an_empty_new_run() {
        let files = [("old", PASS), ("new", "\n")];
        let (code, out, err) = go_with(&files, &["diff", "old", "new"], "");
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        assert!(err.contains("no records"), "{err}");
    }

    #[test]
    fn exit_2_on_a_second_input_file() {
        // Both files are readable, so only the argument check can refuse them.
        let files = [("a.jsonl", PASS), ("b.jsonl", PASS)];
        for inputs in [["a.jsonl", "b.jsonl"], ["-", "b.jsonl"]] {
            let args = ["verdict", "--today", "2026-12-06", inputs[0], inputs[1]];
            let (code, out, err) = go_with(&files, &args, PASS);
            assert_eq!(code, 2, "{inputs:?}");
            assert_eq!(out, "", "{inputs:?}");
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
        assert!(out.contains("looser than default strict@2"), "{out}");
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
            vec!["diff", "--help"],
            vec!["schema", "-h"],
            vec!["explain-rule", "--help"],
        ] {
            let (code, out, err) = go(&args, "");
            assert_eq!(code, 0, "{args:?}: {err}");
            assert!(out.starts_with("usage:"), "{args:?}: {out}");
        }
    }

    #[test]
    fn schema_names_the_record_or_a_report() {
        let (_, record, _) = go(&["schema"], "");
        let (_, named, _) = go(&["schema", "record"], "");
        assert_eq!(record, named);
        let (code, report, _) = go(&["schema", "verdict"], "");
        assert_eq!(code, 0);
        assert!(report.contains("verdict-report/1"), "{report}");
        let (code, report, _) = go(&["schema", "diff"], "");
        assert_eq!(code, 0);
        assert!(report.contains("diff-report/1"), "{report}");
        let (code, out, _) = go(&["schema", "nope"], "");
        assert_eq!((code, out.as_str()), (2, ""));
    }

    #[test]
    fn schema_prints_json() {
        let (code, out, _) = go(&["schema"], "");
        assert_eq!(code, 0);
        serde_json::from_str::<serde_json::Value>(&out).unwrap();
    }

    #[test]
    fn explain_rule_prints_one_entry_or_the_ids() {
        let (code, out, _) = go(&["explain-rule"], "");
        assert!(code == 0 && out.contains("min_certainty"), "{out}");
        let (code, out, _) = go(&["explain-rule", "min_certainty"], "");
        assert!(code == 0 && out.contains("**Why:**"), "{out}");
        let (code, _, err) = go(&["explain-rule", "nothing"], "");
        assert!(code == 2 && err.contains("min_health"), "{err}");
    }
}
