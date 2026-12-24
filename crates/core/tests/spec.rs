//! `docs/spec.md` is the standard in no programming language; these tests keep it tied to the schema, the built-in
//! policies and the golden cases, so it cannot drift from them unnoticed.

use std::fs;
use std::path::{Path, PathBuf};

use ommascore_core::{CheckResult, Policy, report};
use serde_json::Value;

type Failure = Box<dyn std::error::Error>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> Result<String, Failure> {
    fs::read_to_string(root().join(path)).map_err(|e| format!("{path}: {e}").into())
}

/// The fenced blocks of the given language, without the fences.
fn blocks(text: &str, language: &str) -> Vec<String> {
    let open = format!("```{language}");
    let mut found = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        match &mut current {
            None if line == open => current = Some(String::new()),
            None => {}
            Some(block) if line == "```" => {
                found.push(std::mem::take(block));
                current = None;
            }
            Some(block) => {
                block.push_str(line);
                block.push('\n');
            }
        }
    }
    found
}

/// The first cell of each table row under the heading line `heading`, up to the next heading, backticks removed.
fn first_cells(text: &str, heading: &str) -> Vec<String> {
    text.lines()
        .skip_while(|l| *l != heading)
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .filter_map(|l| l.strip_prefix("| `"))
        .filter_map(|l| l.split_once('`').map(|(cell, _)| cell.to_owned()))
        .collect()
}

#[test]
fn the_policies_on_the_page_are_the_built_in_files() {
    let spec = read("docs/spec.md").unwrap();
    let shown = blocks(&spec, "toml");
    for (id, file, block) in [
        ("strict@2", "crates/core/policies/strict-2.toml", &shown[0]),
        ("strict@1", "crates/core/policies/strict.toml", &shown[1]),
        (
            "standard@1",
            "crates/core/policies/standard.toml",
            &shown[2],
        ),
    ] {
        assert_eq!(block, &read(file).unwrap(), "{id}");
        let hash = Policy::builtin(id).unwrap().hash;
        // A version 1 hash is printed on the page; strict@2's is in the golden report the page links.
        let shown = if id == "strict@2" {
            read("golden/report/06-strict-2.json").unwrap()
        } else {
            spec.clone()
        };
        assert!(shown.contains(&hash), "{id}: the hash {hash} is not shown");
    }
    assert_eq!(shown.len(), 3);
}

#[test]
fn every_field_and_outcome_of_the_schema_is_on_the_page() {
    let spec = read("docs/spec.md").unwrap();
    let schema: Value =
        serde_json::from_str(&read("schema/check-result-1.schema.json").unwrap()).unwrap();
    let rows = first_cells(&spec, "## The record: `check-result/1`");
    // `severity` is the old name of `weight`, described in the text.
    for field in schema["properties"].as_object().unwrap().keys() {
        if field == "severity" {
            assert!(spec.contains("`severity` is the old name of `weight`"));
        } else {
            assert!(rows.contains(field), "field {field} is not in the table");
        }
    }
    for outcome in schema["$defs"]["Outcome"]["oneOf"].as_array().unwrap() {
        let name = outcome["const"].as_str().unwrap().to_owned();
        assert!(rows.contains(&name), "outcome {name} is not in the table");
    }
}

#[test]
fn the_rules_on_the_page_are_the_rules_of_a_report_in_order() {
    let spec = read("docs/spec.md").unwrap();
    let got = report(&[], &Policy::builtin("strict@1").unwrap(), "2026-12-06").unwrap();
    let want: Vec<String> = got.rules.iter().map(|r| r.rule.to_owned()).collect();
    assert_eq!(first_cells(&spec, "## Policies"), want);
}

#[test]
fn the_example_on_the_page_gives_the_numbers_it_states() {
    let spec = read("docs/spec.md").unwrap();
    let examples = blocks(&spec, "json");
    assert_eq!(examples.len(), 1);
    let case: Value = serde_json::from_str(&examples[0]).unwrap();
    let records: Vec<CheckResult> = serde_json::from_value(case["results"].clone()).unwrap();
    let policy = Policy::builtin(case["policy"].as_str().unwrap()).unwrap();
    let got = report(&records, &policy, case["today"].as_str().unwrap()).unwrap();
    let failed: Vec<&str> = got.failed.iter().map(|f| f.rule).collect();
    let expect = &case["expect"];
    assert_eq!(serde_json::json!(got.health), expect["health"]);
    assert_eq!(serde_json::json!(got.health_uncapped), expect["uncapped"]);
    assert_eq!(serde_json::json!(got.coverage), expect["coverage"]);
    assert_eq!(serde_json::json!(got.cap.is_some()), expect["capped"]);
    assert_eq!(serde_json::json!(got.exit_code() == 0), expect["accept"]);
    assert_eq!(serde_json::json!(failed), expect["failed_rules"]);
}

#[test]
fn the_conformance_table_lists_exactly_the_golden_cases() {
    let spec = read("docs/spec.md").unwrap();
    let mut files = Vec::new();
    for (dir, prefix) in [
        ("golden", ""),
        ("golden/diff", "diff/"),
        ("golden/fix", "fix/"),
        ("golden/report", "report/"),
    ] {
        for entry in fs::read_dir(root().join(dir)).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            if Path::new(&name).extension().is_some_and(|e| e == "json") {
                files.push(format!("{prefix}{name}"));
            }
        }
    }
    files.sort();
    let mut listed = first_cells(&spec, "## Conformance");
    listed.sort();
    assert_eq!(listed, files);
}
