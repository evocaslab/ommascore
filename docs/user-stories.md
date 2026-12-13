# User stories: ommascore

Reviewed against the code on 2026-12-09.

One entry per goal a user reaches with ommascore, the Given/When/Then lines that confirm it, and the test that proves
each. Status: `built` (every line names a test that exists), `partial`, `planned`, `gap`.

## Index

| Id | Goal | Actor | Status |
| --- | --- | --- | --- |
| US-1 | gate a pipeline on one verdict | pipeline author | built |
| US-2 | get one health number that never hides a gap | tool author | built |
| US-3 | accept a known finding for a limited time | checker user | built |
| US-4 | choose or write the rules and see what decided | checker user | built |
| US-5 | write records another tool can read | checker author | built |
| US-6 | block only what is new, and see where the health is low | pipeline author | built |

## US-1: gate a pipeline on one verdict

```yaml
schema: 1
id: US-1
actor: pipeline author
goal: gate a pipeline on one verdict
why: so that a job passes or fails on a named rule, not on a reading of the output
status: built
accept:
  - gwt: Given records that satisfy the policy, when `ommascore verdict` runs, then it exits 0.
    test: cli_exits_0_on_accept
  - gwt: Given a record that breaks a rule, when it runs, then it exits 1 and the line names the policy and the rule.
    test: cli_exits_1_and_names_the_policy_and_rule
  - gwt: Given input it cannot judge, when it runs, then it exits 2, never 0.
    test: cli_exits_2_when_it_cannot_decide
proof:
  cmd: cargo test --locked
```

## US-2: get one health number that never hides a gap

```yaml
schema: 1
id: US-2
actor: tool author
goal: get one health number that never hides a gap
why: so that a check that did not run is not read as a good result
status: built
accept:
  - gwt: Given no counted result, when health is computed, then it is unknown, not a number.
    test: cli_reports_unknown_health_when_nothing_counted
  - gwt: Given unknown results, when health is computed, then coverage drops and health does not rise.
    test: cli_lowers_coverage_not_raises_health_for_unknown_results
  - gwt: Given a sure critical fail among many passes, when health is computed, then it is capped.
    test: cli_caps_health_on_a_sure_critical_fail
  - gwt: Given records of two subjects, when they are judged, then they are refused, not pooled.
    test: cli_refuses_records_of_two_subjects
proof:
  cmd: cargo test --locked
```

## US-3: accept a known finding for a limited time

```yaml
schema: 1
id: US-3
actor: checker user
goal: accept a known finding for a limited time
why: so that an accepted risk comes back by itself and is never silent for ever
status: built
accept:
  - gwt: Given a suppression, when today is between added and until, then the record is left out.
    test: cli_leaves_out_a_record_while_its_suppression_holds
  - gwt: Given a suppression older than 90 days, when it is judged, then it does not hold.
    test: cli_ignores_a_suppression_older_than_ninety_days
  - gwt: Given a suppression without a reason, when it is judged, then it does not hold.
    test: cli_ignores_a_suppression_without_a_reason
  - gwt: Given an expired suppression on a fail, when the verdict is made, then the fail counts.
    test: cli_counts_a_fail_whose_suppression_expired
proof:
  cmd: cargo test --locked
```

## US-4: choose or write the rules and see what decided

```yaml
schema: 1
id: US-4
actor: checker user
goal: choose or write the rules and see what decided
why: so that a looser rule set is visible and an old result can be judged again
status: built
accept:
  - gwt: Given no policy, when a verdict is made, then the default is strict@1.
    test: cli_uses_strict_when_no_policy_is_named
  - gwt: Given a looser policy, when a verdict is printed, then the line says it is looser than the default.
    test: cli_says_when_a_policy_is_looser_than_the_default
  - gwt: Given the same records and policy, when judged again, then the printed line is the same.
    test: cli_gives_the_same_line_when_judged_again
  - gwt: Given a bad policy file, when it is read, then it is refused.
    test: cli_refuses_a_bad_policy_file
proof:
  cmd: cargo test --locked
```

## US-5: write records another tool can read

```yaml
schema: 1
id: US-5
actor: checker author
goal: write records another tool can read
why: so that any checker's output can be counted without an adapter per tool
status: built
accept:
  - gwt: Given the command, when `ommascore schema` runs, then it prints the JSON Schema of one record.
    test: cli_prints_the_record_schema
  - gwt: Given the golden records, when the schema and the type read them, then they agree.
    test: the_committed_schema_and_the_record_type_agree_on_every_golden_record
  - gwt: Given the golden cases, when they are judged, then health and verdict are the expected ones.
    test: every_golden_case_gives_the_expected_health_and_verdict
proof:
  cmd: cargo test --locked
```

## US-6: block only what is new, and see where the health is low

```yaml
schema: 1
id: US-6
actor: pipeline author
goal: block only what is new, and see where the health is low
why: so that known debt does not stop a pipeline and new debt does
status: built
accept:
  - gwt: Given an old run with a known fail, when `diff` compares a new run with the same fail, then it exits 0.
    test: cli_diff_accepts_known_debt
  - gwt: Given a new fail, when `diff` compares the runs, then it exits 1 and names it.
    test: cli_diff_rejects_a_new_failure
  - gwt: Given records with parts, when `verdict --by part` runs, then it prints the health of each part.
    test: cli_prints_the_health_of_each_part
  - gwt: Given two subjects, when `verdict --by subject` runs, then each gets its own verdict.
    test: cli_judges_each_subject_on_its_own
proof:
  cmd: cargo test --locked
```

## Retired

None.
