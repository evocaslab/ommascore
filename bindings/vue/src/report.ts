// `verdict-report/1` as types, after `schema/verdict-report-1.schema.json`. `tests/schema.test.ts` fails when the
// field names or the enum values here and in the schema differ.

export type Decision = "accept" | "reject";

export type Outcome = "pass" | "good" | "fail" | "warn" | "info" | "n-a" | "unknown" | "error";

export type PartKind = "component" | "package" | "directory" | "service" | "dependency" | "file";

export type SuppressionState = "active" | "expired" | "unused" | "no-reason";

export interface Part {
  kind: PartKind;
  id: string;
  parent?: string | null;
}

export interface Suppression {
  who?: string | null;
  why?: string | null;
  added?: string | null;
  until?: string | null;
  where?: string | null;
  state?: SuppressionState | null;
}

export interface CheckResult {
  /** `check-result/2`; absent in a version 1 record, which has none of the four fields it guards. */
  schema?: string | null;
  finding?: string | null;
  location?: string | null;
  fix?: string | null;
  url?: string | null;
  subject: string;
  check: string;
  outcome: Outcome;
  confidence: number;
  /** A report carries `weight`; `severity` is its old name, still valid in the schema. */
  weight?: number;
  severity?: number;
  checker?: string | null;
  evidence?: string | null;
  part?: Part | null;
  suppression?: Suppression | null;
}

export interface PolicyRef {
  name: string;
  version: number;
  hash: string;
  looser_than_default: boolean;
  /** The built-in policy the file extends; absent when it extends none. */
  base?: string | null;
  /** What the file changes in its base; absent when nothing. */
  changes?: PolicyChange[];
}

export interface PolicyChange {
  key: string;
  from: unknown;
  to: unknown;
  looser: boolean;
}

export interface CapApplied {
  rule: string;
  fails: number;
  health_max: number;
}

export interface ReplacedWeight {
  check: string;
  checker?: string | null;
  from: number;
  to: number;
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
  kind: PartKind | null;
  id: string | null;
  health: number | null;
  coverage: number | null;
  partial: boolean;
}

export interface AreaHealth {
  /** Null for the records given no area. */
  area: string | null;
  health: number | null;
  coverage: number | null;
  partial: boolean;
  records: number;
}

export interface Report {
  schema: "verdict-report/1";
  verdict: Decision;
  subject: string | null;
  today: string;
  policy: PolicyRef;
  health: number | null;
  health_uncapped: number | null;
  /** Absent in a report of 0.4.0 or older. */
  required_listed?: boolean;
  coverage: number | null;
  partial: boolean;
  // Absent in a report of 0.3.0, like the two `suppressed_` fields.
  certainty?: number | null;
  cap: CapApplied | null;
  suppressed_count?: number;
  suppressed_weight_share?: number;
  replaced_weights?: ReplacedWeight[];
  rules: RuleResult[];
  failed: FailedRule[];
  parts?: PartHealth[] | null;
  /** Present only when the policy has `[areas]`. */
  areas?: AreaHealth[];
  weakest_area?: string | null;
}
