// SPDX-FileCopyrightText: 2026 EvoCASLab
// SPDX-License-Identifier: MIT OR Apache-2.0

// The component against the golden report cases (golden/report/*.json): every `report` must show its numbers, its
// verdict, every rule and every record that failed a rule; and axe (WCAG 2.2 AA tags) must find nothing in any of them.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { mount } from "@vue/test-utils";
import axe from "axe-core";
import { describe, expect, it } from "vitest";

import { VerdictReport } from "../src";
import type { VerdictReportData as Report } from "../src";

interface GoldenCase {
  name: string;
  report: Report;
}

const dir = join(import.meta.dirname, "../../../golden/report");
const cases: GoldenCase[] = readdirSync(dir)
  .filter((file) => file.endsWith(".json"))
  .sort()
  .map((file) => JSON.parse(readFileSync(join(dir, file), "utf8")) as GoldenCase);

// jsdom has no layout, so colour contrast cannot be computed here; the component's colours are fixed variables whose
// ratios are asserted below instead.
const tags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
async function violations(element: Element): Promise<string[]> {
  const result = await axe.run(element, { runOnly: { type: "tag", values: tags }, rules: { "color-contrast": { enabled: false } } });
  return result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(" | ")}`);
}

const mountReport = (report: Report, props: Record<string, unknown> = {}) =>
  mount(VerdictReport, { props: { report, ...props }, attachTo: document.body });

describe("the golden report cases", () => {
  it("are found", () => {
    expect(cases.length).toBeGreaterThanOrEqual(3);
  });

  for (const c of cases) {
    describe(c.name, () => {
      const r = c.report;

      it("shows the verdict, health, coverage and policy", () => {
        const w = mountReport(r);
        expect(w.get("h2").text()).toContain(r.verdict === "accept" ? "Accepted" : "Rejected");
        expect(w.get("[data-testid=health]").text()).toBe(r.health === null ? "unknown" : String(r.health));
        expect(w.get("[data-testid=coverage]").text()).toBe(r.coverage === null ? "unknown" : `${String(r.coverage)} %`);
        expect(w.get("[data-testid=policy]").text()).toBe(`${r.policy.name}@${String(r.policy.version)}`);
        w.unmount();
      });

      it("never shows an unknown number as 0 or as a meter", () => {
        const w = mountReport(r);
        expect(w.findAll("meter")).toHaveLength((r.health === null ? 0 : 1) + (r.coverage === null ? 0 : 1));
        w.unmount();
      });

      it("lists every rule with its state in words", () => {
        const w = mountReport(r);
        const items = w.findAll(".ommascore-rules li");
        expect(items).toHaveLength(r.rules.length);
        r.rules.forEach((rule, i) => {
          const text = items[i]?.text() ?? "";
          expect(text).toContain(rule.rule);
          expect(text).toContain(rule.detail);
          expect(text).toContain(rule.ok ? "holds" : "fails");
        });
        w.unmount();
      });

      it("shows every failed rule and its records", () => {
        const w = mountReport(r);
        const blocks = w.findAll("[data-testid=failed]");
        expect(blocks).toHaveLength(r.failed.length);
        r.failed.forEach((failed, i) => {
          const block = blocks[i];
          expect(block?.text()).toContain(failed.rule);
          expect(block?.text()).toContain(failed.detail);
          expect(block?.findAll("tbody tr") ?? []).toHaveLength(failed.records.length);
        });
        w.unmount();
      });

      it("notes a partial report and a cap when there is one", () => {
        const w = mountReport(r);
        expect(w.find("[data-testid=partial]").exists()).toBe(r.partial);
        expect(w.find("[data-testid=cap]").exists()).toBe(r.cap !== null);
        w.unmount();
      });

      it("has no axe violation (WCAG 2.2 AA tags)", async () => {
        const w = mountReport(r);
        expect(await violations(w.get("section").element)).toEqual([]);
        w.unmount();
      });
    });
  }
});

describe("the component", () => {
  const reject = cases.find((c) => c.report.failed.some((f) => f.records.length > 0))?.report;

  it("gets its heading level and the sub-headings below it", () => {
    if (reject === undefined) throw new Error("no golden case with failed records");
    const w = mountReport(reject, { headingLevel: 3 });
    expect(w.find("h2").exists()).toBe(false);
    expect(w.get("h3").text()).toContain("Rejected");
    expect(w.findAll("h4").length).toBeGreaterThan(0);
    w.unmount();
  });

  it("takes translated labels, the rest stays English", () => {
    if (reject === undefined) throw new Error("no golden case with failed records");
    const w = mountReport(reject, { labels: { reject: "Відхилено", health: "Здоров'я" } });
    expect(w.get("h2").text()).toContain("Відхилено");
    expect(w.text()).toContain("Здоров'я");
    expect(w.text()).toContain("Coverage");
    w.unmount();
  });

  it("describes a cap and the parts when the report has them", async () => {
    if (reject === undefined) throw new Error("no golden case with failed records");
    const report: Report = {
      ...reject,
      cap: { rule: "critical_cap", fails: 1, health_max: 40 },
      health_uncapped: 90,
      parts: [{ kind: "package", id: "core", health: 80, coverage: null, partial: false }],
    };
    const w = mountReport(report);
    expect(w.get("[data-testid=cap]").text()).toBe("Capped at 40 by critical_cap (1 fail); before the cap: 90.");
    expect(w.get(".ommascore-parts").text()).toContain("core");
    expect(w.get(".ommascore-parts").text()).toContain("Coverage unknown");
    expect(await violations(w.get("section").element)).toEqual([]);
    w.unmount();
  });

  it("shows a record written with the old `severity` key", () => {
    if (reject === undefined) throw new Error("no golden case with failed records");
    const report: Report = {
      ...reject,
      failed: [{ rule: "no_fail_at", detail: "d", records: [{ subject: "s", check: "c", outcome: "fail", severity: 70, confidence: 100 }] }],
    };
    const w = mountReport(report);
    expect(w.get("tbody").text()).toContain("70");
    w.unmount();
  });

  it("canary: axe does fail on an inaccessible fragment, so a clean result means something", async () => {
    const host = document.createElement("div");
    host.innerHTML = '<img src="x.png"><button></button>';
    document.body.append(host);
    expect((await violations(host)).length).toBeGreaterThan(0);
    host.remove();
  });
});

// The default colours are fixed variables: their ratios are computed here so a change cannot silently drop one below
// 4.5:1 (1.4.3).
describe("the default colours", () => {
  const source = readFileSync(join(import.meta.dirname, "../src/VerdictReport.vue"), "utf8");
  const variable = (name: string): string => {
    const match = new RegExp(`--ommascore-${name}: (#[0-9a-f]{6});`).exec(source);
    if (match?.[1] === undefined) throw new Error(`no --ommascore-${name}`);
    return match[1];
  };
  const luminance = (hex: string): number => {
    const [r, g, b] = [1, 3, 5].map((i) => {
      const c = Number.parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    }) as [number, number, number];
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (a: string, b: string): number => {
    const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
    return (hi + 0.05) / (lo + 0.05);
  };

  for (const name of ["ok", "bad", "fg", "muted"]) {
    it(`${name} on the background is at least 4.5:1`, () => {
      expect(ratio(variable(name), variable("bg"))).toBeGreaterThanOrEqual(4.5);
    });
  }
  it("the border line is at least 3:1 (1.4.11)", () => {
    expect(ratio(variable("line"), variable("bg"))).toBeGreaterThanOrEqual(3);
  });
});
