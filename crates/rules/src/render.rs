//! The catalogue as text: the rule list, the explanation of one rule and the Markdown page.

use crate::{Basis, Catalogue, Example, Policy, Rule};

/// Add one line to a `String`; unlike `writeln!` there is no result to drop.
macro_rules! say {
    ($out:expr, $($arg:tt)*) => {
        $out.extend([format!($($arg)*), "\n".to_owned()])
    };
}

/// Text from a config or a comment, safe for a terminal: control characters and those that change the direction of
/// text or end a line are escaped.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control()
            || matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

fn state(policy: &Policy, id: &str) -> String {
    match (policy.off(id), policy.limits(id)) {
        (Some(reason), _) => format!("off: {}", plain(reason)),
        (None, Some((paths, _))) => format!("on for {}", plain(&paths.join(", "))),
        (None, None) => "on".to_owned(),
    }
}

fn path_skips(out: &mut String, policy: &Policy, id: &str) {
    for (skip, reason) in policy.path_skips(id) {
        say!(
            out,
            "  skipped for {}: {}",
            plain(&skip.path),
            plain(reason)
        );
    }
}

impl Catalogue {
    /// One line per rule: id, weight, whether it is on, fix and name. The skips of the config stand below their rule,
    /// and the checks outside the catalogue that the config names come last.
    #[must_use]
    pub fn list(&self, policy: &Policy) -> String {
        let width = self.rules.iter().map(|rule| rule.id.len()).max();
        let width = width.unwrap_or_default() + 1;
        let mut out = String::new();
        for rule in self.rules {
            let state = state(policy, rule.id);
            say!(
                out,
                "{:<width$} {:>3}  {state:<4}  fix: {:<6}  {}",
                rule.id,
                rule.weight,
                rule.autofix.name(),
                rule.name
            );
            path_skips(&mut out, policy, rule.id);
        }
        for id in policy.outsiders(self) {
            let state = state(policy, id);
            say!(out, "{:<width$}   -  {state}", plain(id));
            path_skips(&mut out, policy, id);
        }
        out
    }

    /// One rule in full; `None` for an id the catalogue does not have.
    #[must_use]
    pub fn explain(&self, id: &str) -> Option<String> {
        let rule = self.find(id)?;
        let basis = match rule.basis {
            Basis::Sourced(link) => format!("sourced: {link}"),
            Basis::Measured(what) => format!("measured: {what}"),
            Basis::Judgment => "judgment".to_owned(),
        };
        let mut out = format!("{}: {}\n\n", rule.id, rule.name);
        say!(out, "What: {}", rule.what);
        say!(out, "Why: {}", rule.why);
        say!(out, "Fix: {}", rule.fix);
        say!(out, "Auto-fix: {}", rule.autofix.name());
        say!(out, "Weight: {}", rule.weight);
        say!(out, "Basis: {basis}");
        say!(out, "Since: {}", rule.since);
        if !rule.options.is_empty() {
            say!(out, "Options: {}", rule.options.join(", "));
        }
        out.push_str("\nRaises it");
        plain_example(&mut out, rule.bad);
        out.push_str("\nDoes not");
        plain_example(&mut out, rule.good);
        Some(out)
    }

    /// One Markdown section per rule. The tool puts its own title and introduction above them.
    #[must_use]
    pub fn markdown(&self) -> String {
        self.rules
            .iter()
            .map(|rule| self.section(rule))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn section(&self, rule: &Rule) -> String {
        let basis = match rule.basis {
            Basis::Sourced(link) => format!("[source]({link})"),
            Basis::Measured(what) => format!("measured: {what}"),
            Basis::Judgment => "judgment".to_owned(),
        };
        let options = if rule.options.is_empty() {
            String::new()
        } else {
            format!(", options: `{}`", rule.options.join("`, `"))
        };
        let mut out = format!(
            "## {}\n\n**{}** (weight {}, basis: {basis}, auto-fix: {}, since {}{options})\n\n{}\n\n{}\n\n",
            rule.id,
            rule.name,
            rule.weight,
            rule.autofix.name(),
            rule.since,
            rule.what,
            rule.why
        );
        out.push_str("Raises it");
        self.fenced_example(&mut out, rule.bad);
        out.push_str("Does not");
        self.fenced_example(&mut out, rule.good);
        say!(out, "Fix: {}", rule.fix);
        out
    }

    /// The rest of the line `Raises it`, then the example in code blocks and an empty line.
    fn fenced_example(&self, out: &mut String, example: Example) {
        match example {
            Example::Text { text } => {
                out.push_str(":\n\n");
                fence(out, self.language, text);
            }
            Example::Files { files, args } => {
                if args.is_empty() {
                    out.push_str(":\n\n");
                } else {
                    say!(out, ", with `{}`:\n", args.join(" "));
                }
                for (path, text) in files {
                    say!(out, "`{path}`\n");
                    fence(out, "text", text);
                }
            }
        }
    }
}

/// A code block and an empty line; the fence is longer than any run of backticks in the text.
fn fence(out: &mut String, language: &str, text: &str) {
    let longest = text.split(|c| c != '`').map(str::len).max();
    let ticks = "`".repeat(longest.unwrap_or_default().max(2) + 1);
    let end = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    say!(out, "{ticks}{language}\n{text}{end}{ticks}\n");
}

/// The rest of the line `Raises it`, then the example, indented.
fn plain_example(out: &mut String, example: Example) {
    match example {
        Example::Text { text } => {
            out.push_str(":\n");
            indent(out, text);
        }
        Example::Files { files, args } => {
            if args.is_empty() {
                out.push_str(":\n");
            } else {
                say!(out, ", with {}:", args.join(" "));
            }
            for (path, text) in files {
                say!(out, "  --- {path}");
                indent(out, text);
            }
        }
    }
}

fn indent(out: &mut String, text: &str) {
    for line in text.trim_end().lines() {
        let line = format!("    {line}");
        say!(out, "{}", line.trim_end());
    }
}
