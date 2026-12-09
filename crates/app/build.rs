//! Stamps the commit into the binary as `OMMASCORE_COMMIT` for `--version` (shared practice releases-and-versions.md).

use std::path::Path;
use std::process::Command;

fn main() {
    // `--exclude=*` ignores every tag, so the answer is always the short sha, with `-dirty` on a changed tree.
    let commit = git(&["describe", "--always", "--dirty", "--exclude=*"])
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
