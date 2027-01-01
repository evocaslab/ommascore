// axe (WCAG 2.0 to 2.2, A and AA) on every page of docs/site, in a real browser, on a phone and a desktop, light and
// dark. A canary page with known faults must fail, so a check that sees nothing cannot pass.

import assert from "node:assert/strict";
import { existsSync, readdirSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { delimiter, extname, join, normalize } from "node:path";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";

import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright-core");
const axe = require("axe-core");

const SITE = fileURLToPath(new URL("../../../docs/site/", import.meta.url));
const TYPES = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".svg": "image/svg+xml" };
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const SCREENS = [
  { name: "phone", width: 320, height: 700 },
  { name: "desktop", width: 1280, height: 800 },
];

// Google Chrome (CI runners have it) or a chromium on PATH; CHROME_BIN names another.
function browserPath() {
  const names = ["google-chrome", "chromium", "chromium-browser"];
  const onPath = (process.env.PATH ?? "").split(delimiter).flatMap((dir) => names.map((name) => join(dir, name)));
  const found = [process.env.CHROME_BIN, ...onPath].find((path) => path && existsSync(path));
  assert.ok(found, "no Chrome or Chromium: install one or set CHROME_BIN");
  return found;
}

let server;
let browser;
let origin;

before(async () => {
  server = createServer(async (request, response) => {
    const path = normalize(new URL(request.url, "http://site").pathname).replace(/\/$/, "/index.html");
    try {
      const body = await readFile(join(SITE, path));
      response.writeHead(200, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" });
      response.end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  origin = `http://127.0.0.1:${server.address().port}`;
  browser = await chromium.launch({ executablePath: browserPath() });
});

after(async () => {
  await browser?.close();
  server?.close();
});

// The page's CSP refuses an injected script, so axe is run through the debugger, which the CSP does not cover.
async function violations(page) {
  await page.evaluate(axe.source);
  const result = await page.evaluate((tags) => globalThis.axe.run({ runOnly: { type: "tag", values: tags } }), TAGS);
  return result.violations.map((v) => `${v.id}: ${v.help} (${v.nodes.map((n) => n.target.join(" ")).join(", ")})`);
}

const pages = readdirSync(SITE).filter((name) => name.endsWith(".html"));

// The four screen and colour combinations share nothing but the browser and the server, so they run at once.
describe("pages", { concurrency: true }, () => {
  for (const screen of SCREENS) {
    for (const colorScheme of ["light", "dark"]) {
      test(`no violation, no sideways scroll, no error: ${screen.name}, ${colorScheme}`, async () => {
        const context = await browser.newContext({ viewport: screen, colorScheme, reducedMotion: "reduce" });
        const page = await context.newPage();
        const errors = [];
        page.on("pageerror", (error) => errors.push(error.message));
        page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
        for (const name of pages) {
          await page.goto(`${origin}/${name}`, { waitUntil: "networkidle" });
          assert.deepEqual(await violations(page), [], name);
          const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
          assert.ok(overflow <= 0, `${name} scrolls sideways by ${overflow} px at ${screen.width} px`);
          assert.equal(await page.locator('nav [aria-current="page"]').count(), 1, `${name}: the current page`);
          const unnamed = await page.locator("svg.icon:not([aria-hidden=true])").count();
          assert.equal(unnamed, 0, `${name}: an icon a screen reader would read`);
          const ids = await page.evaluate(() => [...document.querySelectorAll("[id]")].map((node) => node.id));
          assert.deepEqual(ids.filter((id, at) => ids.indexOf(id) !== at), [], `${name}: an id used twice`);
          assert.deepEqual(errors, [], name);
        }
        await context.close();
      });
    }
  }
});

test("the canary fails: axe does see faults", async () => {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto(`${origin}/index.html`);
  await page.evaluate(() => {
    const image = document.createElement("img");
    image.setAttribute("src", "logo.svg");
    document.querySelector("main").append(image);
  });
  const found = await violations(page);
  assert.ok(
    found.some((line) => line.startsWith("image-alt:")),
    `the canary was not reported: ${found}`,
  );
  await context.close();
});

test("the logo moves only for a reader who has not asked for less motion, and stops", async () => {
  const logo = await readFile(join(SITE, "logo.svg"), "utf8");
  const gated = logo.match(/@media \(prefers-reduced-motion: no-preference\)\s*\{[\s\S]*?\n {4}\}/);
  // CSS shorthand and longhands, transitions and SMIL elements: none may stand outside the query.
  const motion = /(animation|transition)(-[a-z-]+)?\s*:|@keyframes|<(animate\w*|set)\b/i;
  assert.doesNotMatch(logo.replace(gated?.[0] ?? "", ""), motion, "motion outside the reduced-motion query");
  assert.doesNotMatch(logo, /infinite|indefinite/, "the logo loops");
});
