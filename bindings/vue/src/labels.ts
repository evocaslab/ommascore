// Every string the component shows that does not come from the report. Pass `labels` to translate them.
import type { CapApplied } from "./report";

export interface Labels {
  accept: string;
  reject: string;
  noSubject: string;
  health: string;
  coverage: string;
  certainty: string;
  suppressed: string;
  policy: string;
  today: string;
  rules: string;
  unknown: string;
  partial: string;
  looser: string;
  holds: string;
  fails: string;
  capped: (cap: CapApplied, uncapped: number | null) => string;
  records: (count: number) => string;
  weight: string;
  confidence: string;
}

export const ENGLISH: Labels = {
  accept: "Accepted",
  reject: "Rejected",
  noSubject: "No subject",
  health: "Health",
  coverage: "Coverage",
  certainty: "Certainty",
  suppressed: "Suppressed",
  policy: "Policy",
  today: "Judged on",
  rules: "Rules",
  unknown: "unknown",
  partial: "partial",
  looser: "looser than the default",
  holds: "Holds",
  fails: "Fails",
  capped: (cap, uncapped) =>
    `capped at ${cap.health_max} by ${cap.rule} (${cap.fails} critical fail)` +
    (uncapped === null ? "" : `, ${uncapped} before the cap`),
  records: (count) => (count === 1 ? "1 record" : `${count} records`),
  weight: "weight",
  confidence: "confidence",
};
