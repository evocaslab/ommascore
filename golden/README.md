# Golden cases

One JSON file per case. Every implementation of OmmaScore must give the same numbers: today the Rust crate and the
Python binding (`bindings/python/ommascore.py`). The Vue binding (`bindings/vue/`) computes nothing; its tests show
the reports of `report/`.

```json
{
  "name": "what the case shows",
  "policy": "strict@1",
  "today": "2026-12-06",
  "results": [ { "subject": "...", "check": "...", "outcome": "pass", "weight": 50, "confidence": 100 } ],
  "expect": { "health": 100, "uncapped": 100, "coverage": 100, "capped": false, "accept": true, "failed_rules": [] }
}
```

A case that needs settings no built-in policy has leaves out `policy` and holds `policy_text`: a whole policy file
(TOML) as one string, judged instead. A case has exactly one of the two.

A case may also expect `certainty`. `health`, `uncapped`, `coverage` and `certainty` are `null` when unknown. `failed_rules` lists the policy rules that did not hold, in
policy order. The numbers are worked out by hand in each case's `name` or in the test that reads the case; change one
only together with the rule it shows, never just to make a test pass.

A case that must not be judged at all has `"expect": { "refused": "<text>" }` instead: a binding reads each record
(parse and validate), then aggregates, and the first refusal must contain that text (a field name or the reason).

## Report cases

`report/*.json` holds `{name, policy, today, results, report}`: `report` is the whole `verdict-report/1` object for those
records, compared field by field, so it also fixes which records each failed rule names.

## Fix cases

`fix/*.json` holds `{name, policy or policy_text, today, results, fix}`: `fix` is the minimal fix of the
specification, the positions (from 0) of the records to turn into a `pass`, or `null` when no fix of records reaches
accept.

## Diff cases

`diff/*.json` holds `{name, policy, today, old, new, report}`: `report` is the whole `diff-report/1` object for the two
runs, compared field by field.

`crates/core/tests/golden.rs` runs every file and checks that `schema/check-result-1.schema.json` and the record type
accept and refuse the same records, apart from the differences below. `check-result/2` has its own schema.

## Where the schema and the type differ

All are intended, and no such form is part of the contract: a producer writes every record, `part` and `suppression`
as a JSON object, and `weight` and `confidence` without a fraction.

| Input | JSON Schema | Rust type | Why it stays |
| --- | --- | --- | --- |
| `"weight": 50.0` (also `confidence`) | accepts | refuses | JSON Schema counts a zero fraction as an integer and has no keyword that refuses it |
| `finding`, `location`, `fix` or `url` set to `null` in a record without `schema` | refuses | accepts | `null` says nothing, so nothing is dropped; the version 1 schema does not know the key |
| a record, `part` or `suppression` as an array of its fields in order | refuses | accepts | the derived reader does this; refusing it needs hand-written readers, and a checked object is what producers write |

An implementation may refuse either input. A consumer that must reject arrays validates against the schema first.
