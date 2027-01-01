<img alt="ommascore" src="https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/generated/banner.svg" width="96">

# ommascore-sarif

Turns a [SARIF 2.1.0](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html) log, the format most code
scanners write, into [OmmaScore](https://github.com/evocaslab/ommascore) `check-result/1` records, one JSON line each.

```bash
ommascore-sarif --subject my-repo scan.sarif | ommascore verdict
```

Install: `cargo install --locked ommascore ommascore-sarif`. Or run it from a clone: `cargo run -q -p ommascore-sarif -- --subject my-repo scan.sarif`.

`--subject` is required: a verdict is about one subject, and a log does not say which. Without a file name (or with
`-`) the log is read from stdin. Exit codes: 0 converted; 2 not converted (not JSON, not SARIF 2.1.0, no runs, bad
usage), with nothing on stdout, so `ommascore verdict` then rejects an empty input. The converter does not judge.

As a library: `ommascore_sarif::convert(log, &Options { subject, listed_rules_pass, version_2 })`.

`--record 2` (library: `Options::version_2`) writes [`check-result/2`](https://github.com/evocaslab/ommascore/blob/main/docs/spec.md#version-2-check-result2)
records: the line goes to `location` and the part is the file; `finding` is the result's `fingerprints` or
`partialFingerprints.primaryLocationLineHash`, `fix` the first `fixes[].description` and `url` the rule's `helpUri`.
Use it only when every reader of the records knows version 2 (an older one refuses the whole input), and write the
baseline again when you switch.

## Silence is never a pass

| The log says | Record |
| --- | --- |
| no `results` array in a run (the tool did not finish) | `error`, check `sarif.run` |
| `executionSuccessful: false` | `error`, check `sarif.run` |
| a tool notification of level `error` | `error`, check `sarif.notification` |
| an empty `results` array | one `unknown`, check `sarif.no-results` |
| a result without a rule, or with a value that cannot be read | `error` |

`--listed-rules-pass` also writes a `pass` for every rule the tool lists (and has switched on) and reported nothing
for, when the run has a `results` array and no failure above. Use it only for a tool that lists the rules it ran:
many list every rule they have. Run on a log with results only, without this option, gives fails and no passes, so
its health is low whatever the size of the project.

## Mapping

| check-result | From |
| --- | --- |
| `check` | `ruleId`, else `rule.id`, else the rule at `ruleIndex` or `rule.index` (driver or extension) |
| `checker` | `tool.driver.name` and `version` (or `semanticVersion`) |
| `outcome`, `weight` | `kind` and level, below |
| `confidence` | `properties.confidence` (0-100), else the rule's `properties.precision` (very-high 95, high 80, medium 65, low 35), else 70 |
| `evidence` | the first line of the message (or the rule's message string or short description), 200 characters |
| `part` | the first location: a file as `path:line`, else a logical location of kind `package` as a dependency |

The level is `result.level`, else the rule's `defaultConfiguration.level`, else `warning`.

| `kind` (absent means `fail`) | outcome | weight |
| --- | --- | --- |
| `fail`, level `error` | `fail` | 80 |
| `fail`, level `warning` | `fail` | 55 |
| `fail`, level `note` | `warn` | 25 |
| `fail`, level `none` | `info` (`warn` with a security severity) | 0 |
| `pass` | `pass` | by the rule's level (55 without one) |
| `open`, `review` | `unknown` | by the rule's level |
| `informational` | `info` | 0 |
| `notApplicable` | `n-a` | 0 |

- `security-severity` (0.0 to 10.0, on the result or its rule) times 10 is the weight when it is above 0.
- `properties.severity` (0-100) on a result wins over both.
- `properties.outcome` `good` on a `pass`, or `warn` on a `fail`, is kept.
- `baselineState: absent` (the finding is gone) is `info`.
- SARIF `suppressions` have no start date, so they cannot hold here: the record counts as its outcome and its
  evidence says it was suppressed in the log. To suppress it, add a `suppression` to the record.

The golden logs in `tests/fixtures/` come from ruff, zizmor and gitleaks runs on sample files.
