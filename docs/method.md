# How a verdict is made

Tools write one record per check. From those records, a policy and a day, anyone gets the same numbers and the same
answer. This page is the short way through; the [specification](spec.md) holds every rule.

## The steps

1. **Records.** One [`check-result/1`](spec.md#the-record-check-result1) object per check: what was checked, the
   outcome, the weight and the confidence.
2. **Refuse the set or go on.** A line that is not a record, two subjects, a date that does not exist or an unknown
   policy [refuses the whole set](spec.md#before-judging).
3. **Suppressions.** A decision to look away leaves its record out only while it has a reason, a start date and has
   not run out ([suppressions](spec.md#suppressions)).
4. **Health and coverage.** Health is the weighted credit of the checks that ran; coverage is the share of the weight
   that was really checked. An unknown never raises health ([how they are computed](spec.md#health-and-coverage)).
5. **Policy.** The rules of a named, versioned [policy](spec.md#policies) must all hold.

## The answers

| Answer | Exit code | Means |
| --- | --- | --- |
| accept | 0 | every rule of the policy holds |
| reject | 1 | at least one rule does not hold; the report names the records behind it |
| undecidable | 2 | the input was refused: no health, no coverage, no verdict |
