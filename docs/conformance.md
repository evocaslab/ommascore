# Conformance kit

A third party checks an implementation of OmmaScore (another language, a binding, a service) against the golden cases in
[`golden/`](../golden/README.md), which are the contract. The kit is `conformance/run.py` (Python 3.14, standard library
only) and an adapter you write for your implementation.

## What you need

- uv to run the Python scripts through their shebangs as shown below.
- A copy of `golden/` (the base cases, `golden/*.json`) and `conformance/run.py`.
- An **adapter**: any command that reads one case on stdin and prints one JSON object on stdout.

The case on stdin is the golden file without `expect`: `{ "name", "policy", "today", "results": [records] }`. A case
may hold `policy_text` (a whole policy file, TOML, as one string) in place of `policy`; the adapter judges with that
policy. The adapter must read every record as the specification says (parse, then validate), aggregate, judge with the
named or given policy on `today`, and print one of:

```json
{ "health": 82, "uncapped": 82, "coverage": 100, "capped": false, "accept": false, "failed_rules": ["no_fail_at", "min_health"] }
```

```json
{ "refused": "the reason, in your own words" }
```

Some cases also expect `certainty`; print it always, the kit compares only what a case states.
`health`, `uncapped`, `coverage` and `certainty` are `null` when unknown; `failed_rules` is in policy order. A record or input that the
specification says must not be judged (an invalid date, records of two subjects, an unknown outcome) is a refusal: the
case names a text its reason must contain (a field name or the cause).

## Run it

```bash
conformance/run.py --adapter "my-adapter --flag"            # golden/ of this checkout
conformance/run.py --adapter "my-adapter" --golden path/to/golden
```

It prints one `FAIL <case>: <difference>` line per failed case and `conformance: N/M golden cases pass`. Exit 0: all
pass; 1: a case failed (an adapter that crashes or prints something else counts as failed); 2: usage error.

The reference adapter, `conformance/adapter_cli.py`, runs this repository's `ommascore` command and is the template to
copy:

```bash
cargo build --locked -p ommascore
conformance/run.py --adapter "conformance/adapter_cli.py target/debug/ommascore"
```

## What passing means

An implementation that passes every base case gives the same health, coverage, cap and accept/reject as the Rust crate on
the cases that fix the standard's rules. It is the first level of conformance. The two further levels use the same
cases' neighbours and are not run by the kit yet: `golden/report/*.json` (the whole `verdict-report/1` object) and
`golden/diff/*.json` (the whole `diff-report/1` object); compare your output with their `report` field.

A case changes only together with the rule it shows ([golden README](../golden/README.md)); a new golden case is a
change to the standard.
