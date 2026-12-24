# strict@1 and strict@2 on docker-checks records

Measured 2026-12-24, before `strict@2` is released: do the two policies judge the records of a real checker
differently? The checker is [docker-checks](https://github.com/evocaslab/docker-checks) 0.1.0 (a local build reporting
`8590131-dirty`), which writes `check-result/1` with `--json`.

## Result

| Records of | Skips | strict@1 | strict@2 |
| --- | --- | --- | --- |
| [brandforge](https://github.com/evocaslab/brandforge) `Dockerfile` | none | reject, health 79 | reject, health 79 |
| [ui](https://github.com/evocaslab/ui) `e2e/Dockerfile.playwright` | none | reject, health 83 | reject, health 83 |
| [tgferry](https://github.com/evocaslab/tgferry) `docker/Dockerfile.bundle` | none | reject, health 76 | reject, health 76 |
| a three-line distroless image | none | accept, health 100 | accept, health 100 |
| tgferry, its three failures skipped on the command line (no date) | 3 | reject, health 76 | reject, health 76 |
| tgferry, the three skipped in the config, dated that day | 3 | accept, health 100 | reject, health 100 |
| the same, the root-user skip dated 45 days before | 3 | accept, health 100 | reject, health 88 |

The health figures are the same with hadolint left out (`--no-hadolint`, coverage 100) and with hadolint wanted but not
installed (coverage 93).

## What it shows

- Without dated skips the two verdicts were the same on every record set. docker-checks is one checker, so
  `min_checker_health` repeats `min_health`, and it writes confidence 100 on every counted record, so `min_certainty`
  cannot fail.
- The difference is suppression. `strict@2` rejects the dated case by `max_suppressed_share`: three skips hide more
  than 10 % of the weight. In the older case the root-user skip (weight 70, so `high`: 30 days) has also run out and
  counts as a failure again.
- A project that moves to `strict@2` with more than a small share of skips is rejected until it fixes some or raises
  `max_suppressed_share` in a policy that [extends](../spec.md#a-policy-that-extends-a-built-in-one) the built-in one.
- A tool that is not installed is written as `unknown`, which only lowers coverage, so **both policies accept** the
  distroless image with hadolint missing, while docker-checks itself exits 2. This is a matter for the producer (it can
  write `error`, which `required_members = "all-ran"` rejects), not for the two policies.

## Limits

Seven record sets from one checker at one version. The verdicts come from the docs page's implementation
(`docs/site/ommascore.js`, which the golden cases hold equal to the Rust crate), not from a built binary.

## Reproduce

Write the records, then judge them from the root of this repository:

```bash
docker-checks check --json --subject name path/to/Dockerfile > records.jsonl
```

```bash
node --input-type=module -e '
import { readFileSync } from "node:fs";
import { readLines, report } from "./docs/site/ommascore.js";
const records = readLines(readFileSync("records.jsonl", "utf8"));
for (const policy of ["strict@1", "strict@2"]) {
  const r = report(records, policy, "2026-12-24");
  console.log(policy, r.verdict, r.health, r.coverage, r.failed.map((f) => f.rule));
}'
```
