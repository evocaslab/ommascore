# What `ommascore-rules` replaces in two checkers

Counted 2026-12-24 on `main` of [docker-checks](https://github.com/evocaslab/docker-checks) (`552da77`) and
[tierline](https://github.com/evocaslab/tierline) (`052d825`). Lines include doc comments and attributes. Neither tool
uses the crate yet, so this is a reading of the code, not a measured saving.

## docker-checks

| File | Items | Lines | Replaced by |
| --- | --- | --- | --- |
| `crates/core/src/policy/mod.rs` | the whole file: `Basis`, `Autofix`, `Entry`, `Comment`, `Origin`, `Skip`, `RunSkip`, `Problem`, `Located`, `Usage`, `Judged`, `Policy` | 455 | the same names; `Entry` is `Rule` |
| `crates/core/src/policy/config.rs` | the whole file: `ConfigError`, `RuleConfig`, `PathSkip`, `Config` | 91 | `Config::parse` and the same names |
| `crates/core/src/policy/glob.rs` | the whole file: `segment`, `parts`, `matches` | 56 | inside `Policy` |
| `crates/core/src/rules/catalogue.rs` | `entry` 5, `markdown` 37 | 42 | `Catalogue::find`, `Catalogue::markdown` |
| `crates/app/src/settings.rs` | `list` 18, `explain` 26 | 44 | `Catalogue::list`, `Catalogue::explain` |
| `crates/app/src/fix.rs` | `CONTEXT` 2, `Change` 7, `Change::write` 19, `Change::diff` 37, `line` 8 | 73 | `Change` |
| `crates/app/src/render.rs` | `TOOL_WEIGHT` 2, `Records` 5, `Records::record` 25, `push` 11, `skipped` 25 | 68 | `Records` |
| Sum | | 829 | |
| `crates/app/src/render.rs` | `Records::own_rules` 57, in part | | `Records::quiet` |
| `crates/core/tests/fixtures.rs` | `every_catalogue_example_behaves_as_it_says` | 18 | `example_problems` |
| `crates/core/tests/fix.rs` | `every_fix_the_catalogue_promises_exists_and_leaves_good_examples_alone`, in part (unsafe suggestions stay) | 23 | `example_problems` |

It keeps the 13 entries, its parsers, rules and fixes, `text`, `finding` and `external_tools`.

## tierline

| File | Items | Lines | Replaced by |
| --- | --- | --- | --- |
| `crates/tierline-core/src/check/catalogue.rs` | `Basis` 10, `Basis::text` 9, `Example` 8, `Rule` 26, `find` 7, `example` 3 | 63 | `Basis`, `Example`, `Rule`, `Catalogue::find`, `Example::files` |
| `crates/tierline-core/src/check/skip.rs` | `NO_REASON` 1, `UNUSED` 1, `Skip` 10, `Suppression` 14, `Given` 6, `has_reason` 3, `who` 7, `apply` 13, `judge` 56 | 111 | `Policy::judge`, `Policy::problems`, `Skip`, `Records::skipped` |
| `crates/tierline/src/records.rs` | `Record` 14, `outcome` 8 | 22 | `CheckResult`, `Outcome` |
| `crates/tierline/src/commands.rs` | `example_json` 8, `example_lines` 14, `entry_lines` 18 | 40 | `Catalogue::export`, `Catalogue::explain` |
| Sum | | 236 | |
| `crates/tierline/src/records.rs` | `records` 31, in part | | `Records::record`, `skipped`, `quiet` |
| `crates/tierline/src/commands.rs` | `rules` 29, `explain` 30, in part | | `Catalogue::list`, `export`, `explain` |
| `crates/tierline/tests/rules.rs` | `every_bad_example_raises_its_rule_and_every_good_one_does_not` | 18 | `example_problems` |

It keeps the 11 entries, `short`, `passed`, `parts_not_run`, `rank` and the merging of several findings into one record
per rule, and `subject_of`.

## What a switch has to settle

docker-checks goes first. tierline cannot switch while `ommascore-rules` has `publish = false`: its release runs
`cargo publish`, and crates.io takes no crate with a dependency that is only in git.

- docker-checks depends on `ommascore-core` 0.3 from crates.io; the crate needs the core of its own tag.
- docker-checks: `explain` gains an `Options` line, and `rules` shows the skips of the config. Its `skippable` keeps
  only the part about other tools (hadolint and the like).
- tierline: its skips are rule plus reason with no path, so each becomes a `[[skip]]` for `**`.
- tierline accepts a skip of `skip-no-reason` and `skip-unused` today; the crate refuses both. For its users that is a
  breaking change, so it needs a release that says so.
- tierline: the texts of `who` in a suppression, and the output of `rules` and `explain`, change.
