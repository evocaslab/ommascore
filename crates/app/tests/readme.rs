//! The Quick start of the repository's README and the command list of `docs/usage.md`, run against the built `ommascore`
//! binary with its default policy: every command works and every shown output is what the binary prints.

use std::io::Write as _;
use std::process::{Command, Stdio};

const README: &str = include_str!("../../../README.md");
const USAGE: &str = include_str!("../../../docs/usage.md");
/// How the documents call the installed command.
const COMMAND: &str = "ommascore ";

type Failure = Box<dyn std::error::Error>;

/// The fenced blocks of the section `heading` of `document`, as `(language, text)`.
fn blocks(document: &'static str, heading: &str) -> Vec<(&'static str, String)> {
    let section = document.split_once(heading).map_or("", |(_, rest)| rest);
    let section = section.split_once("\n## ").map_or(section, |(own, _)| own);
    section
        .split("```")
        .skip(1)
        .step_by(2)
        .filter_map(|block| block.split_once('\n'))
        .map(|(language, text)| (language, text.to_owned()))
        .collect()
}

/// Run the binary with `args` and `stdin`; the exit code and stdout.
fn run(args: &[&str], stdin: &str) -> Result<(i32, String), Failure> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ommascore"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let written = child
        .stdin
        .take()
        .ok_or("no stdin pipe")?
        .write_all(stdin.as_bytes());
    let out = child.wait_with_output()?;
    // A command that reads nothing may close stdin first.
    match written {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => return Err(e.into()),
        _ => {}
    }
    Ok((
        out.status.code().ok_or("killed by a signal")?,
        String::from_utf8(out.stdout)?,
    ))
}

#[test]
fn the_shown_verdicts_are_what_the_binary_prints() -> Result<(), Failure> {
    let blocks = blocks(README, "## Quick start");
    let mut shown = 0_u32;
    for pair in blocks.windows(2) {
        let [("bash", command), ("text", output)] = pair else {
            continue;
        };
        let record = command
            .trim()
            .strip_prefix("echo '")
            .and_then(|rest| rest.split_once("' | "))
            .ok_or_else(|| format!("not an echo: {command}"))?
            .0;
        let (code, out) = run(&["verdict"], record)?;
        assert_eq!(out.trim(), output.trim(), "{record}");
        assert_eq!(
            code,
            i32::from(output.starts_with("verdict: reject")),
            "{record}"
        );
        shown += 1;
    }
    assert_eq!(shown, 2, "the Quick start shows one accept and one reject");
    Ok(())
}

#[test]
fn every_command_of_the_usage_list_works() -> Result<(), Failure> {
    let mut ran = 0_u32;
    for line in blocks(USAGE, "## Commands and exit codes")
        .iter()
        .filter(|(language, _)| *language == "bash")
        .flat_map(|(_, text)| text.lines())
        .filter_map(|line| line.strip_prefix(COMMAND))
    {
        let args: Vec<&str> = line
            .split('#')
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        let (code, out) = run(&args, "")?;
        assert_eq!(code, 0, "{line}");
        assert!(!out.is_empty(), "{line}");
        ran += 1;
    }
    assert!(ran >= 4, "found only {ran} commands");
    Ok(())
}
