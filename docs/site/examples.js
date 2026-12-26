// The example record sets of the docs page; the test judges each under the default, strict@2.

const rec = (check, outcome, weight, extra = {}) => ({
  subject: "repo:demo",
  check,
  outcome,
  weight,
  confidence: 100,
  ...extra,
});

const clean = [rec("tests", "pass", 80), rec("lint", "pass", 50), rec("license", "pass", 40)];

export const EXAMPLES = [
  { label: "All pass", strict: "accept", records: clean },
  {
    label: "One medium fail",
    strict: "reject",
    records: [...clean, rec("readme", "fail", 40, { evidence: "no Quick start" })],
  },
  {
    label: "A critical fail caps health",
    strict: "reject",
    records: [
      ...Array.from({ length: 12 }, (_, i) => rec(`unit-${i + 1}`, "pass", 80)),
      rec("secrets", "fail", 95, { evidence: "a token in the history" }),
    ],
  },
  {
    label: "A scanner that did not run",
    strict: "reject",
    records: [...clean, rec("sast", "error", 20, { evidence: "timeout" })],
  },
  {
    label: "Too much unknown",
    strict: "reject",
    records: [rec("tests", "pass", 20), rec("branch-rules", "unknown", 80, { evidence: "no access" })],
  },
  {
    label: "A suppression that holds",
    strict: "accept",
    records: [
      ...Array.from({ length: 12 }, (_, i) => rec(`unit-${i + 1}`, "pass", 80)),
      rec("audit", "fail", 70, {
        suppression: { who: "ann", why: "not reachable from our code", added: "2026-12-01", until: "2026-12-31" },
      }),
    ],
  },
];
