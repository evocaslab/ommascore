//! A small checker built on the crate: one rule about a text, one about a file tree, and the two about skips.

use std::collections::BTreeMap;

use ommascore_rules::{
    Autofix, Basis, Catalogue, Comment, Example, Judged, Located, Policy, Rule, SKIP_NO_REASON,
    SKIP_UNUSED, Usage,
};

pub const TEXT_RULE: &str = "demo-trailing-space";
pub const TREE_RULE: &str = "demo-licence";

pub static CATALOGUE: Catalogue = Catalogue {
    tool: "demo",
    version: "1.2.0",
    prefix: "demo-",
    language: "dockerfile",
    rules: &[
        Rule {
            id: TEXT_RULE,
            name: "no trailing space",
            what: "A line ends in a space.",
            why: "It shows up as noise in a diff.",
            bad: Example::text("FROM a \nUSER 1\n"),
            good: Example::text("FROM a\nUSER 1\n"),
            fix: "Remove the space.",
            autofix: Autofix::Safe,
            weight: 40,
            basis: Basis::Sourced("https://example.com/spaces"),
            since: "1.0.0",
            options: &["also"],
        },
        Rule {
            id: TREE_RULE,
            name: "licence file",
            what: "The folder has no `LICENSE`.",
            why: "Nobody may use code without one.",
            bad: Example::files(&[("README.md", "```sh\nmake\n```\n")]),
            good: Example::Files {
                files: &[("LICENSE", "MIT"), ("README.md", "# a\n")],
                args: &["--name", "LICENSE"],
            },
            fix: "Add the file.",
            autofix: Autofix::No,
            weight: 60,
            basis: Basis::Measured("3 of 10 repos had none"),
            since: "1.1.0",
            options: &[],
        },
        Rule {
            id: "demo-skip-no-reason",
            name: "a skip needs a reason",
            what: "A skip gives no reason.",
            why: "An exception nobody can explain cannot be reviewed.",
            bad: Example::text("# skip demo-trailing-space\nFROM a\n"),
            good: Example::text("# skip demo-trailing-space kept\nFROM a \n"),
            fix: "Add the reason.",
            autofix: Autofix::No,
            weight: 50,
            basis: Basis::Judgment,
            since: "1.0.0",
            options: &[],
        },
        Rule {
            id: "demo-skip-unused",
            name: "a skip that matches nothing",
            what: "A skip matches no finding.",
            why: "It hides the next real finding.",
            bad: Example::text("# skip demo-trailing-space kept\nFROM a\n"),
            good: Example::text("FROM a\n"),
            fix: "Remove the skip.",
            autofix: Autofix::No,
            weight: 50,
            basis: Basis::Judgment,
            since: "1.0.0",
            options: &[],
        },
    ],
};

/// What the checker reads: a text is a tree of one `Dockerfile`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    pub files: BTreeMap<String, String>,
}

pub fn load(example: &Example) -> Tree {
    let files = match *example {
        Example::Text { text } => vec![("Dockerfile", text)],
        Example::Files { files, .. } => files.to_vec(),
    };
    let owned = |(path, text): (&str, &str)| (path.to_owned(), text.to_owned());
    Tree {
        files: files.into_iter().map(owned).collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    pub line: Option<usize>,
}

impl Located for Finding {
    fn rule(&self) -> &str {
        self.rule
    }

    fn line(&self) -> Option<usize> {
        self.line
    }
}

/// The findings of a tree, and the comments `# skip <rule> [<reason>]`, each for the line below it.
pub fn scan(tree: &Tree) -> (Vec<Finding>, Vec<Comment>) {
    let mut found = Vec::new();
    let mut comments = Vec::new();
    match tree.files.get("Dockerfile") {
        Some(text) => {
            for (line, text) in (1..).zip(text.lines()) {
                if text.ends_with(' ') {
                    found.push(Finding {
                        rule: TEXT_RULE,
                        line: Some(line),
                    });
                }
                if let Some(skip) = text.strip_prefix("# skip ") {
                    let (rule, reason) = skip.split_once(' ').unwrap_or((skip, ""));
                    comments.push(Comment {
                        line,
                        covers: line + 1..=line + 1,
                        rules: vec![rule.to_owned()],
                        group: false,
                        reason: Some(reason.to_owned()),
                        added: Some("2026-12-24".to_owned()),
                    });
                }
            }
        }
        None if !tree.files.contains_key("LICENSE") => found.push(Finding {
            rule: TREE_RULE,
            line: None,
        }),
        None => {}
    }
    (found, comments)
}

pub fn judge(tree: &Tree, policy: &Policy, usage: &mut Usage) -> Judged<Finding> {
    let (found, comments) = scan(tree);
    policy.judge("Dockerfile", found, &comments, |_| true, usage)
}

pub fn raised(tree: &Tree) -> Vec<String> {
    let judged = judge(tree, &Policy::default(), &mut Usage::default());
    let own = judged.kept.iter().map(|finding| finding.rule);
    own.chain(judged.problems.iter().map(|problem| problem.rule))
        .map(str::to_owned)
        .collect()
}

/// The safe fix: no line that counts as a finding ends in a space.
pub fn fix(tree: &Tree) -> Tree {
    let judged = judge(tree, &Policy::default(), &mut Usage::default());
    let mut fixed = tree.clone();
    if let Some(text) = fixed.files.get_mut("Dockerfile") {
        let lines = (1..).zip(text.lines()).map(|(line, text)| {
            let counts = judged.kept.iter().any(|f| f.line == Some(line));
            let text = if counts { text.trim_end() } else { text };
            format!("{text}\n")
        });
        *text = lines.collect();
    }
    fixed
}

/// What a config may name: checks of another tool, and rules by either name.
pub fn known(id: &str) -> bool {
    id.starts_with("other/") || CATALOGUE.find(id).is_some()
}

/// The ids of the two rules about skips are the ones the policy raises, behind the prefix.
pub const SKIP_RULES: [&str; 2] = [SKIP_NO_REASON, SKIP_UNUSED];
