//! Stamps the commit into the binary as `OMMASCORE_COMMIT` for `--version` (shared practice releases-and-versions.md).

use std::path::Path;
use std::process::Command;

fn main() {
    // `--exclude=*` ignores every tag, so the answer is always the short sha, with `-dirty` on a changed tree.
    // A packaged crate (`cargo install` from crates.io) says its commit in `.cargo_vcs_info.json`; asking git there
    // could answer for whatever repository surrounds the cargo home.
    let commit = packaged_commit()
        .or_else(|| git(&["describe", "--always", "--dirty", "--exclude=*"]))
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo::rustc-env=OMMASCORE_COMMIT={commit}");

    // Stamp again when the commit, the index or the sources change. A path that does not exist would make cargo
    // rerun this on every build, so only existing ones are listed.
    for name in ["HEAD", "index", "logs/HEAD"] {
        if let Some(path) = git(&["rev-parse", "--git-path", name]) {
            watch(&path);
        }
    }
    for path in [
        "build.rs",
        "src",
        "../core",
        "../../Cargo.toml",
        "../../Cargo.lock",
    ] {
        watch(path);
    }
}

/// The short sha `cargo package` recorded; `None` in a checkout.
fn packaged_commit() -> Option<String> {
    let info = std::fs::read_to_string(".cargo_vcs_info.json").ok()?;
    let (_, after) = info.split_once("\"sha1\"")?;
    let sha = after.split('"').nth(1)?;
    sha.get(..7).map(str::to_owned)
}

fn watch(path: &str) {
    if Path::new(path).exists() {
        println!("cargo::rerun-if-changed={path}");
    }
}

/// The trimmed output of a git command; `None` without git or outside a checkout.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}
