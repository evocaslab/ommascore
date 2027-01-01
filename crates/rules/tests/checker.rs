//! The crate used the way a tool uses it: one catalogue with a text rule and a file-tree rule, every output, the
//! policy, the records and the example test.
//!
//! `UPDATE_SCHEMA=1 cargo test -p ommascore-rules --test checker` (part of `just q-schema`) rewrites
//! `schema/rule-catalogue-1.schema.json`.

mod common;

use std::fs;
use std::path::Path;

use common::{CATALOGUE, SKIP_RULES, TEXT_RULE, TREE_RULE, fix, judge, load, outside, raised};
use ommascore_core::{CheckResult, Outcome, Suppression};
use ommascore_rules::{
    Autofix, Basis, CATALOGUE_SCHEMA_ID, Catalogue, Config, ConfigError, Example, Export, Origin,
    Policy, Records, Rule, RunSkip, Skip, Usage, example_problems,
};
use serde_json::{Value, json};

const CONFIG: &str = r#"
[rules.demo-trailing-space]
paths = ["docker/**"]
reason = "only ours"
options = { also = ["tabs"] }
[rules.demo-licence]
enabled = false
reason = "a private repo"
[rules."other/X1"]
enabled = false
reason = "not our style"
"#;

fn policy(text: &str, run: Vec<RunSkip>) -> Result<Policy, ConfigError> {
    Policy::new(&CATALOGUE, Config::parse(text)?, run, outside)
}

fn run_skip(rule: &str, reason: Option<&str>) -> RunSkip {
    RunSkip {
        rule: rule.to_owned(),
        reason: reason.map(str::to_owned),
    }
}

fn schema() -> Value {
    let generator = schemars::generate::SchemaSettings::default()
        .for_serialize()
        .into_generator();
    generator.into_root_schema_for::<Export>().to_value()
}

// The catalogue and its outputs.

#[test]
fn every_example_behaves_as_it_says_and_a_second_fix_changes_nothing() {
    assert_eq!(
        example_problems(&CATALOGUE, load, raised, fix),
        Vec::<String>::new()
    );
}

#[test]
fn a_rule_is_found_with_and_without_the_prefix() {
    assert_eq!(CATALOGUE.find("licence").unwrap().id, TREE_RULE);
    assert_eq!(CATALOGUE.find(TREE_RULE).unwrap().id, TREE_RULE);
    assert_eq!(CATALOGUE.find("nope"), None);
    for id in SKIP_RULES {
        assert!(CATALOGUE.find(id).is_some(), "{id}");
    }
}

#[test]
fn the_list_shows_what_the_config_narrows() {
    assert_eq!(
        CATALOGUE.list(&policy(CONFIG, Vec::new()).unwrap()),
        "\
demo-trailing-space   40  on for docker/**  fix: safe    no trailing space
demo-licence          60  off: a private repo  fix: none    licence file
demo-skip-no-reason   50  on    fix: none    a skip needs a reason
demo-skip-unused      50  on    fix: none    a skip that matches nothing
other/X1               -  off: not our style
"
    );
}

#[test]
fn explain_prints_a_text_and_a_file_tree() {
    assert_eq!(
        CATALOGUE.explain("trailing-space").unwrap(),
        "\
demo-trailing-space: no trailing space

What: A line ends in a space.
Why: It shows up as noise in a diff.
Fix: Remove the space.
Auto-fix: safe
Weight: 40
Basis: sourced: https://example.com/spaces
Since: 1.0.0
Options: also

Raises it:
    FROM a
    USER 1

Does not:
    FROM a
    USER 1
"
    );
    let tree = CATALOGUE.explain(TREE_RULE).unwrap();
    assert!(
        tree.ends_with(
            "\
Basis: measured: 3 of 10 repos had none
Since: 1.1.0

Raises it:
  --- README.md
    ```sh
    make
    ```

Does not, with --name LICENSE:
  --- LICENSE
    MIT
  --- README.md
    # a
"
        ),
        "{tree}"
    );
    assert_eq!(CATALOGUE.explain("nope"), None);
}

#[test]
fn the_markdown_page_holds_a_text_and_a_file_tree() {
    let page = CATALOGUE.markdown();
    let text = "\
## demo-trailing-space

**no trailing space** (weight 40, basis: [source](https://example.com/spaces), auto-fix: safe, since 1.0.0, options: `also`)

A line ends in a space.

It shows up as noise in a diff.

Raises it:

```dockerfile
FROM a\x20
USER 1
```

Does not:

```dockerfile
FROM a
USER 1
```

Fix: Remove the space.

## demo-licence
";
    assert!(page.starts_with(text), "{page}");
    let tree = "\
Raises it:

`README.md`

````text
```sh
make
```
````

Does not, with `--name LICENSE`:

`LICENSE`

```text
MIT
```

`README.md`

```text
# a
```

Fix: Add the file.
";
    assert!(page.contains(tree), "{page}");
    assert!(page.ends_with("Fix: Remove the skip.\n"), "{page}");
}

#[test]
fn the_export_has_both_example_forms_and_fits_its_schema() {
    let validator = jsonschema::validator_for(&schema()).unwrap();
    let all_on = serde_json::to_value(CATALOGUE.export(&Policy::default())).unwrap();
    assert!(validator.is_valid(&all_on), "{all_on:#}");
    assert_eq!(all_on["schema"], CATALOGUE_SCHEMA_ID);
    assert_eq!(all_on["tool"], "demo");
    assert_eq!(all_on["version"], "1.2.0");
    assert_eq!(
        all_on["rules"][0],
        json!({
            "id": TEXT_RULE,
            "name": "no trailing space",
            "what": "A line ends in a space.",
            "why": "It shows up as noise in a diff.",
            "bad": {"text": "FROM a \nUSER 1\n"},
            "good": {"text": "FROM a\nUSER 1\n"},
            "fix": "Remove the space.",
            "autofix": "safe",
            "weight": 40,
            "basis": {"kind": "sourced", "detail": "https://example.com/spaces"},
            "since": "1.0.0",
            "options": ["also"],
            "on": true,
        })
    );
    let tree = &all_on["rules"][1];
    assert_eq!(
        tree["good"],
        json!({"files": {"LICENSE": "MIT", "README.md": "# a\n"}, "args": ["--name", "LICENSE"]})
    );
    assert_eq!(tree["bad"]["args"], json!([]));
    assert_eq!(tree["autofix"], "none");
    assert_eq!(all_on["rules"][2]["basis"], json!({"kind": "judgment"}));

    let policy = policy(CONFIG, Vec::new()).unwrap();
    let narrowed = serde_json::to_value(CATALOGUE.export(&policy)).unwrap();
    assert!(validator.is_valid(&narrowed), "{narrowed:#}");
    let rules = &narrowed["rules"];
    assert_eq!(rules[0]["on"], true);
    assert_eq!(rules[0]["paths"], json!(["docker/**"]));
    assert_eq!(rules[0]["reason"], "only ours");
    assert_eq!(rules[1]["on"], false);
    assert_eq!(rules[1]["reason"], "a private repo");
}

#[test]
fn the_schema_refuses_what_is_not_an_export() {
    let validator = jsonschema::validator_for(&schema()).unwrap();
    let good = serde_json::to_value(CATALOGUE.export(&Policy::default())).unwrap();
    for (pointer, key, value) in [
        ("", "schema", json!("rule-catalogue/2")),
        ("", "extra", json!(1)),
        ("/rules/0", "extra", json!(1)),
        ("/rules/0", "id", json!("Not Kebab")),
        ("/rules/0", "weight", json!(101)),
        ("/rules/0", "why", json!("")),
        ("/rules/0", "autofix", json!("maybe")),
        ("/rules/0", "bad", json!("a bare text")),
        ("/rules/0", "bad", json!({"text": "a", "files": {}})),
        ("/rules/0", "basis", json!({"kind": "sourced"})),
        ("/rules/0", "on", json!(false)),
        ("/rules/0", "reason", json!(null)),
        ("/rules/0", "paths", json!(["a"])),
    ] {
        let mut bad = good.clone();
        bad.pointer_mut(pointer).unwrap()[key] = value;
        assert!(!validator.is_valid(&bad), "{pointer}/{key}");
    }
    // Without a config an entry has only the fields that are always there, so each of them is required.
    let entry = good["rules"][0].as_object().unwrap();
    assert_eq!(entry.len(), 13);
    for field in entry.keys() {
        let mut bad = good.clone();
        bad["rules"][0].as_object_mut().unwrap().remove(field);
        assert!(!validator.is_valid(&bad), "{field} is required");
    }
}

#[test]
fn skips_of_the_config_are_in_the_export_and_the_list() {
    let config = "[[skip]]\nrule = \"demo-licence\"\npath = \"examples/**\"\nreason = \"examples have none\"\n\
                  added = \"2026-12-24\"\n\
                  [[skip]]\nrule = \"demo-licence\"\npath = \"no-reason/**\"\n\
                  [[skip]]\nrule = \"other/X1\"\npath = \"old/**\"\nreason = \"legacy\"\n";
    let policy = policy(config, Vec::new()).unwrap();
    let export = serde_json::to_value(CATALOGUE.export(&policy)).unwrap();
    assert_eq!(
        export["rules"][1]["skips"],
        json!([{"path": "examples/**", "reason": "examples have none", "added": "2026-12-24"}])
    );
    assert_eq!(
        export["outside"],
        json!([{"id": "other/X1", "on": true, "skips": [{"path": "old/**", "reason": "legacy"}]}])
    );
    let validator = jsonschema::validator_for(&schema()).unwrap();
    assert!(validator.is_valid(&export), "{export:#}");
    let mut bad = export;
    bad["rules"][1]["skips"][0]
        .as_object_mut()
        .unwrap()
        .remove("reason");
    assert!(!validator.is_valid(&bad), "a skip needs its reason");

    let list = CATALOGUE.list(&policy);
    let rule = "licence file\n  skipped for examples/**: examples have none\ndemo-skip-no-reason";
    assert!(list.contains(rule), "{list}");
    let outside = "other/X1               -  on\n  skipped for old/**: legacy\n";
    assert!(list.ends_with(outside), "{list}");
}

#[test]
fn a_config_cannot_send_control_characters_to_the_terminal() {
    let config = "[rules.demo-licence]\nenabled = false\nreason = \"a\\u001b[2J\\nb\\u202e\"\n\
                  [[skip]]\nrule = \"demo-licence\"\npath = \"a\\u001b[2J\"\n";
    let policy = policy(config, Vec::new()).unwrap();
    let list = CATALOGUE.list(&policy);
    assert!(
        list.contains(r"off: a\u{1b}[2J\nb\u{202e}  fix"),
        "{list:?}"
    );
    let (problems, _) = policy.problems(&Usage::default());
    assert!(
        problems[0].detail.contains(r"for a\u{1b}[2J gives"),
        "{problems:?}"
    );
}

#[test]
fn the_committed_schema_is_current() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/rule-catalogue-1.schema.json");
    let text = format!("{}\n", serde_json::to_string_pretty(&schema()).unwrap());
    if std::env::var_os("UPDATE_SCHEMA").is_some() {
        fs::write(&path, &text).unwrap();
    }
    let committed = fs::read_to_string(&path).unwrap();
    assert_eq!(committed, text, "run `just q-schema`");
}

// The policy.

#[test]
fn every_rule_is_on_without_a_config() {
    let policy = policy("", Vec::new()).unwrap();
    assert_eq!(policy.turned_off().count(), 0);
    let rules = CATALOGUE.export(&policy).rules;
    assert!(rules.iter().all(|rule| rule.state.on));
}

#[test]
fn unknown_keys_ids_and_options_are_errors() {
    for text in [
        "colour = 1",
        "[rules.demo-licence]\nweight = 1",
        "[[skip]]\nrule = \"demo-licence\"\npath = \"a\"\nwhy = \"b\"",
    ] {
        assert!(
            matches!(policy(text, Vec::new()), Err(ConfigError::Read(_))),
            "{text}"
        );
    }
    let option = policy("[rules.demo-licence]\noptions = { x = [] }", Vec::new());
    assert!(matches!(option, Err(ConfigError::UnknownOption { .. })));
    for text in [
        "[rules.no-such]\nenabled = false",
        "[[skip]]\nrule = \"no-such\"\npath = \"a\"",
    ] {
        assert!(
            matches!(policy(text, Vec::new()), Err(ConfigError::UnknownRule(_))),
            "{text}"
        );
    }
    let run = vec![run_skip("no-such", Some("x"))];
    assert!(matches!(policy("", run), Err(ConfigError::UnknownRule(_))));
}

#[test]
fn a_short_name_in_a_config_or_a_run_skip_is_the_rule() {
    let config = "[rules.licence]\nenabled = false\nreason = \"private\"\n\
                  [[skip]]\nrule = \"trailing-space\"\npath = \"Dockerfile\"\nreason = \"old\"\n";
    let by_name = policy(config, Vec::new()).unwrap();
    assert_eq!(by_name.off(TREE_RULE), Some("private"));
    let tree = load(&Example::text("FROM a \n"));
    let judged = judge(&tree, &by_name, &mut Usage::default());
    assert_eq!(judged.skipped.len(), 1);

    let run = vec![run_skip("trailing-space", Some("now"))];
    let judged = judge(&tree, &policy("", run).unwrap(), &mut Usage::default());
    assert_eq!(judged.skipped.len(), 1);

    let twice =
        "[rules.licence]\nenabled = true\n[rules.demo-licence]\nenabled = false\nreason = \"x\"\n";
    let twice = policy(twice, Vec::new());
    assert!(matches!(twice, Err(ConfigError::SetTwice(id)) if id == TREE_RULE));
}

#[test]
fn the_rules_about_skips_cannot_be_narrowed() {
    for id in ["skip-unused", "demo-skip-unused", "demo-skip-no-reason"] {
        let off = format!("[rules.{id}]\nenabled = false\nreason = \"x\"\n");
        let skip = format!("[[skip]]\nrule = \"{id}\"\npath = \"**\"\nreason = \"x\"\n");
        let refused = |result| matches!(result, Err(ConfigError::SkipRule(name)) if name == id);
        assert!(refused(policy(&off, Vec::new())), "{id} off");
        assert!(refused(policy(&skip, Vec::new())), "{id} skipped");
        let run = vec![run_skip(id, Some("x"))];
        assert!(refused(policy("", run)), "{id} skipped for a run");
    }
}

#[test]
fn a_config_narrows_only_with_a_reason() {
    let policy = policy(CONFIG, Vec::new()).unwrap();
    assert_eq!(policy.off(TREE_RULE), Some("a private repo"));
    assert_eq!(policy.outside(TEXT_RULE, "Dockerfile"), Some("only ours"));
    assert_eq!(policy.outside(TEXT_RULE, "docker/a/Dockerfile"), None);
    assert_eq!(policy.option(TEXT_RULE, "also"), ["tabs"]);

    let text = "[rules.demo-licence]\nenabled = false\nreason = \" \"\n\
                [rules.demo-trailing-space]\npaths = [\"docker/**\"]\n";
    let policy = self::policy(text, Vec::new()).unwrap();
    assert_eq!(policy.off(TREE_RULE), None);
    assert_eq!(policy.outside(TEXT_RULE, "Dockerfile"), None);
    let (config, run) = policy.problems(&Usage::default());
    let ids: Vec<_> = config.iter().map(|problem| problem.rule).collect();
    assert_eq!(ids, ["skip-no-reason", "skip-no-reason"]);
    assert_eq!(run, []);
}

#[test]
fn skips_apply_by_comment_config_and_run_and_are_called_unused_otherwise() {
    let tree = load(&Example::text("FROM a \n"));
    let skip = "[[skip]]\nrule = \"demo-trailing-space\"\nreason = \"old\"\npath = ";
    let config = format!("{skip}\"Dockerfile\"\n{skip}\"docs/**\"\n");
    let run = vec![
        run_skip(TEXT_RULE, Some("just now")),
        run_skip(TREE_RULE, Some("later")),
        run_skip(TREE_RULE, None),
    ];
    let policy = policy(&config, run).unwrap();
    let mut usage = Usage::default();
    let judged = judge(&tree, &policy, &mut usage);
    assert_eq!(judged.kept, []);
    assert_eq!(judged.skipped[0].1.origin, Origin::Config);
    // The skip for `docs/**` saw no file there, so nothing is known about it.
    let (config, run) = policy.problems(&usage);
    assert_eq!(config, []);
    let ids: Vec<_> = run.iter().map(|problem| problem.rule).collect();
    assert_eq!(ids, ["skip-unused", "skip-no-reason"]);

    let commented = load(&Example::text("# skip demo-trailing-space kept\nFROM a \n"));
    let judged = judge(&commented, &Policy::default(), &mut Usage::default());
    assert_eq!(judged.kept, []);
    assert_eq!(judged.skipped[0].1.origin, Origin::Comment(1));
}

#[test]
fn a_config_skip_for_a_judged_path_without_a_finding_is_unused() {
    let config =
        "[[skip]]\nrule = \"demo-trailing-space\"\npath = \"Dockerfile\"\nreason = \"old\"\n";
    let policy = policy(config, Vec::new()).unwrap();
    let mut usage = Usage::default();
    let none: Vec<common::Finding> = Vec::new();
    policy.judge("Dockerfile", none, &[], |id| id == TEXT_RULE, &mut usage);

    let (config, run) = policy.problems(&usage);
    let ids: Vec<_> = config.iter().map(|problem| problem.rule).collect();
    assert_eq!(ids, ["skip-unused"]);
    assert_eq!(run, []);
}

#[test]
fn a_skip_of_a_rule_that_did_not_run_is_not_called_unused() {
    let run = vec![run_skip(TREE_RULE, Some("later"))];
    let policy = policy("", run).unwrap();
    let mut usage = Usage::default();
    let none: Vec<common::Finding> = Vec::new();
    policy.judge("Dockerfile", none, &[], |id| id != TREE_RULE, &mut usage);
    assert_eq!(policy.problems(&usage).1, []);
}

#[test]
fn a_dropped_finding_comes_back_with_its_reason() {
    let policy = policy(CONFIG, Vec::new()).unwrap();
    let dropped = |tree| {
        let judged = judge(&tree, &policy, &mut Usage::default());
        assert_eq!(judged.kept, []);
        assert_eq!(judged.skipped, []);
        let lines = judged.dropped.into_iter();
        lines
            .map(|(finding, why)| (finding.rule, finding.line, why))
            .collect::<Vec<_>>()
    };
    let elsewhere = "not applied to this path: only ours".to_owned();
    assert_eq!(
        dropped(load(&Example::text("FROM a\nUSER 1 \n"))),
        [(TEXT_RULE, Some(2), elsewhere)]
    );
    let off = "off: a private repo".to_owned();
    assert_eq!(
        dropped(load(&Example::files(&[("README.md", "# a\n")]))),
        [(TREE_RULE, None, off)]
    );
    // Without a config nothing is dropped.
    let tree = load(&Example::text("FROM a \n"));
    let judged = judge(&tree, &Policy::default(), &mut Usage::default());
    assert_eq!((judged.kept.len(), judged.dropped.len()), (1, 0));
}

// The records.

fn one_line(record: &CheckResult) -> (&str, Outcome, u8, u8, Option<&str>) {
    assert_eq!(record.validate().err(), None, "{}", record.check);
    (
        &record.check,
        record.outcome,
        record.weight,
        record.confidence,
        record.evidence.as_deref(),
    )
}

#[test]
fn a_rule_that_says_nothing_gets_a_record_that_says_why() {
    let records = Records {
        catalogue: &CATALOGUE,
        subject: "repo",
        config: None,
    };
    let policy = policy(CONFIG, Vec::new()).unwrap();
    let found = [records.record(
        SKIP_RULES[0],
        Outcome::Fail,
        Some("Dockerfile"),
        Some("no reason".to_owned()),
    )];
    assert_eq!(found[0].checker.as_deref(), Some("demo 1.2.0"));
    assert_eq!(
        one_line(&found[0]),
        (
            "demo-skip-no-reason",
            Outcome::Fail,
            50,
            100,
            Some("no reason")
        )
    );
    let not_run = |id: &str| (id == "demo-skip-unused").then(|| "no input".to_owned());
    let quiet = records.quiet(&policy, Some("Dockerfile"), &found, not_run);
    let lines: Vec<_> = quiet.iter().map(one_line).collect();
    assert_eq!(
        lines,
        [
            (
                TEXT_RULE,
                Outcome::Info,
                40,
                100,
                Some("not applied to this path: only ours")
            ),
            (
                TREE_RULE,
                Outcome::Info,
                60,
                100,
                Some("off: a private repo")
            ),
            (
                "demo-skip-unused",
                Outcome::Unknown,
                50,
                0,
                Some("not run: no input")
            ),
            (
                "other/X1",
                Outcome::Info,
                50,
                100,
                Some("off: not our style")
            ),
        ]
    );
    let all = records.quiet(&Policy::default(), None, &[], |_| None);
    assert_eq!(all.len(), CATALOGUE.rules.len());
    assert!(
        all.iter()
            .all(|r| r.outcome == Outcome::Pass && r.part.is_none())
    );
}

#[test]
fn a_finding_in_another_path_does_not_silence_this_one() {
    let records = Records {
        catalogue: &CATALOGUE,
        subject: "repo",
        config: None,
    };
    let policy = Policy::default();
    let found = [records.record(TEXT_RULE, Outcome::Fail, Some("docker/a"), None)];
    let outcome = |path| {
        let quiet = records.quiet(&policy, path, &found, |_| None);
        let own = quiet.into_iter().find(|record| record.check == TEXT_RULE);
        own.map(|record| record.outcome)
    };
    assert_eq!(outcome(Some("docker/b")), Some(Outcome::Pass));
    assert_eq!(outcome(Some("docker/a")), None);
    assert_eq!(outcome(None), None);
}

#[test]
fn a_limited_rule_never_passes_when_no_path_is_given() {
    let records = Records {
        catalogue: &CATALOGUE,
        subject: "repo",
        config: None,
    };
    let policy = policy(CONFIG, Vec::new()).unwrap();
    let limited = Some("applied only to docker/**: only ours");
    let quiet = records.quiet(&policy, None, &[], |_| None);
    let line = (TEXT_RULE, Outcome::Info, 40, 100, limited);
    assert_eq!(one_line(&quiet[0]), line);
    // A finding in one path says nothing about those dropped in others.
    let found = [records.record(TEXT_RULE, Outcome::Fail, Some("docker/a"), None)];
    let quiet = records.quiet(&policy, None, &found, |_| None);
    assert_eq!(one_line(&quiet[0]), line);
    let quiet = records.quiet(&policy, None, &[], |_| Some("no input".to_owned()));
    assert_eq!(quiet[0].outcome, Outcome::Unknown);
}

#[test]
fn a_limited_check_outside_the_catalogue_does_not_vanish() {
    let records = Records {
        catalogue: &CATALOGUE,
        subject: "repo",
        config: None,
    };
    let config = "[rules.\"other/X1\"]\npaths = [\"docker/**\"]\nreason = \"only ours\"\n";
    let policy = policy(config, Vec::new()).unwrap();
    let evidence = |path: Option<&str>| {
        let found = vec![common::Finding {
            rule: "other/X1",
            line: None,
        }];
        let subject = path.unwrap_or("Dockerfile");
        let judged = policy.judge(subject, found, &[], |_| true, &mut Usage::default());
        let quiet = records.quiet(&policy, path, &[], |_| None);
        let own = quiet.into_iter().find(|record| record.check == "other/X1");
        (judged.kept.len(), own.and_then(|record| record.evidence))
    };
    let said = |text: &str| Some(text.to_owned());
    assert_eq!(
        evidence(Some("Dockerfile")),
        (0, said("not applied to this path: only ours"))
    );
    assert_eq!(
        evidence(None),
        (0, said("applied only to docker/**: only ours"))
    );
    assert_eq!(evidence(Some("docker/a")), (1, None));
}

#[test]
fn a_skipped_finding_keeps_its_outcome_and_says_who_and_why() {
    let records = Records {
        catalogue: &CATALOGUE,
        subject: "repo",
        config: Some("demo.toml"),
    };
    let skipped = |origin, added: Option<&str>, path| {
        let skip = Skip {
            reason: "kept".to_owned(),
            origin,
            added: added.map(str::to_owned),
        };
        let record = records.record(TEXT_RULE, Outcome::Fail, path, None);
        let record = records.skipped(record, &skip);
        assert_eq!(record.outcome, Outcome::Fail);
        record.validate().unwrap();
        record.suppression.unwrap()
    };
    let expected = |who: &str, added: Option<&str>, location: Option<&str>| Suppression {
        who: Some(who.to_owned()),
        why: Some("kept".to_owned()),
        added: added.map(str::to_owned),
        location: location.map(str::to_owned),
        ..Suppression::default()
    };
    let day = Some("2026-12-24");
    assert_eq!(
        skipped(Origin::Comment(3), day, Some("a/Dockerfile")),
        expected("inline comment", day, Some("inline:a/Dockerfile:3"))
    );
    assert_eq!(
        skipped(Origin::Config, Some("last week"), None),
        expected("config file", None, Some("file:demo.toml"))
    );
    assert_eq!(
        skipped(Origin::CommandLine, None, None),
        expected("command line", None, None)
    );
}

// The example test finds a catalogue that lies.

const LIAR: Rule = Rule {
    id: TEXT_RULE,
    name: "n",
    what: "w",
    why: "y",
    bad: Example::text("FROM a \n"),
    good: Example::text("FROM a\n"),
    fix: "f",
    autofix: Autofix::Safe,
    weight: 1,
    basis: Basis::Judgment,
    since: "1.0.0",
    options: &[],
};

const SWAPPED: Rule = Rule {
    bad: LIAR.good,
    good: LIAR.bad,
    ..LIAR
};

const NO_FIX: Rule = Rule {
    autofix: Autofix::No,
    ..LIAR
};

const BAD_ENTRY: Rule = Rule {
    id: "Demo",
    why: " ",
    weight: 101,
    basis: Basis::Sourced("a book"),
    ..LIAR
};

/// What the example test says about a catalogue of `rules`, without the two missing entries about skips.
fn said(rules: &'static [Rule], fix: impl Fn(&common::Tree) -> common::Tree) -> Vec<String> {
    let catalogue = Catalogue { rules, ..CATALOGUE };
    let problems = example_problems(&catalogue, load, raised, fix);
    assert_eq!(
        problems[..2],
        ["skip-no-reason: no entry", "skip-unused: no entry"]
    );
    let own = |line: &String| line.split_once(": ").map(|(_, what)| what.to_owned());
    problems[2..].iter().filter_map(own).collect()
}

#[test]
fn a_catalogue_that_lies_is_caught() {
    assert_eq!(said(&[LIAR], fix), Vec::<String>::new());
    assert_eq!(
        said(&[LIAR], Clone::clone),
        ["the safe fix does not end the finding"]
    );
    assert_eq!(
        said(&[SWAPPED], fix),
        [
            "the bad example does not raise it",
            "the good example raises it"
        ]
    );
    assert_eq!(
        said(&[NO_FIX], fix),
        ["a fix ends the finding, but the entry promises no safe fix"]
    );
    let grows = |tree: &common::Tree| {
        let mut tree = fix(tree);
        if let Some(text) = tree.files.get_mut("Dockerfile") {
            text.push_str("USER 1\n");
        }
        tree
    };
    assert_eq!(
        said(&[LIAR], grows),
        [
            "a second fix of the bad example changes it again",
            "a second fix of the good example changes it again",
            "a fix changes the good example, which raises nothing"
        ]
    );
    let lines = said(&[LIAR, LIAR, BAD_ENTRY], fix);
    assert_eq!(
        lines[..5],
        [
            "the id is used twice",
            "the id is not kebab-case with the prefix of the catalogue",
            "the weight is above 100",
            "a text is empty",
            "the source is not an https link"
        ]
    );
}
