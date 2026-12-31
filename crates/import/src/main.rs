//! `ommascore-import`: read the output of one tool, print `check-result/1` records as JSON lines.
//!
//! Exit codes: 0 converted, 2 nothing could be converted (bad usage, unreadable input, not the format). Nothing is
//! printed on 2, so a pipe into `ommascore verdict` rejects rather than accepts.

use std::io::{Read, Write, stderr, stdin, stdout};
use std::process::ExitCode;

use ommascore_import::{Format, convert_2, convert_with};

const USAGE: &str = "usage:
  ommascore-import --format FORMAT --subject NAME [--clean-pass] [--record 1|2] [FILE|-]
      reads the output of one tool run (FILE, or stdin) and prints one check-result/1 record per line;
      FORMAT: junit, clippy-json, semgrep-json, cargo-deny
      --clean-pass: a finished run is one `<tool>.run` pass, alone instead of one unknown or next to its findings (never for an
      unfinished run, a tool error, a semgrep run that scanned no file, or a JUnit report with no test)
      --record 2: write check-result/2 (location, finding, fix, url), for a reader that knows it; default 1
      exit 0 converted, 2 not converted (nothing on stdout)
  ommascore-import --version
  ommascore-import --help";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(
        &args,
        &|p| std::fs::read_to_string(p),
        &mut stdin(),
        &mut stdout(),
        &mut stderr(),
    );
    ExitCode::from(code)
}

/// Run one command. `read_file` reads a path (a seam for tests), `stdin` is the fallback input.
fn run(
    args: &[String],
    read_file: &dyn Fn(&str) -> std::io::Result<String>,
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    match args.first().map(String::as_str) {
        Some("--version") => say(
            out,
            concat!("ommascore-import ", env!("CARGO_PKG_VERSION")),
            0,
        ),
        Some("--help" | "-h") => say(out, USAGE, 0),
        _ => match records(args, read_file, stdin) {
            Ok(lines) => say(out, &lines.join("\n"), 0),
            Err(msg) => say(err, &format!("ommascore-import: {msg}"), 2),
        },
    }
}

/// Print and return `code`; a stream that cannot be written to is a failure (2).
fn say(w: &mut dyn Write, text: &str, code: u8) -> u8 {
    if writeln!(w, "{text}").is_err() {
        return 2;
    }
    code
}

fn records(
    args: &[String],
    read_file: &dyn Fn(&str) -> std::io::Result<String>,
    stdin: &mut dyn Read,
) -> Result<Vec<String>, String> {
    let (mut subject, mut format, mut input) = (None, None, None);
    let mut clean_pass = false;
    let mut version_2 = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--clean-pass" => clean_pass = true,
            "--record" => {
                version_2 = match it.next().map(String::as_str) {
                    Some("1") => false,
                    Some("2") => true,
                    other => return Err(format!("--record is 1 or 2, not {other:?}\n{USAGE}")),
                }
            }
            "--subject" => subject = Some(option_value(&mut it, "--subject")?),
            "--format" => format = Some(option_value(&mut it, "--format")?),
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
    let subject = subject.ok_or_else(|| format!("--subject NAME is required\n{USAGE}"))?;
    let format = format.ok_or_else(|| format!("--format FORMAT is required\n{USAGE}"))?;
    let format = Format::from_name(&format).ok_or_else(|| {
        format!(
            "unknown format {format:?}; one of {}\n{USAGE}",
            Format::NAMES
        )
    })?;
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
    let converter = if version_2 { convert_2 } else { convert_with };
    converter(format, &text, &subject, clean_pass)
        .map_err(|e| e.to_string())?
        .iter()
        .map(|r| serde_json::to_string(r).map_err(|e| format!("record: {e}")))
        .collect()
}

/// Next argument as an option's value; refuses a missing value or another `--` option.
fn option_value(it: &mut std::slice::Iter<'_, String>, name: &str) -> Result<String, String> {
    match it.next().map(String::as_str) {
        Some(v) if !v.starts_with("--") => Ok(v.to_owned()),
        Some(v) => Err(format!("{name} needs a value, not option {v}\n{USAGE}")),
        None => Err(format!("{name} needs a value\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<testsuite><testcase classname="a" name="b"/></testsuite>"#;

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
    fn prints_one_record_per_line() {
        let (code, out, err) = go(&["--format", "junit", "--subject", "r"], XML);
        assert_eq!(code, 0, "{err}");
        assert_eq!(out.lines().count(), 1);
        assert!(out.contains(r#""outcome":"pass""#), "{out}");
    }

    #[test]
    fn exit_2_and_nothing_on_stdout_when_it_cannot_convert() {
        for (args, stdin) in [
            (vec!["--format", "junit", "--subject", "r"], ""),
            (vec!["--format", "junit", "--subject", "r"], "<html/>"),
            (vec!["--format", "clippy-json", "--subject", "r"], XML),
            (vec!["--format", "nope", "--subject", "r"], XML),
            (vec!["--format", "junit", "--subject", "r", "missing"], XML),
            (vec!["--format", "junit", "--subject", " "], XML),
            (vec!["--format", "junit"], XML),
            (vec!["--subject", "r"], XML),
            (vec![], XML),
            (vec!["--format", "junit", "--subject", "r", "--nope"], XML),
            (vec!["--format", "junit", "--subject", "r", "-", "b"], XML),
        ] {
            let (code, out, err) = go(&args, stdin);
            assert_eq!(code, 2, "{args:?}: {out} {err}");
            assert_eq!(out, "", "{args:?}");
        }
        for (args, option) in [
            (vec!["--subject", "--clean-pass", "in.xml"], "--subject"),
            (vec!["--subject", "--clean-pass", "-"], "--subject"),
            (vec!["--format", "junit", "--subject"], "--subject"),
            (vec!["--format", "--clean-pass"], "--format"),
            (
                vec!["--format", "--clean-pass", "--subject", "r"],
                "--format",
            ),
            (vec!["--subject", "r", "--format"], "--format"),
        ] {
            let (code, out, err) = go(&args, XML);
            assert_eq!(code, 2, "{args:?}: {out} {err}");
            assert_eq!(out, "", "{args:?}");
            assert!(err.contains(option), "{args:?}: {err}");
        }
        let with_fmt = ["--format", "junit", "--subject", "--clean-pass", "-"];
        let (code, out, err) = go(&with_fmt, XML);
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        assert!(err.contains("--subject"), "{err}");
    }

    #[test]
    fn clean_pass_flag_turns_a_finished_empty_run_into_a_pass() {
        let run = "{\"reason\":\"build-finished\",\"success\":true}";
        let args = ["--format", "clippy-json", "--subject", "r"];
        let (code, out, _) = go(&args, run);
        assert_eq!(code, 0);
        assert!(out.contains(r#""outcome":"unknown""#), "{out}");
        let with = [args[0], args[1], args[2], args[3], "--clean-pass"];
        let (code, out, _) = go(&with, run);
        assert_eq!(code, 0);
        assert!(out.contains(r#""outcome":"pass""#), "{out}");
    }

    #[test]
    fn record_2_is_asked_for_by_name() {
        let args = ["--format", "junit", "--subject", "r"];
        let (_, out, _) = go(&args, XML);
        assert!(!out.contains("check-result/2"), "{out}");
        let with = [args[0], args[1], args[2], args[3], "--record", "2"];
        let (code, out, _) = go(&with, XML);
        assert_eq!(code, 0);
        assert!(out.contains(r#""schema":"check-result/2""#), "{out}");
        let (code, out, _) = go(&[args[0], args[1], args[2], args[3], "--record", "3"], XML);
        assert_eq!((code, out.as_str()), (2, ""));
    }

    #[test]
    fn help_and_version_exit_0() {
        for args in [["--help"], ["-h"], ["--version"]] {
            let (code, out, _) = go(&args, "");
            assert_eq!(code, 0, "{args:?}");
            assert_ne!(out, "");
        }
    }
}
