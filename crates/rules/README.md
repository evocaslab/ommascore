<img alt="ommascore" src="https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/generated/banner.svg" width="96">

# ommascore-rules

What a checker needs around its own rules, by [the shape of a checker's rules](https://github.com/evocaslab/ommascore/blob/main/docs/rule-shape.md): a catalogue,
a policy, skips that need a reason, records and fixes. The tool keeps its rules, its parsers and its command line.

There is no plugin system: a tool calls the functions it needs.

| Part | Use |
| --- | --- |
| `Catalogue`, `Rule`, `Basis`, `Autofix`, `Example` | one entry per rule, `const` data in the tool |
| `Config::parse`, `Policy::new` | every rule is on until the config narrows it; an unknown key, id or option is an error |
| `Policy::judge`, `Policy::problems` | sort findings into those that count and those skipped; raise `skip-no-reason`, `skip-unused` |
| `Catalogue::list`, `explain`, `markdown` | the text of `rules` and `explain <id>`, and the sections of a rules page |
| `Catalogue::export` | the rules as [`rule-catalogue/1`](https://github.com/evocaslab/ommascore/blob/main/schema/rule-catalogue-1.schema.json) data |
| `Records` | `check-result/1` records of findings, skipped findings and rules that said nothing |
| `Change` | the diff of a fix, and a write that replaces the file in one step |
| `example_problems` | for a test: what is wrong with the catalogue |

## The catalogue

An example is one text or a small file tree with the arguments of the check:

```rust
use ommascore_rules::{Autofix, Basis, Catalogue, Example, Rule};

static CATALOGUE: Catalogue = Catalogue {
    tool: "my-checker",
    version: env!("CARGO_PKG_VERSION"),
    prefix: "my-",
    language: "text",
    rules: &[Rule {
        id: "my-licence",
        name: "licence file",
        what: "The folder has no `LICENSE`.",
        why: "Nobody may use code without one.",
        bad: Example::files(&[("README.md", "# a\n")]),
        good: Example::files(&[("LICENSE", "MIT"), ("README.md", "# a\n")]),
        fix: "Add the file.",
        autofix: Autofix::No,
        weight: 60,
        basis: Basis::Judgment,
        since: "0.1.0",
        options: &[],
    }],
};
```

`Example::text("...")` is the other form. A real catalogue also has entries for `skip-no-reason` and `skip-unused`
(with the tool's prefix, if it has one).

All fields are required, also in the export, so a missing one never has to be guessed. How serious a finding is
(`fail`, or `warn` for advice) is up to the finding, not the entry.

## The config

```toml
[rules.my-licence]
enabled = false            # or: paths = ["src/**"], options = { key = ["value"] }
reason = "a private repo"  # without it the rule stays on and skip-no-reason is raised

[[skip]]
rule = "my-licence"
path = "examples/**"
reason = "examples have none"
added = "2026-12-24"
```

In a path `*` stays inside one folder and `**` crosses folders. The tool finds and reads the file; `Config::parse`
takes its text.

`Policy::new` takes the catalogue, the config, the skips of this run and a function that knows the ids outside the
catalogue, such as those of another tool. A config and a run may use a rule's short name (`licence`); findings,
comments and the other methods use the full id. `skip-no-reason` and `skip-unused` cannot be set, turned off or
skipped.

## The example test

```rust,ignore
#[test]
fn the_catalogue_tells_the_truth() {
    assert_eq!(example_problems(&CATALOGUE, load, raised, fix), Vec::<String>::new());
}
```

`load` makes the tool's input from an example, `raised` gives the ids an input breaks, `fix` applies the safe fixes
(`T::clone` when there are none). It checks that each bad example raises its rule and each good one does not, that a
safe fix ends the finding, that a second fix changes nothing, and that the entries are complete.

[`tests/checker.rs`](https://github.com/evocaslab/ommascore/blob/main/crates/rules/tests/checker.rs) is a whole small tool with a text rule
and a file-tree rule. Which code of two real checkers this replaces:
[the fit](https://github.com/evocaslab/ommascore/blob/main/docs/research/261224-shared-rules-fit.md).

## Limits

- A command-line skip has no date, so in a verdict its suppression does not hold.
- A finding of a rule that is off or limited to other paths does not count: `Policy::judge` returns it in `dropped`
  with the reason, for the tool to print. `Records::quiet` has the record that says so; call it for every path, or once
  without a path.
- `list` and `Problem::detail` escape control characters. A `Skip::reason`, a record and the export hold the text as
  it was written: escape it before you print it.
- `Change::write` refuses a file that changed since it was read, but a change in the instant before the rename is lost.
  The file is a new one: another hard link keeps the old content, and under `sudo` the owner becomes root.
- One record per finding: a tool that wants one record per rule merges them itself.
