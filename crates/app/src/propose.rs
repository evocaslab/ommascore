//! `propose-required`: read a repository's hook and CI files and propose the `required_checkers` list of a policy.
//!
//! A line reader, not a YAML parser: it takes hook ids, `uses:` actions and the commands of `run:`, `entry:` and
//! `script:`, plus `command:` in `CircleCI`. Unknown commands are printed so a person sees what to add by hand.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

/// The files read, relative to the repository; a folder stands for its YAML files.
const SOURCES: [&str; 8] = [
    ".pre-commit-config.yaml",
    ".pre-commit-config.yml",
    "lefthook.yml",
    ".husky/pre-commit",
    ".husky/pre-push",
    ".gitlab-ci.yml",
    ".github/workflows",
    ".circleci/config.yml",
];

/// A hook id or program, and the `checker` its records usually carry.
const TOOLS: [(&str, &str); 38] = [
    ("actionlint", "actionlint"),
    ("bandit", "bandit"),
    ("basedpyright", "basedpyright"),
    ("biome", "biome"),
    ("cargo-audit", "cargo-audit"),
    ("cargo-clippy", "clippy"),
    ("cargo-deny", "cargo-deny"),
    ("checkov", "checkov"),
    ("clippy", "clippy"),
    ("codespell", "codespell"),
    ("eslint", "eslint"),
    ("gitleaks", "gitleaks"),
    ("golangci-lint", "golangci-lint"),
    ("hadolint", "hadolint"),
    ("jest", "junit-xml"),
    ("markdownlint", "markdownlint"),
    ("markdownlint-cli2", "markdownlint"),
    ("mypy", "mypy"),
    ("nextest", "junit-xml"),
    ("osv-scanner", "osv-scanner"),
    ("pip-audit", "pip-audit"),
    ("pyright", "pyright"),
    ("pytest", "junit-xml"),
    ("ruff", "ruff"),
    ("ruff-check", "ruff"),
    ("semgrep", "semgrep"),
    ("shellcheck", "shellcheck"),
    ("trivy", "Trivy"),
    ("tsc", "tsc"),
    ("ty", "ty"),
    ("ty-check", "ty"),
    ("typos", "typos"),
    ("vitest", "junit-xml"),
    ("vue-tsc", "vue-tsc"),
    ("yamllint", "yamllint"),
    ("zizmor", "zizmor"),
    ("trufflehog", "trufflehog"),
    ("pylint", "pylint"),
];

/// An action (the start of `uses:`) and the checker it runs.
const ACTIONS: [(&str, &str); 7] = [
    ("aquasecurity/trivy-action", "Trivy"),
    ("astral-sh/ruff-action", "ruff"),
    ("github/codeql-action/analyze", "CodeQL"),
    ("gitleaks/gitleaks-action", "gitleaks"),
    ("hadolint/hadolint-action", "hadolint"),
    ("semgrep/semgrep-action", "semgrep"),
    ("zizmorcore/zizmor-action", "zizmor"),
];

/// Actions that only prepare a job or move files: not checks, and not worth a line.
const SETUP_ACTIONS: [&str; 12] = [
    "actions/",
    "astral-sh/setup-uv",
    "docker/setup-",
    "docker/login-action",
    "dtolnay/rust-toolchain",
    "github/codeql-action/init",
    "github/codeql-action/autobuild",
    "github/codeql-action/upload-sarif",
    "pnpm/action-setup",
    "sigstore/cosign-installer",
    "Swatinem/rust-cache",
    "taiki-e/install-action",
];

/// Programs that are not checks.
const HELPERS: [&str; 34] = [
    ":", "[", "[[", "apt-get", "awk", "cat", "cd", "chmod", "cp", "curl", "cut", "echo", "exit",
    "export", "false", "git", "grep", "head", "jq", "ln", "local", "ls", "mkdir", "mv", "printf",
    "read", "rm", "rustup", "sed", "set", "tail", "test", "true", "wc",
];

/// Words that start a shell segment without being its program.
const SHELL_WORDS: [&str; 8] = ["!", "do", "elif", "else", "if", "then", "time", "while"];

/// Words whose whole segment is shell syntax.
const SHELL_SYNTAX: [&str; 6] = ["case", "done", "esac", "fi", "for", "}"];

/// Runners that are followed by the program they run.
const WRAPPERS: [&[&str]; 11] = [
    &["bundle", "exec"],
    &["npx"],
    &["pdm", "run"],
    &["pipx", "run"],
    &["pnpm", "dlx"],
    &["pnpm", "exec"],
    &["poetry", "run"],
    &["python", "-m"],
    &["sudo"],
    &["uv", "run"],
    &["uvx"],
];

/// Options of those runners that take the next word as their value.
const VALUE_OPTIONS: [&str; 6] = ["--from", "--group", "--package", "--python", "--with", "-p"];

/// `cargo` commands that build, fetch or publish: not checks.
const CARGO_HELPERS: [&str; 8] = [
    "build", "fetch", "fmt", "install", "metadata", "publish", "run", "update",
];

/// What one line of a file means.
#[derive(Debug, Default)]
struct Found {
    /// Checker name to the first place that showed it.
    checkers: BTreeMap<String, String>,
    /// What was not recognised, with its file.
    unknown: BTreeSet<String>,
}

impl Found {
    fn checker(&mut self, name: &str, file: &str, what: &str) {
        self.checkers
            .entry(name.to_owned())
            .or_insert_with(|| format!("{file}: {what}"));
    }

    fn unknown(&mut self, file: &str, what: &str) {
        let short: String = what.chars().take(80).collect();
        self.unknown.insert(format!("{file}: {short}"));
    }
}

fn lookup<'a>(table: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// The inner text of a YAML single- or double-quoted scalar, when only an optional comment follows.
fn unquoted(value: &str) -> Option<&str> {
    let (quote, rest) = if let Some(rest) = value.strip_prefix('"') {
        ('"', rest)
    } else {
        ('\'', value.strip_prefix('\'')?)
    };
    let mut chars = rest.char_indices().peekable();
    let mut escaped = false;
    while let Some((index, ch)) = chars.next() {
        if escaped {
            escaped = false;
            continue;
        }
        if quote == '"' && ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            if quote == '\'' && chars.next_if(|&(_, next)| next == '\'').is_some() {
                continue;
            }
            let after = rest.get(index + 1..)?;
            let spaced = after.starts_with([' ', '\t']);
            if after.is_empty() || (spaced && after.trim_start().starts_with('#')) {
                return rest.get(..index);
            }
            break;
        }
    }
    None
}

/// The value without a trailing comment and quotes.
fn plain(value: &str) -> &str {
    let value = value.trim();
    if let Some(inner) = unquoted(value) {
        return inner;
    }
    value.split(" #").next().unwrap_or_default().trim()
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// `key: value` of a line, with the column of the key; a leading `- ` belongs to the indent.
fn key_value(line: &str) -> Option<(usize, &str, &str)> {
    let mut rest = line.trim_start();
    let column = if let Some(item) = rest.strip_prefix("- ") {
        rest = item.trim_start();
        line.len() - rest.len()
    } else {
        indent(line)
    };
    let (key, value) = rest.split_once(':')?;
    (value.is_empty() || value.starts_with(' ')).then(|| (column, key, value.trim()))
}

/// The lines of a block scalar or a list under a key at `column`, and how many lines they take.
fn block(lines: &[&str], column: usize, list: bool) -> (Vec<String>, usize) {
    let taken: Vec<&str> = lines
        .iter()
        .copied()
        .take_while(|l| {
            let at = indent(l);
            l.trim().is_empty()
                || at > column
                || (list && at == column && l.trim().starts_with("- "))
                // A comment may stand anywhere in a list, at any depth, and does not end it.
                || (list && l.trim().starts_with('#'))
        })
        .collect();
    let mut out: Vec<String> = Vec::new();
    let mut joined = false;
    for line in &taken {
        let mut text = line.trim();
        if list {
            text = plain(text.strip_prefix("- ").unwrap_or(text));
        }
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let continues = text.ends_with('\\');
        let text = text.trim_end_matches('\\').trim_end();
        match out.last_mut().filter(|_| joined) {
            Some(previous) => {
                previous.push(' ');
                previous.push_str(text);
            }
            None => out.push(text.to_owned()),
        }
        joined = continues;
    }
    (out, taken.len())
}

/// The programs of one command line.
fn command(found: &mut Found, file: &str, line: &str) {
    let marked = line
        .replace("&&", "\n")
        .replace("||", "\n")
        .replace([';', '|'], "\n");
    for segment in marked.lines() {
        program(found, file, segment.trim());
    }
}

/// The words after the runners, their options and the environment assignments in front of the program.
fn unwrapped<'a>(mut words: &'a [&'a str]) -> &'a [&'a str] {
    loop {
        let before = words.len();
        if let Some((first, rest)) = words.split_first() {
            let assignment = first.contains('=') && !first.starts_with('-');
            if assignment || SHELL_WORDS.contains(first) {
                words = rest;
            }
        }
        if let Some(wrapper) = WRAPPERS.iter().find(|w| words.starts_with(w)) {
            words = words.get(wrapper.len()..).unwrap_or_default();
            while let Some((first, rest)) = words.split_first() {
                if !first.starts_with('-') || *first == "--script" {
                    break;
                }
                words = if VALUE_OPTIONS.contains(first) {
                    rest.get(1..).unwrap_or_default()
                } else {
                    rest
                };
            }
        }
        if words.len() == before {
            return words;
        }
    }
}

fn program(found: &mut Found, file: &str, segment: &str) {
    let all: Vec<&str> = segment.split_whitespace().collect();
    let words = unwrapped(&all);
    let Some(first) = words.first() else {
        return;
    };
    let name = first.rsplit('/').next().unwrap_or(first);
    let name = name.split('@').next().unwrap_or(name);
    if name.starts_with('#') || SHELL_SYNTAX.contains(&name) || HELPERS.contains(&name) {
        return;
    }
    if name == "cargo" {
        let sub = words
            .iter()
            .skip(1)
            .find(|w| !w.starts_with('+') && !w.starts_with('-'))
            .copied()
            .unwrap_or_default();
        let checker = lookup(&TOOLS, sub)
            .or_else(|| lookup(&TOOLS, &format!("cargo-{sub}")))
            .or_else(|| (sub == "test").then_some("junit-xml"));
        match checker {
            Some(c) => found.checker(c, file, segment),
            None if CARGO_HELPERS.contains(&sub) => {}
            None => found.unknown(file, segment),
        }
        return;
    }
    let installs = matches!(name, "pip" | "npm" | "pnpm" | "uv")
        && words
            .get(1)
            .is_some_and(|w| matches!(*w, "ci" | "install" | "sync"));
    match lookup(&TOOLS, name) {
        Some(c) => found.checker(c, file, segment),
        None if installs => {}
        None => found.unknown(file, segment),
    }
}

/// Read one hook or CI file. `shell` is a plain script (a husky hook), not YAML.
fn scan(found: &mut Found, file: &str, text: &str, shell: bool) {
    let lines: Vec<&str> = text.lines().collect();
    if shell {
        // Indented by one, every line belongs to the block under column 0.
        let indented: Vec<String> = lines.iter().map(|l| format!(" {l}")).collect();
        let indented: Vec<&str> = indented.iter().map(String::as_str).collect();
        for line in block(&indented, 0, false).0 {
            command(found, file, &line);
        }
        return;
    }
    let mut at = 0;
    let mut hook = Hook::None;
    while let Some(line) = lines.get(at) {
        at += 1;
        if line.trim_start().starts_with('#') {
            continue;
        }
        let Some((column, key, value)) = key_value(line) else {
            continue;
        };
        // CircleCI's long form of a run step nests the shell text under command.
        let key = if file == ".circleci/config.yml" && key == "command" {
            "run"
        } else {
            key
        };
        match key {
            "id" if file.starts_with(".pre-commit") => {
                unknown_hook(found, file, &hook);
                let id = plain(value);
                hook = match lookup(&TOOLS, id) {
                    Some(c) => {
                        found.checker(c, file, &format!("hook {id}"));
                        Hook::Known
                    }
                    None => Hook::Unknown(id.to_owned()),
                };
            }
            "uses" => action(found, file, plain(value)),
            "entry" | "run" | "script" | "before_script" | "after_script" => {
                let rest = lines.get(at..).unwrap_or_default();
                // An empty value is a command list, or a table such as `defaults: run:` that holds no command.
                // A comment alone leaves the value empty.
                let list = value.is_empty() || value.starts_with('#');
                if list
                    && !rest
                        .iter()
                        .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
                        .is_some_and(|l| l.trim().starts_with("- "))
                {
                    continue;
                }
                let commands = if list || value.starts_with(['|', '>']) {
                    let (commands, taken) = block(rest, column, list);
                    at += taken;
                    if value.starts_with('>') {
                        vec![commands.join(" ")]
                    } else {
                        commands
                    }
                } else {
                    vec![plain(value).to_owned()]
                };
                // A known hook is named already; the entry of an unknown one stands for it, known or not.
                if key == "entry" {
                    let known = matches!(hook, Hook::Known);
                    hook = Hook::None;
                    if known {
                        continue;
                    }
                }
                for c in commands {
                    command(found, file, &c);
                }
            }
            _ => {}
        }
    }
    unknown_hook(found, file, &hook);
}

/// The pre-commit hook being read: an unknown id waits for its `entry:`, which says what a local hook runs.
enum Hook {
    None,
    Known,
    Unknown(String),
}

fn unknown_hook(found: &mut Found, file: &str, hook: &Hook) {
    if let Hook::Unknown(id) = hook {
        found.unknown(file, &format!("hook {id}"));
    }
}

fn action(found: &mut Found, file: &str, uses: &str) {
    let name = uses.split('@').next().unwrap_or(uses);
    if let Some((_, checker)) = ACTIONS.iter().find(|(prefix, _)| name.starts_with(prefix)) {
        found.checker(checker, file, &format!("uses {name}"));
    } else if !SETUP_ACTIONS.iter().any(|prefix| name.starts_with(prefix)) {
        found.unknown(file, &format!("uses {name}"));
    }
}

/// The hook and CI files of `dir`, as (path relative to it, text).
fn sources(dir: &Path) -> Result<Vec<(String, String)>, String> {
    let read = |name: &str| {
        std::fs::read_to_string(dir.join(name)).map_err(|e| format!("cannot read {name}: {e}"))
    };
    let mut out = Vec::new();
    for source in SOURCES {
        let path = dir.join(source);
        if path.is_file() {
            out.push((source.to_owned(), read(source)?));
        } else if path.is_dir() {
            let entries =
                std::fs::read_dir(&path).map_err(|e| format!("cannot read {source}: {e}"))?;
            let mut names = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|e| format!("cannot read {source}: {e}"))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let yaml = Path::new(&name).extension().is_some_and(|x| {
                    x.eq_ignore_ascii_case("yml") || x.eq_ignore_ascii_case("yaml")
                });
                if yaml {
                    names.push(format!("{source}/{name}"));
                }
            }
            names.sort();
            for name in names {
                let text = read(&name)?;
                out.push((name, text));
            }
        }
    }
    Ok(out)
}

/// A TOML string of a checker name.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The proposal for the repository at `dir`: a policy file that extends the default, with what was not recognised as
/// comments, so the whole output can be saved and edited.
///
/// # Errors
/// No hook or CI file under `dir`, or one that cannot be read.
pub fn propose(dir: &Path) -> Result<String, String> {
    let files = sources(dir)?;
    if files.is_empty() {
        return Err(format!(
            "no hook or CI file under {}; looked for {}",
            dir.display(),
            SOURCES.join(", ")
        ));
    }
    let mut found = Found::default();
    for (name, text) in &files {
        scan(&mut found, name, text, name.starts_with(".husky"));
    }
    Ok(render(&files, &found))
}

fn render(files: &[(String, String)], found: &Found) -> String {
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    let mut text = format!(
        "# Proposed by `ommascore propose-required` from {}.\n\
         # A name must equal the `checker` field of that tool's records (a trailing version is ignored): check each\n\
         # one, then use the file with `--policy-file`.\n\
         name = \"project\"\nversion = 1\nextends = \"strict@2\"\n\n[accept]\nrequired_checkers = [\n",
        names.join(", ")
    );
    for (checker, from) in &found.checkers {
        // Writing to a String cannot fail.
        let _ignored = writeln!(text, "    {},  # {from}", quoted(checker));
    }
    text.push(']');
    if !found.unknown.is_empty() {
        text.push_str("\n\n# Not recognised; add by hand what writes records:");
        for what in &found.unknown {
            let _ignored = write!(text, "\n#   {what}");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(file: &str, text: &str) -> (Vec<String>, Vec<String>) {
        let mut found = Found::default();
        scan(&mut found, file, text, file.starts_with(".husky"));
        (
            found.checkers.into_keys().collect(),
            found.unknown.into_iter().collect(),
        )
    }

    #[test]
    fn hooks_are_read_by_id_and_a_local_hook_by_its_entry() {
        let text = "repos:\n  - repo: x\n    hooks:\n      - id: ruff-check\n      - id: trailing-whitespace\n  \
                    - repo: local\n    hooks:\n      - id: types\n        entry: uv run --locked basedpyright\n      \
                    - id: own\n        entry: scripts/own.sh --all\n";
        let (checkers, unknown) = read(".pre-commit-config.yaml", text);
        assert_eq!(checkers, ["basedpyright", "ruff"]);
        assert_eq!(
            unknown,
            [
                ".pre-commit-config.yaml: hook trailing-whitespace",
                ".pre-commit-config.yaml: scripts/own.sh --all",
            ]
        );
    }

    #[test]
    fn workflow_steps_are_read_and_the_opaque_ones_printed() {
        let text = "jobs:\n  gate:\n    steps:\n      - uses: actions/checkout@abc # v7\n      \
                    - uses: gitleaks/gitleaks-action@abc\n      - uses: who/knows@v1\n      \
                    - run: cargo clippy --locked && cargo build\n      - name: more\n        run: |\n          \
                    # a comment\n          uv sync --locked\n          uv run --group dev \\\n            \
                    pytest -q\n          just q-check\n";
        let (checkers, unknown) = read(".github/workflows/ci.yml", text);
        assert_eq!(checkers, ["clippy", "gitleaks", "junit-xml"]);
        assert_eq!(
            unknown,
            [
                ".github/workflows/ci.yml: just q-check",
                ".github/workflows/ci.yml: uses who/knows",
            ]
        );
    }

    #[test]
    fn circleci_run_commands_include_blocks_and_unknown_tools() {
        let text = "steps:\n  - run:\n      name: lint\n      command: ruff check .\n  \
                    - run:\n      command: |\n        cargo clippy\n        just q-check\n";
        let (checkers, unknown) = read(".circleci/config.yml", text);
        assert_eq!(checkers, ["clippy", "ruff"]);
        assert_eq!(unknown, [".circleci/config.yml: just q-check"]);
        assert_eq!(read(".github/workflows/ci.yml", text), (vec![], vec![]));
    }

    #[test]
    fn a_script_list_and_a_husky_hook_are_commands() {
        let (checkers, unknown) = read(
            ".gitlab-ci.yml",
            "lint:\n  script:\n  - npx eslint .\n  - make all\n",
        );
        assert_eq!(checkers, ["eslint"]);
        assert_eq!(unknown, [".gitlab-ci.yml: make all"]);
        let (checkers, _) = read(
            ".gitlab-ci.yml",
            "lint:\n  script:\n  # lint first\n  - npx eslint .\n# and types\n  - vue-tsc\n",
        );
        assert_eq!(checkers, ["eslint", "vue-tsc"]);
        let (checkers, _) = read(
            ".gitlab-ci.yml",
            "lint:\n  before_script: # setup\n  - vue-tsc\n  script: # run linters\n  - npx eslint .\n",
        );
        assert_eq!(checkers, ["eslint", "vue-tsc"]);
        let (checkers, _) = read(
            ".husky/pre-commit",
            "#!/bin/sh\npnpm exec vue-tsc --noEmit\n",
        );
        assert_eq!(checkers, ["vue-tsc"]);
    }

    #[test]
    fn a_quoted_command_with_a_hash_is_recognised() {
        let text = "jobs:\n  lint:\n    steps:\n      \
                    - run: \"ruff check # lint\"\n      \
                    - run: 'basedpyright # types' # trailing comment\n      \
                    - run: \"echo \\\"a # b\\\" && shellcheck scripts/a.sh\" # escaped\n      \
                    - run: 'echo ''a # b'' && yamllint .' # doubled single quote\n";
        let (checkers, unknown) = read(".github/workflows/ci.yml", text);
        assert_eq!(checkers, ["basedpyright", "ruff", "shellcheck", "yamllint"]);
        assert!(unknown.is_empty(), "{unknown:?}");
    }

    #[test]
    fn an_unreadable_workflow_is_an_error_not_a_shorter_proposal() {
        let dir = std::env::temp_dir().join(format!("ommascore-propose-{}", std::process::id()));
        let workflows = dir.join(".github/workflows");
        std::fs::create_dir_all(&workflows).unwrap();
        std::fs::write(workflows.join("a.yml"), "steps:\n  - run: cargo clippy\n").unwrap();
        std::fs::write(workflows.join("b.yml"), [0xff, 0xfe]).unwrap();
        let result = propose(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let err = result.unwrap_err();
        assert!(err.contains("cannot read .github/workflows/b.yml"), "{err}");
    }

    #[test]
    fn the_proposal_is_a_policy_file_that_parses() {
        let mut found = Found::default();
        found.checker("ruff", "f", "hook ruff");
        found.unknown("f", "make all");
        let text = render(&[("f".to_owned(), String::new())], &found);
        let policy = ommascore_core::Policy::parse(&text).unwrap();
        assert_eq!(policy.accept.required_checkers, ["ruff"]);
        assert!(!policy.is_looser_than_default());
        assert!(text.contains("#   f: make all"), "{text}");
    }
}
