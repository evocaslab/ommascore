# The shape of a checker's rules

How a tool that checks something (a Dockerfile, a repo, a page) names, documents, skips and reports its rules, so that
every such tool behaves the same. The records themselves are [`check-result/1`](spec.md#the-record-check-result1);
this page does not change them. The first tool built to it is
[docker-checks](https://github.com/evocaslab/docker-checks). A Rust tool takes the shared half from
[`ommascore-rules`](../crates/rules/README.md); a tool in another language follows this page. Which public checkers
emit the records today is in [checkers.md](checkers.md).

"Must" is what a tool has to do to say it follows this shape.

## The catalogue

One entry per rule, kept in the code. The command line, the records and the rules page read it from there.

| Field | Meaning |
| --- | --- |
| `id` | Stable, kebab-case, never reused. It is the record's `check`. |
| `name` | A few words. |
| `what` | What it finds. |
| `why` | Why that matters. |
| `bad` | An example that raises the rule: a text, or a small file tree with the arguments of the check. |
| `good` | An example that does not. |
| `fix` | What to do about a finding. |
| `autofix` | `safe` (applied on request), `unsafe` (only shown) or `none`. |
| `weight` | 0 to 100, the record's `weight`. |
| `basis` | `sourced` (a link), `measured` (what was measured) or `judgment`. |
| `since` | The version that added it. |
| `options` | The keys a config may set for it. |

- A test must run every `bad` example and find its rule, and every `good` example and find nothing from it.
- The tool must offer `rules` (every id and whether it is on) and `explain <id>` (the entry).
- A tool that prints its rules as JSON uses `rule-catalogue/1`
  ([schema](../schema/rule-catalogue-1.schema.json)): these fields, all of them required, and per rule `on`, the
  `reason` and `paths` it is limited to and the `skips` of the config. `outside` has the same for the checks of other
  tools that the config names. The schema is closed: a new field is a new version.
- A second run of the fixes must change nothing.
- A rules page, when the repo has one, is generated from the catalogue and checked to be current.

## Strict by default, narrowed with a reason

- Every stable rule is on with no config file.
- A config may turn a rule off (`enabled = false`), limit it to paths, or set its options. An unknown key, rule id or
  option is an error, never ignored.
- A finding may also be skipped where it is (a comment), for a path (the config) or for one run (a command-line
  option).
- Every one of these needs a reason. One without a reason does not apply, and raises `skip-no-reason`.
- A skip that was evaluated and matched nothing raises `skip-unused`. A skip of a rule that did not run is not called
  unused.
- `skip-no-reason` and `skip-unused` have catalogue entries like any other rule, but nothing turns them off, limits or
  skips them.

## Nothing hidden reads as a pass

| Case | Record |
| --- | --- |
| The rule ran and found nothing | `pass` |
| A finding | `fail`, or `warn` for advice |
| A skipped finding | Keeps its outcome and carries `suppression` (`who`, `why`, `added`, `location`) |
| Rule off, limited away from this path, or a tool left out by an option | `info`, with the reason in `evidence` |
| The input could not be read, or a wanted tool is missing or failed | `error` or `unknown`, `confidence` 0 |

- The text output must count skipped findings, rules that are off and checks not run, in its summary line, and print
  each reason.
- A test must show a skipped and a not-run rule in the output.
- Exit codes: 0 clean, 1 findings, 2 something wanted was not checked. 2 is never reported as clean.

## Adopting it

1. Emit `check-result/1`, one record per line.
2. Move the rules into a catalogue and add the example test.
3. Add `rules` and `explain`.
4. Route every skip and config narrowing through the reason, unused and counting rules above.

A tool that cannot do a step says which and why in its README.
