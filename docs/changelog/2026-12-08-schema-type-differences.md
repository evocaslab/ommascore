# 2026-12-08: `fix/schema-type-differences`

- `golden/README.md` states the two inputs the JSON Schema and the record type judge differently (`50.0` as a score;
  a struct written as an array) as intended. No behaviour change.
- Test: `the_schema_and_the_record_type_differ_only_as_documented`.
- Backlog: `B-261208-schema-type-differences`.
