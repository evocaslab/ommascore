import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";

import { OmmaVerdict, type Report } from "../src";
import { CASES, golden } from "./golden";

const show = (report: Report) => mount(OmmaVerdict, { props: { report } });

describe("golden reports", () => {
  it("finds the cases", () => {
    expect(CASES.length).toBeGreaterThanOrEqual(3);
  });

  it.each(CASES)("shows the verdict, health and coverage of $file", ({ report }) => {
    const view = show(report);
    expect(view.get("[data-verdict]").text()).toContain(report.verdict === "accept" ? "Accepted" : "Rejected");
    expect(view.get('[data-field="health"]').text()).toMatch(new RegExp(`^${report.health ?? "unknown"}\\b`));
    const coverage = report.coverage === null ? "unknown" : `${report.coverage} %`;
    expect(view.get('[data-field="coverage"]').text().startsWith(coverage)).toBe(true);
    expect(view.get('[data-field="suppressed"]').text()).toBe(
      `${report.suppressed_weight_share} % (${report.suppressed_count})`,
    );
    expect(view.findAll("[data-rule]")).toHaveLength(report.rules.length);
    expect(view.findAll('[data-ok="false"]')).toHaveLength(report.failed.length);
  });

  it("lists the records behind a failed rule", () => {
    const report = golden("02-reject.json");
    const view = show(report);
    for (const failed of report.failed) {
      const rule = view.get(`[data-rule="${failed.rule}"]`);
      for (const record of failed.records) expect(rule.text()).toContain(record.check);
    }
  });
});

describe("other values", () => {
  const base = golden("02-reject.json");

  it("never shows an unknown number as a number", () => {
    const view = show({ ...base, health: null, health_uncapped: null, coverage: null, cap: null, subject: null });
    expect(view.get('[data-field="health"]').text()).toBe("unknown");
    expect(view.get('[data-field="coverage"]').text()).toBe("unknown");
    expect(view.get("h2").text()).toBe("No subject");
  });

  it("shows unknown for a report that has no suppressed numbers", () => {
    const report = { ...base };
    delete report.suppressed_count;
    delete report.suppressed_weight_share;
    expect(show(report).get('[data-field="suppressed"]').text()).toBe("unknown");
  });

  it("says why health is capped, that coverage is partial and the policy looser", () => {
    const view = show({
      ...base,
      health: 49,
      health_uncapped: 90,
      partial: true,
      cap: { rule: "critical-cap", fails: 1, health_max: 49 },
      policy: { ...base.policy, looser_than_default: true },
    });
    expect(view.get('[data-field="health"]').text()).toContain("capped at 49 by critical-cap");
    expect(view.get('[data-field="health"]').text()).toContain("90 before the cap");
    expect(view.get('[data-field="coverage"]').text()).toContain("partial");
    expect(view.get('[data-field="policy"]').text()).toContain("looser than the default");
  });

  it("takes translated labels and a heading level", () => {
    const view = mount(OmmaVerdict, { props: { report: base, headingLevel: 3, labels: { reject: "Відхилено" } } });
    expect(view.get("[data-verdict]").text()).toContain("Відхилено");
    expect(view.find("h3").exists()).toBe(true);
    expect(view.get("h4").text()).toBe("Rules");
  });
});
