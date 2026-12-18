// SPDX-FileCopyrightText: 2026 EvoCASLab
// SPDX-License-Identifier: MIT OR Apache-2.0

// The types of `verdict-report/1` (schema/verdict-report-1.schema.json). A number is `null` when unknown, never zero.

export type Decision = "accept" | "reject";

export type Outcome = "pass" | "good" | "fail" | "warn" | "info" | "n-a" | "unknown";

export type PartKind = "component" | "package" | "directory" | "service" | "dependency" | "file";

export interface Part {
  kind: PartKind;
  id: string;
  parent?: string | null;
}

export interface CheckResult {
  subject: string;
  check: string;
  outcome: Outcome;
  weight?: number;
  severity?: number;
  confidence: number;
  evidence?: string | null;
  checker?: string | null;
  part?: Part | null;
  suppression?: unknown;
}

export interface PolicyRef {
  name: string;
  version: number;
  hash: string;
  looser_than_default: boolean;
}

export interface CapApplied {
  rule: string;
  fails: number;
  health_max: number;
}

export interface RuleResult {
  rule: string;
  ok: boolean;
  detail: string;
}

export interface FailedRule {
  rule: string;
  detail: string;
  records: CheckResult[];
}

export interface PartHealth {
  kind?: PartKind | null;
  id?: string | null;
  health: number | null;
  coverage: number | null;
  partial: boolean;
}

export interface VerdictReportData {
  schema: "verdict-report/1";
  verdict: Decision;
  subject: string | null;
  today: string;
  policy: PolicyRef;
  health: number | null;
  health_uncapped: number | null;
  coverage: number | null;
  partial: boolean;
  cap: CapApplied | null;
  rules: RuleResult[];
  failed: FailedRule[];
  parts?: PartHealth[] | null;
}

/** The texts the component writes itself; a host passes some of them to translate or reword. */
export interface Labels {
  accept: string;
  reject: string;
  health: string;
  coverage: string;
  unknown: string;
  partial: string;
  capped: (cap: CapApplied, uncapped: number | null) => string;
  policy: string;
  rules: string;
  rulesHold: string;
  rulesFail: string;
  failedRules: string;
  records: string;
  noRecords: string;
  recordColumns: {
    subject: string;
    check: string;
    outcome: string;
    weight: string;
    confidence: string;
    evidence: string;
  };
  parts: string;
}
