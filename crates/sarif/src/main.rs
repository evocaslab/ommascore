//! `ommascore-sarif`: read a SARIF 2.1.0 log, print `check-result/1` records as JSON lines.
//!
//! Exit codes: 0 converted, 2 nothing could be converted (bad usage, unreadable input, not SARIF, no runs). Nothing
//! is printed on 2, so a pipe into `ommascore verdict` rejects rather than accepts.

use std::io::{Read, Write, stderr, stdin, stdout};
use std::process::ExitCode;

use ommascore_sarif::{Options, convert};

const USAGE: &str = "usage:
  ommascore-sarif --subject NAME [--listed-rules-pass] [--record 1|2] [FILE|-]
      reads one SARIF 2.1.0 log (FILE, or stdin) and prints one check-result/1 record per line;
      --listed-rules-pass counts each listed rule with no result as a pass: only for a tool that lists what it ran
      --record 2: write check-result/2 (location, finding, fix, url), for a reader that knows it; default 1
      exit 0 converted, 2 not converted (nothing on stdout)
  ommascore-sarif --version
  ommascore-sarif --help";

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
            concat!("ommascore-sarif ", env!("CARGO_PKG_VERSION")),
            0,
        ),
        Some("--help" | "-h") => say(out, USAGE, 0),
        _ => match records(args, read_file, stdin) {
            Ok(lines) => say(out, &lines.join("\n"), 0),
            Err(msg) => say(err, &format!("ommascore-sarif: {msg}"), 2),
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
    let (mut subject, mut listed_rules_pass, mut input) = (None, false, None);
    let mut version_2 = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--subject" => subject = Some(option_value(&mut it, "--subject")?),
            "--listed-rules-pass" => listed_rules_pass = true,
            "--record" => {
                version_2 = match it.next().map(String::as_str) {
                    Some("1") => false,
                    Some("2") => true,
                    other => return Err(format!("--record is 1 or 2, not {other:?}\n{USAGE}")),
                }
            }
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
    let log = match input.as_deref() {
        None | Some("-") => {
            let mut s = String::new();
            stdin
                .read_to_string(&mut s)
                .map_err(|e| format!("stdin: {e}"))?;
            s
        }
        Some(path) => read_file(path).map_err(|e| format!("{path}: {e}"))?,
    };
    let options = Options {
        subject,
        listed_rules_pass,
        version_2,
    };
    convert(&log, &options)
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

    const LOG: &str =
        r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"t"}},"results":[]}]}"#;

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
        let (code, out, err) = go(&["--subject", "r"], LOG);
        assert_eq!(code, 0, "{err}");
        assert_eq!(out.lines().count(), 1);
        assert!(out.contains(r#""outcome":"unknown""#), "{out}");
    }

    #[test]
    fn exit_2_and_nothing_on_stdout_when_it_cannot_convert() {
        for (args, stdin) in [
            (vec!["--subject", "r"], ""),
            (vec!["--subject", "r"], r#"{"version":"2.1.0","runs":[]}"#),
            (vec!["--subject", "r", "missing.sarif"], LOG),
            (vec!["--subject", " "], LOG),
            (vec!["--subject"], LOG),
            (vec![], LOG),
            (vec!["--subject", "r", "--nope"], LOG),
            (vec!["--subject", "r", "-", "b"], LOG),
        ] {
            let (code, out, err) = go(&args, stdin);
            assert_eq!(code, 2, "{args:?}: {out} {err}");
            assert_eq!(out, "", "{args:?}");
        }
        for args in [
            vec!["--subject", "--listed-rules-pass", "in.sarif"],
            vec!["--subject", "--listed-rules-pass", "-"],
            vec!["--subject"],
            vec!["--listed-rules-pass", "--subject"],
        ] {
            let (code, out, err) = go(&args, LOG);
            assert_eq!(code, 2, "{args:?}: {out} {err}");
            assert_eq!(out, "", "{args:?}");
            assert!(err.contains("--subject"), "{args:?}: {err}");
        }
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
