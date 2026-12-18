// SPDX-FileCopyrightText: 2026 EvoCASLab
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Labels } from "./types";

/** The English texts. A host translates by passing its own `Labels` (or a part of it) to the component. */
export const defaultLabels: Labels = {
  accept: "Accepted",
  reject: "Rejected",
  health: "Health",
  coverage: "Coverage",
  unknown: "unknown",
  partial: "Partial: under 50 % of the weight was checked.",
  capped: (cap, uncapped) =>
    `Capped at ${String(cap.health_max)} by ${cap.rule} (${String(cap.fails)} fail${cap.fails === 1 ? "" : "s"}); ` +
    `before the cap: ${uncapped === null ? "unknown" : String(uncapped)}.`,
  policy: "Policy",
  rules: "Rules",
  rulesHold: "holds",
  rulesFail: "fails",
  failedRules: "Failed rules",
  records: "Records",
  noRecords: "No record counts against this rule.",
  recordColumns: {
    subject: "Subject",
    check: "Check",
    outcome: "Outcome",
    weight: "Weight",
    confidence: "Confidence",
    evidence: "Evidence",
  },
  parts: "Parts",
};
