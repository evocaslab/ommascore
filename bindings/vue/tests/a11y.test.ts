// axe over the rendered component (shared practice accessibility.md). jsdom has no layout, so colour contrast is not
// checked here: the component sets no colour of its own.
import { mount } from "@vue/test-utils";
import axe from "axe-core";
import { afterEach, describe, expect, it } from "vitest";

import { OmmaVerdict } from "../src";
import { CASES } from "./golden";

async function violations(): Promise<string[]> {
  const result = await axe.run(document.body, {
    runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
    rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
  });
  return result.violations.map((violation) => violation.id);
}

afterEach(() => {
  document.body.innerHTML = "";
});

describe("accessibility", () => {
  it("has a canary: axe reports an image without a name", async () => {
    document.body.innerHTML = '<main><h1>canary</h1><img src="x.png"></main>';
    expect(await violations()).toContain("image-alt");
  });

  it.each(CASES)("finds nothing in $file, with its records open", async ({ report }) => {
    const host = document.body.appendChild(document.createElement("main"));
    const view = mount(OmmaVerdict, { props: { report, headingLevel: 1 }, attachTo: host });
    for (const details of host.querySelectorAll("details")) details.open = true;
    expect(await violations()).toEqual([]);
    view.unmount();
  });
});
