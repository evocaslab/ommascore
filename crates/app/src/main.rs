//! `ommascore`: the command line of the `OmmaScore` standard. One result line, an exit code a CI step can use.

mod cli;
mod input;
mod propose;

use std::io::{stderr, stdin, stdout};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = cli::run(
        &args,
        &|p| std::fs::read_to_string(p),
        &mut stdin(),
        &mut stdout(),
        &mut stderr(),
    );
    ExitCode::from(code)
}
