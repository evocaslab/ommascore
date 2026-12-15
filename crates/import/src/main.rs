//! `ommascore-import`: read the output of a `JUnit`, clippy, semgrep or cargo-deny run, print `check-result/1` records
//! as JSON lines.
//!
//! Exit codes: 0 converted, 2 nothing could be converted (bad usage, unreadable input, not the format). Nothing is
//! printed on 2, so a pipe into `ommascore verdict` rejects rather than accepts.

use std::io::{Read, Write, stderr, stdin, stdout};
use std::process::ExitCode;

use ommascore_import::{Format, Options, convert};

const USAGE: &str = "usage:
  ommascore-import --format FORMAT --subject NAME [--clean-pass] [FILE|-]
      reads the output of one tool run (FILE, or stdin) and prints one check-result/1 record per line;
      FORMAT is junit, clippy-json, semgrep-json or cargo-deny;
      --clean-pass counts a run that finished and found nothing as a pass, not as unknown: only when the tool was
      pointed at the code it should have checked
      exit 0 converted, 2 not converted (nothing on stdout)
  ommascore-import --version
  ommascore-import --help

  cargo clippy --message-format=json | ommascore-import --format clippy-json --subject r
  cargo deny --format json check 2>&1 >/dev/null | ommascore-import --format cargo-deny --subject r";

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
    let (mut format, mut subject, mut clean_pass, mut input) = (None, None, false, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--format" => format = it.next().cloned(),
            "--subject" => subject = it.next().cloned(),
            "--clean-pass" => clean_pass = true,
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
    let format = format.ok_or_else(|| format!("--format FORMAT is required\n{USAGE}"))?;
    let format = Format::from_name(&format).ok_or_else(|| {
        let names: Vec<&str> = Format::ALL.iter().map(|f| f.name()).collect();
        format!("unknown format {format:?}, use one of {}", names.join(", "))
    })?;
    let subject = subject.ok_or_else(|| format!("--subject NAME is required\n{USAGE}"))?;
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
    let options = Options {
        subject,
        clean_pass,
    };
    convert(format, &text, &options)
        .map_err(|e| e.to_string())?
        .iter()
        .map(|r| serde_json::to_string(r).map_err(|e| format!("record: {e}")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DENY: &str = r#"{"type":"summary","fields":{}}"#;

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
        let (code, out, err) = go(&["--format", "cargo-deny", "--subject", "r"], DENY);
        assert_eq!(code, 0, "{err}");
        assert_eq!(out.lines().count(), 1);
        assert!(out.contains(r#""outcome":"unknown""#), "{out}");
    }

    #[test]
    fn clean_pass_turns_the_empty_run_into_a_pass() {
        let (code, out, _) = go(
            &["--format", "cargo-deny", "--subject", "r", "--clean-pass"],
            DENY,
        );
        assert_eq!(code, 0);
        assert!(out.contains(r#""outcome":"pass""#), "{out}");
    }

    #[test]
    fn exit_2_and_nothing_on_stdout_when_it_cannot_convert() {
        for (args, stdin) in [
            (vec!["--format", "junit", "--subject", "r"], ""),
            (vec!["--format", "junit", "--subject", "r"], "not xml"),
            (vec!["--format", "clippy-json", "--subject", "r"], "{}"),
            (vec!["--format", "semgrep-json", "--subject", "r"], "[]"),
            (vec!["--format", "nope", "--subject", "r"], DENY),
            (vec!["--format", "cargo-deny"], DENY),
            (vec!["--subject", "r"], DENY),
            (
                vec!["--format", "cargo-deny", "--subject", "r", "--wat"],
                DENY,
            ),
            (
                vec!["--format", "cargo-deny", "--subject", "r", "a", "b"],
                DENY,
            ),
            (
                vec!["--format", "cargo-deny", "--subject", "r", "missing.json"],
                DENY,
            ),
        ] {
            let (code, out, err) = go(&args, stdin);
            assert_eq!(code, 2, "{args:?}: {err}");
            assert!(out.is_empty(), "{args:?}: {out}");
            assert!(err.starts_with("ommascore-import: "), "{args:?}: {err}");
        }
    }

    #[test]
    fn version_and_help_exit_0() {
        let (code, out, _) = go(&["--version"], "");
        assert_eq!(code, 0);
        assert!(out.starts_with("ommascore-import "), "{out}");
        let (code, out, _) = go(&["--help"], "");
        assert_eq!(code, 0);
        assert!(out.contains("--format FORMAT"), "{out}");
    }
}
