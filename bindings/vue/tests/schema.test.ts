// The types of `src/report.ts` against the committed schema. Each list below is a `Record` over the type's keys or
// values, so `vue-tsc` fails when a list and its type differ, and this test fails when a list and the schema differ.
import { describe, expect, it } from "vitest";

import schema from "../../../schema/verdict-report-1.schema.json";
import type {
  AreaHealth,
  CapApplied,
  CheckResult,
  Decision,
  FailedRule,
  Outcome,
  Part,
  PartHealth,
  PartKind,
  PolicyChange,
  PolicyRef,
  ReplacedWeight,
  Report,
  RuleResult,
  Suppression,
  SuppressionState,
} from "../src";

type Keys<T> = Record<keyof T, true>;
type Values<T extends string> = Record<T, true>;

const report: Keys<Report> = {
  schema: true,
  verdict: true,
  subject: true,
  today: true,
  policy: true,
  health: true,
  health_uncapped: true,
  coverage: true,
  partial: true,
  certainty: true,
  cap: true,
  suppressed_count: true,
  suppressed_weight_share: true,
  required_listed: true,
  replaced_weights: true,
  rules: true,
  failed: true,
  parts: true,
  areas: true,
  weakest_area: true,
};

const objects: {
  AreaHealth: Keys<AreaHealth>;
  CapApplied: Keys<CapApplied>;
  CheckResult: Keys<CheckResult>;
  FailedRule: Keys<FailedRule>;
  Part: Keys<Part>;
  PartHealth: Keys<PartHealth>;
  PolicyChange: Keys<PolicyChange>;
  PolicyRef: Keys<PolicyRef>;
  ReplacedWeight: Keys<ReplacedWeight>;
  RuleResult: Keys<RuleResult>;
  Suppression: Keys<Suppression>;
} = {
  AreaHealth: { area: true, health: true, coverage: true, partial: true, records: true },
  CapApplied: { rule: true, fails: true, health_max: true },
  CheckResult: {
    schema: true,
    finding: true,
    location: true,
    fix: true,
    url: true,
    subject: true,
    check: true,
    outcome: true,
    confidence: true,
    weight: true,
    severity: true,
    checker: true,
    evidence: true,
    part: true,
    suppression: true,
  },
  FailedRule: { rule: true, detail: true, records: true },
  Part: { kind: true, id: true, parent: true },
  PartHealth: { kind: true, id: true, health: true, coverage: true, partial: true },
  PolicyChange: { key: true, from: true, to: true, looser: true },
  PolicyRef: { name: true, version: true, hash: true, looser_than_default: true, base: true, changes: true },
  ReplacedWeight: { check: true, checker: true, from: true, to: true },
  RuleResult: { rule: true, ok: true, detail: true },
  Suppression: { who: true, why: true, added: true, until: true, where: true, state: true },
};

const enums: {
  Decision: Values<Decision>;
  Outcome: Values<Outcome>;
  PartKind: Values<PartKind>;
  SuppressionState: Values<SuppressionState>;
} = {
  Decision: { accept: true, reject: true },
  Outcome: { pass: true, good: true, fail: true, warn: true, info: true, "n-a": true, unknown: true, error: true },
  PartKind: { component: true, package: true, directory: true, service: true, dependency: true, file: true },
  SuppressionState: { active: true, expired: true, unused: true, "no-reason": true },
};

const sorted = (values: object): string[] => Object.keys(values).sort();

describe("types and schema", () => {
  it("has the same report fields", () => {
    expect(sorted(report)).toEqual(sorted(schema.properties));
  });

  it("knows every definition of the schema", () => {
    expect(sorted(schema.$defs)).toEqual(sorted({ ...objects, ...enums }));
  });

  it.each(Object.entries(objects))("has the same fields in %s", (name, keys) => {
    const definition = schema.$defs[name as keyof typeof objects];
    expect(sorted(keys)).toEqual(sorted(definition.properties));
  });

  it.each(Object.entries(enums))("has the same values in %s", (name, values) => {
    const definition = schema.$defs[name as keyof typeof enums];
    expect(sorted(values)).toEqual(definition.oneOf.map((entry) => entry.const).sort());
  });
});
