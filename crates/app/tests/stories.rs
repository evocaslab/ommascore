//! The acceptance lines of `docs/user-stories.md`, run end to end against the built `ommascore` binary.

use std::io::Write as _;
use std::process::{Command, Stdio};

const TODAY: &str = "2026-12-06";
const PASS: &str = r#"{"subject":"r","check":"a","outcome":"pass","weight":50,"confidence":100}"#;
const FAIL: &str = r#"{"subject":"r","check":"b","outcome":"fail","weight":80,"confidence":100}"#;
const CRITICAL: &str =
    r#"{"subject":"r","check":"c","outcome":"fail","weight":95,"confidence":100}"#;
const UNKNOWN: &str =
    r#"{"subject":"r","check":"u","outcome":"unknown","weight":50,"confidence":100}"#;

type Failure = Box<dyn std::error::Error>;

/// Run the binary with `stdin`; the exit code, stdout and stderr.
fn try_run(args: &[&str], stdin: &str) -> Result<(i32, String, String), Failure> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ommascore"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let written = child
        .stdin
        .take()
        .ok_or("no stdin pipe")?
        .write_all(stdin.as_bytes());
    let out = child.wait_with_output()?;
    // A command that refuses its arguments may close stdin before reading it.
    match written {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => return Err(e.into()),
        _ => {}
    }
    Ok((
        out.status.code().ok_or("killed by a signal")?,
        String::from_utf8(out.stdout)?,
        String::from_utf8(out.stderr)?,
    ))
}

/// Like [`try_run`], with a failure to run shown in place of stderr and an exit code no test expects.
fn run(args: &[&str], stdin: &str) -> (i32, String, String) {
    try_run(args, stdin).unwrap_or_else(|e| (-1, String::new(), e.to_string()))
}

/// `ommascore verdict` with a fixed day over the given records.
fn judge(records: &[&str]) -> (i32, String) {
    let (code, out, err) = run(&["verdict", "--today", TODAY], &records.join("\n"));
    (code, format!("{out}{err}"))
}

/// The fail record under a suppression with the given fields.
fn suppressed(fields: &str) -> String {
    FAIL.replace('}', &format!(r#","suppression":{{{fields}}}}}"#))
}

#[test]
fn cli_exits_0_on_accept() {
    let (code, line) = judge(&[PASS]);
    assert_eq!(code, 0, "{line}");
}

#[test]
fn cli_exits_1_and_names_the_policy_and_rule() {
    let (code, line) = judge(&[PASS, FAIL]);
    assert_eq!(code, 1, "{line}");
    assert!(line.contains("policy strict@2"), "{line}");
    assert!(line.contains("no_fail_at"), "{line}");
}

#[test]
fn cli_exits_2_when_it_cannot_decide() {
    let (code, line) = judge(&["not json"]);
    assert_eq!(code, 2, "{line}");
}

#[test]
fn cli_reports_unknown_health_when_nothing_counted() {
    let (code, line) = judge(&[UNKNOWN]);
    assert_eq!(code, 1, "{line}");
    assert!(line.contains("health unknown"), "{line}");
}

#[test]
fn cli_lowers_coverage_not_raises_health_for_unknown_results() {
    let (_, without) = judge(&[PASS, FAIL]);
    let (_, with) = judge(&[PASS, FAIL, UNKNOWN]);
    let health = |line: &str| {
        let (_, rest) = line.rsplit_once("; health ").unwrap();
        rest.split(';').next().unwrap().to_owned()
    };
    assert_eq!(health(&with), health(&without), "{with}");
    assert!(without.contains("coverage 100 %"), "{without}");
    assert!(!with.contains("coverage 100 %"), "{with}");
}

#[test]
fn cli_caps_health_on_a_sure_critical_fail() {
    let passes: Vec<String> = (0..40)
        .map(|n| PASS.replace(r#""check":"a""#, &format!(r#""check":"p{n}""#)))
        .collect();
    let mut records: Vec<&str> = passes.iter().map(String::as_str).collect();
    records.push(CRITICAL);
    let (code, line) = judge(&records);
    assert_eq!(code, 1, "{line}");
    assert!(line.contains("health 49 (capped by rule"), "{line}");
}

#[test]
fn cli_refuses_records_of_two_subjects() {
    let other = PASS.replace(r#""subject":"r""#, r#""subject":"q""#);
    let (code, line) = judge(&[PASS, &other]);
    assert_eq!(code, 2, "{line}");
    assert!(line.contains("different subjects"), "{line}");
}

#[test]
fn cli_leaves_out_a_record_while_its_suppression_holds() {
    let record = suppressed(r#""why":"known","added":"2026-12-06","until":"2026-12-06""#);
    // Under strict@1: the default also limits how much may be suppressed.
    let args = ["verdict", "--policy", "strict@1", "--today", TODAY];
    let (code, out, err) = run(&args, &[PASS, &record].join("\n"));
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn cli_ignores_a_suppression_older_than_ninety_days() {
    let record = suppressed(r#""why":"known","added":"2026-08-01","until":"2027-01-01""#);
    // Under strict@1, as above: the default rejects this suppressed share whether or not the suppression expired.
    let args = ["verdict", "--policy", "strict@1", "--today", TODAY];
    let (code, out, err) = run(&args, &[PASS, &record].join("\n"));
    assert_eq!(code, 1, "{out}{err}");
    assert!(format!("{out}{err}").contains("no_fail_at"), "{out}{err}");
}

#[test]
fn cli_ignores_a_suppression_without_a_reason() {
    let record = suppressed(r#""added":"2026-12-01","until":"2026-12-31""#);
    let args = ["verdict", "--policy", "strict@1", "--today", TODAY];
    let (code, out, err) = run(&args, &[PASS, &record].join("\n"));
    assert_eq!(code, 1, "{out}{err}");
    assert!(format!("{out}{err}").contains("no_fail_at"), "{out}{err}");
}

#[test]
fn cli_counts_a_fail_whose_suppression_expired() {
    let record = suppressed(r#""why":"known","added":"2026-11-01","until":"2026-12-01""#);
    let (code, line) = judge(&[PASS, &record]);
    assert_eq!(code, 1, "{line}");
    assert!(line.contains("no_fail_at"), "{line}");
}

#[test]
fn cli_uses_strict_when_no_policy_is_named() {
    let (_, line) = judge(&[PASS]);
    assert!(line.contains("policy strict@2;"), "{line}");
}

#[test]
fn cli_says_when_a_policy_is_looser_than_the_default() {
    let (_, out, err) = run(
        &["verdict", "--policy", "standard@1", "--today", TODAY],
        PASS,
    );
    assert!(out.contains("looser than default strict@2"), "{out}{err}");
}

#[test]
fn cli_gives_the_same_line_when_judged_again() {
    assert_eq!(judge(&[PASS, FAIL]), judge(&[PASS, FAIL]));
}

#[test]
fn cli_refuses_a_bad_policy_file() {
    // This source file exists and is not a policy.
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stories.rs");
    let (code, out, err) = run(&["verdict", "--policy-file", file], PASS);
    assert_eq!(code, 2, "{out}");
    assert!(out.is_empty(), "{out}");
    assert_ne!(err, "");
}

#[test]
fn cli_refuses_a_policy_and_a_policy_file_together() {
    let args = ["verdict", "--policy", "strict@2", "--policy-file", "p.toml"];
    let (code, out, err) = run(&args, PASS);
    assert_eq!(code, 2, "{out}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("--policy and --policy-file together"), "{err}");
}

#[test]
fn cli_proposes_nothing_for_a_folder_without_hook_or_ci_files() -> Result<(), Failure> {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-hook-or-ci");
    std::fs::create_dir_all(&dir)?;
    let (code, out, err) = run(&["propose-required", &dir.display().to_string()], "");
    assert_eq!(code, 2, "{out}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("no hook or CI file"), "{err}");
    Ok(())
}

/// `ommascore diff` of an old run (a file) and a new run (stdin); `name` keeps the files of the tests apart.
fn diff(name: &str, old: &[&str], new: &[&str]) -> (i32, String) {
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-old.jsonl"));
    if let Err(e) = std::fs::write(&file, old.join("\n")) {
        return (-1, e.to_string());
    }
    let file = file.display().to_string();
    let (code, out, err) = run(&["diff", "--today", TODAY, &file, "-"], &new.join("\n"));
    (code, format!("{out}{err}"))
}

#[test]
fn cli_diff_accepts_known_debt() {
    let (code, text) = diff("known", &[PASS, FAIL], &[PASS, FAIL]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn cli_diff_rejects_a_new_failure() {
    let (code, text) = diff("new", &[PASS], &[PASS, FAIL]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("new failure: b"), "{text}");
}

#[test]
fn cli_prints_the_health_of_each_part() {
    let part = PASS.replace('}', r#","part":{"kind":"component","id":"core"}}"#);
    let (code, out, err) = run(&["verdict", "--by", "part", "--today", TODAY], &part);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("component core: health 100"), "{out}");
}

#[test]
fn cli_judges_each_subject_on_its_own() {
    let other = FAIL.replace(r#""subject":"r""#, r#""subject":"q""#);
    let records = [PASS, other.as_str()].join("\n");
    let (code, out, err) = run(&["verdict", "--by", "subject", "--today", TODAY], &records);
    assert_eq!(code, 1, "{out}{err}");
    assert!(out.contains("r: verdict: accept"), "{out}");
    assert!(out.contains("q: verdict: reject"), "{out}");
}

#[test]
fn cli_by_subject_puts_no_subject_prefix_before_a_structured_format() {
    for (format, start) in [("badge", "{"), ("sarif", "{"), ("markdown", "### ")] {
        let (_, out, err) = run(
            &[
                "verdict", "--by", "subject", "--format", format, "--today", TODAY,
            ],
            PASS,
        );
        assert!(out.starts_with(start), "{format}: {out}{err}");
        if format == "badge" {
            assert!(out.contains(r#""label":"ommascore r""#), "{out}");
        }
    }
    let (_, out, err) = run(
        &[
            "verdict", "--by", "subject", "--format", "explain", "--today", TODAY,
        ],
        PASS,
    );
    assert!(out.starts_with("r: accept"), "{out}{err}");
}

#[test]
fn cli_prints_the_record_schema() {
    let (code, out, err) = run(&["schema"], "");
    assert_eq!(code, 0, "{err}");
    let schema: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(schema.get("properties").is_some(), "{out}");
}
