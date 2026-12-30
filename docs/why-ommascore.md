# Why OmmaScore

This page is explanation, not reference: why the standard exists, where it is strong, where it is weak, and how it
differs from other scoring systems. The rules themselves are in the [specification](spec.md); the short way through is
[How a verdict is made](method.md). A plain-words version is in the [README](../README.md#in-plain-words).

## Why we need OmmaScore

A project runs many tools: tests, linters, scanners, dependency checks. Each prints its own format and its own idea of
"pass". A pipeline that glues them with exit codes has three quiet failures: a tool that crashed or was never run looks
like a tool that found nothing; a decision to look away from a finding lives forever; and the "score" is whatever the
glue script computes, so two machines or two languages can disagree.

OmmaScore is one pure, deterministic judge placed after all the tools:

- Every tool writes the same record, `check-result/1`; the judge returns one `verdict-report/1`.
- Pure: no IO and no clock (`today` is an argument), so the same records and the same day always give the same answer.
- All arithmetic is on integers, rounded half up, so every implementation gets the same digits. The golden
  conformance cases in `golden/` are the contract; the Rust crate and the Python binding must reproduce them.
- Language-neutral: the standard is the [specification](spec.md); the Rust crate is one implementation of it.
- A crashed or missing check (`unknown`, `error`) is never a pass. It lowers coverage and, under the default policy, rejects.
- Suppressions expire: a reason is required, at most 90 days count, and a policy may set a shorter limit by severity.

## What is good

- **Fail closed.** `unknown` never raises health; coverage says how much of the weight was really checked; with
  `required_members = "all-ran"` an `error` rejects; unknown health rejects under every built-in policy.
- **No masking of a serious failure.** The critical cap: a counted `fail` at weight 90 or more and confidence 70 or more
  holds health at 49 (`health_max`), however many cheap checks pass. The uncapped number is still reported.
- **Immutable, hashed policies.** A published `name@version` never changes, the report carries the SHA-256 of the policy
  text, and a policy that accepts what `strict@2` would not is marked `looser_than_default`.
- **Self-expiring suppressions.** A suppression needs a non-blank `why`, a start date and an end; it counts for at most
  90 days from `added`, and under `strict@2` for 7 days on a critical finding and 30 on a high one.
- **A strict default.** `strict@2` also asks each checker with a failure to be healthy by itself, limits how much may
  be suppressed and requires a minimum certainty of the whole and of each checker's passes and fails, so passes of one
  tool do not hide another's failures and unsure passes do not count as proof.
- **`diff` does not trust silence.** A finding that is gone is `fixed` only when something states a pass; `gone` when
  its check ran again without one; `unverified`, which rejects, when it did not run. A check that passed before and now
  has no record, or only says it does not apply, rejects too.
- **Small and portable.** Zero-IO Rust core, a standard-library Python binding, a Vue viewer that computes nothing,
  and importers for SARIF, JUnit, clippy, semgrep and cargo-deny output.

## What is bad: honest weaknesses

- **The inputs are judgments.** `weight` and `confidence` come from the producer of the record. They are not
  probabilities and nothing checks them; a generous producer moves the score. A policy can replace weights and ask for
  a minimum certainty, and the specification says [what to give](spec.md#producers-weight-and-confidence), but the
  judge is only as honest as its input.
- **Not validated against outcomes.** Nothing shows yet that a verdict, or a health number, predicts real defects.
  [One study of 1,280 reverted pull requests](research/261225-verdict-and-trouble-result.md) on public CI data was
  inconclusive on whether a `strict@2` reject adds to a plain exit code (odds ratio 1.34, 97.5 % interval 1.00 to 1.76),
  and found that health adds nothing useful among red pull requests (AUC 0.50). It measured reverts, not defects, with
  weights we chose ourselves. The thresholds of the built-in policies are judgments too
  ([decision 0006](decisions/0006-strict-2.md)).
- **Silent omission, on a single run.** A scanner that is dropped writes no record. `diff` against an earlier run
  rejects a check that passed there and is gone; a lone `verdict` only notices what the policy lists in
  `required_checkers` or `required_checks`, and no built-in policy can know what a project must run. A first run has
  nothing to compare with. The verdict says `no required checks listed` when the policy names none, and
  `ommascore propose-required` reads the hook and CI files to propose the list.
- **One number across domains.** Health is one number per subject, and the verdict reads that number. A policy with
  [`[areas]`](spec.md#health-per-area) lists health and coverage per area next to it and names the weakest, but someone
  has to write that table: the built-in policies have none, a record the table does not name is only counted as "no area
  given", and no rule sets a minimum per area. A `part` is reported next to the total too, but parts do not roll up into
  their parent. The floor per checker does not catch a checker that pads its own findings with its own easy passes, and a
  checker that could not check anything
  passes it with one trivial `pass` or `warn` of weight 1 next to its `unknown` records.
- **Adoption cost.** The record schema is custom, so every tool needs an importer or a small adapter. The command
  line is installed by a script or from Rust, not from a package manager.

## Comparison with other scoring systems

What each system was read to say is in [Sources](#sources); the other columns are from the sources only where they say
so, and cells marked "not stated" are not covered by the page that was read.

| | OmmaScore | OpenSSF Scorecard | SonarQube quality gates | Google Lighthouse | OWASP SAMM |
| --- | --- | --- | --- | --- | --- |
| Judges | any subject whose tools write records | open-source projects' software supply chain: source, build, dependencies, testing, maintenance | code in a SonarQube project | a web page's performance | an organization's software security practice |
| Scale | health 0-100 and coverage 0-100, plus accept/reject/undecidable | each check out of 10, with a risk level (Critical to Low) | gate passes or fails; ratings A to E per quality | 0-100 | maturity per practice (levels 1 to 3 on the practice page read) |
| Combined by | weighted credit of the records that ran; fixed integer rules | risk level adds a weight; weighted scores combine into one aggregate | conditions on new code and overall code; a rating worse than A can fail it | weighted average of metric scores, each mapped by a log-normal curve | assessment against practices, then compared with peers over time |
| Unknown or missing | counted apart; lowers coverage, never raises health | not stated | not stated | single runs vary with network, device, ads and more | not stated |
| Same input, same answer | yes, by design (pure, integer, `today` given) | not stated | not stated | no: a run varies with conditions | not applicable: an assessment by people |
| Policy | named, versioned, hashed | not stated | the quality gate | fixed scoring curves (desktop has its own) | the model |

How to read the table: they answer different questions. Scorecard asks "how good are this project's habits?";
SonarQube asks "is this change ready?"; Lighthouse measures one page in a lab run; SAMM asks "how mature is the
organization's practice?". OmmaScore does not replace them. It can be the judge above them: a Scorecard run, a
SonarQube export or a Lighthouse result can become records (through SARIF or a small adapter), and the same policy
then decides on all of them together.

## Goodhart's law and counter-metrics

When a measure becomes a target, it stops measuring well. Ways it shows up here, and what to do:

- Suppressing instead of fixing: the report gives the suppressed share of the weight next to health, `strict@2`
  rejects above 10 % (`max_suppressed_share`) and a heavier finding stays suppressed for less time.
- Gaming weights and confidence: review the producer's numbers like code, replace a weight in the policy where the
  producer's is wrong, and keep the default policy where you can; a looser one is marked.
- Passing the lab, missing the world: pair static and lab checks with real-world outcomes (incidents, field data, user
  reports), as a Lighthouse score is not what real visitors feel.
- Dropping a check: run `diff` against the last accepted run, and list what must run in the policy.

## When not to use OmmaScore

- One tool, one question: a plain exit-code check is simpler and enough.
- A domain-specific tool already gives you the decision you need (for example a coverage gate or a vulnerability
  database check by itself).
- You need a maturity assessment of people and process: use a model made for it, such as SAMM; OmmaScore scores
  checks, not organizations.
- You cannot trust the producers of the records; the judge is only as honest as its input.

## Sources

Primary pages, read on 2026-12-21 (Kyiv). A page that only partly answered is said so; nothing marked "not stated"
above was filled from memory.

- OpenSSF Scorecard: <https://scorecard.dev/> - checks score out of 10 with a risk level, weights added by risk, combined
  into an aggregate; the exact weights are not on this page.
- SonarQube: <https://docs.sonarsource.com/sonarqube-server/quality-standards-administration/managing-quality-gates/introduction-to-quality-gates>
  (quality gates, new code and overall code, a rating worse than A) and
  <https://docs.sonarsource.com/sonarqube-server/user-guide/code-metrics/metrics-definition> (A to E ratings, MQR mode
  and Standard Experience). The index <https://docs.sonarsource.com/> was also read. These pages do not use the term
  "Clean as You Code"; this page makes no claim about it.
- Lighthouse: <https://developer.chrome.com/docs/lighthouse/performance/performance-scoring> - weighted average of
  metric scores, log-normal curves, run-to-run variation. The page does not define lab and field data, so no claim
  about CrUX field data is made here.
- OWASP SAMM: <https://owaspsamm.org/> and <https://owaspsamm.org/model/> (five business functions, fifteen practices)
  and <https://owaspsamm.org/model/governance/strategy-and-metrics/> (maturity levels 1 to 3 for a practice). A level 0
  was not on the pages read.
- Diataxis: <https://diataxis.fr/> - tutorials, how-to guides, reference and explanation are kept apart; this page is
  explanation, the specification is reference.
- OmmaScore facts: [specification](spec.md), [README](../README.md) and the golden cases in this repository.
