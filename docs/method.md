# How a verdict is made

Tools write one record per check. From those records, a policy and a day, anyone gets the same numbers and the same
answer. This page is the short way through; the [specification](spec.md) holds every rule.

## In plain words

OmmaScore turns the results of many separate checks into one honest answer: "good enough to accept, or not".

Think of the checklist before a long car trip: for each item someone writes "fine", "broken" or "did not look". Some
items matter more than others. A "did not look" is never counted as "fine"; it only lowers how much of the car was
really looked at. You go when nothing important is broken and enough was checked, and anyone with the same checklist on
the same day reaches the same answer.

Tiny example: tests pass (weight 60), the linter fails (weight 40), the security scan did not run (weight 60). Health
is 60, coverage is 63 %, and the default policy rejects it.

Where the analogy breaks: the writer of a record picks its weight and confidence; a check dropped without any record is
invisible to a lone `verdict` (only `diff` against an earlier run can notice); and one number hides where the problem is.
The [README](../README.md#in-plain-words) tells the same story in full; the
[why page](why-ommascore.md) weighs it against other systems.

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
