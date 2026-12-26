// The docs page computes verdicts in the browser (docs/site/ommascore.js). It must answer every golden case like the
// Rust crate, or the page would teach something the standard does not say. Run: node --test docs/site-test/
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { POLICIES, isSuppressed, readLines, readRecord, report } from "../site/ommascore.js";
import { EXAMPLES } from "../site/examples.js";

const root = new URL("../../", import.meta.url);
const read = (path) => readFileSync(new URL(path, root), "utf8");
const list = (dir) => readdirSync(fileURLToPath(new URL(dir, root))).filter((name) => name.endsWith(".json"));

// A case's inline `policy_text`, read without a TOML library: `[table]` headers and `key = value` lines whose value is
// also JSON. Anything else throws, so a case outside this subset fails here instead of being misread. The hash is not
// computed (the base cases do not compare it).
function inlinePolicy(source) {
  const policy = { hash: "", looser: false };
  let table = policy;
  for (const line of source.split("\n").filter((l) => l !== "")) {
    const header = /^\[([a-z_.]+)\]$/.exec(line);
    if (header) {
      table = policy;
      for (const name of header[1].split(".")) table = table[name] ??= {};
      continue;
    }
    const [, quoted, bare, value] = /^(?:"([^"]*)"|([A-Za-z0-9_-]+)) = (.*)$/.exec(line);
    table[quoted ?? bare] = JSON.parse(value);
  }
  return policy;
}

const judge = (c) => {
  const inline = c.policy_text && { ...inlinePolicy(c.policy_text), hash: createHash("sha256").update(c.policy_text).digest("hex") };
  return report(c.results.map(readRecord), inline ?? c.policy, c.today);
};

test("the policies are the built-in files, by hash and by setting", () => {
  for (const [id, policy] of Object.entries(POLICIES)) {
    const toml = read(`crates/core/policies/${policy.name}${policy.version > 1 ? `-${policy.version}` : ""}.toml`);
    assert.equal(createHash("sha256").update(toml).digest("hex"), policy.hash, id);
    const settings = { ...policy.score, ...policy.accept };
    for (const [key, value] of Object.entries(settings)) {
      const shown =
        typeof value === "object"
          ? `{ ${Object.entries(value)
              .map(([k, v]) => `${k} = ${v}`)
              .join(", ")} }`
          : JSON.stringify(value);
      assert.ok(toml.includes(`${key} = ${shown}`), `${id}: ${key} = ${shown}`);
    }
  }
});

test("every golden case", () => {
  const files = list("golden");
  assert.ok(files.length >= 15);
  for (const file of files) {
    const c = JSON.parse(read(`golden/${file}`));
    if (c.expect.refused !== undefined) {
      assert.throws(() => judge(c), (e) => e.message.includes(c.expect.refused), file);
      continue;
    }
    const got = judge(c);
    const answer = {
      health: got.health,
      uncapped: got.health_uncapped,
      coverage: got.coverage,
      capped: got.cap !== null,
      accept: got.verdict === "accept",
      failed_rules: got.failed.map((f) => f.rule),
    };
    // A case states certainty only when it is what the case shows.
    if ("certainty" in c.expect) answer.certainty = got.certainty;
    assert.deepEqual(answer, c.expect, file);
  }
});

test("every report case, the whole report", () => {
  const files = list("golden/report");
  assert.ok(files.length >= 3);
  for (const file of files) {
    const c = JSON.parse(read(`golden/report/${file}`));
    // The page offers the built-in policies only: it does not merge a file that `extends` one. Rust and Python do.
    if (/^extends = /m.test(c.policy_text ?? "")) continue;
    assert.deepEqual(judge(c), c.report, file);
  }
});

test("every example on the page can be judged", () => {
  assert.ok(EXAMPLES.length >= 4);
  for (const example of EXAMPLES) {
    const got = report(example.records.map(readRecord), "strict@2", "2026-12-06");
    assert.equal(got.verdict, example.strict, example.label);
  }
});

test("the numbers written in the page's text are true", () => {
  const html = read("docs/site/index.html");
  const coloured = /<pre tabindex="0" id="example"><code[^>]*>([\s\S]*?)<\/code><\/pre>/.exec(html)[1];
  // The block is highlighted: drop the spans and read the entities back, `&amp;` last.
  const block = coloured
    .replace(/<[^>]+>/g, "")
    .replaceAll("&quot;", '"')
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&amp;", "&");
  const got = report(readLines(block), "strict@2", "2026-12-06");
  assert.equal(got.health, 76);
  assert.equal(got.verdict, "reject");
  assert.ok(html.includes(`give health ${got.health} and`));
  for (const id of Object.keys(POLICIES)) {
    const { no_fail_at: noFail, min_health: health, min_coverage: coverage } = POLICIES[id].accept;
    const row = new RegExp(`<th scope="row">${id}[\\s\\S]*?</tr>`).exec(html)[0];
    for (const n of [noFail.min_severity, health, coverage]) assert.ok(row.includes(`>${n} `) || row.includes(`>${n}<`), `${id}: ${n}`);
  }
});

test("a suppression given without the reader: a null end is no end, a bad end holds nothing", () => {
  const record = (more) => ({ check: "c", weight: 50, suppression: { why: "w", added: "2026-12-01", ...more } });
  assert.equal(isSuppressed(record({ until: null }), "2026-12-06", POLICIES["strict@1"].score), true);
  const old = { check: "c", weight: 50, suppression: { why: "w", added: "1969-12-01", until: "never" } };
  assert.equal(isSuppressed(old, "1969-12-10", POLICIES["strict@1"].score), false);
});

test("what the schema refuses is refused", () => {
  const ok = { subject: "r", check: "c", outcome: "pass", weight: 5, confidence: 5 };
  assert.ok(readRecord(ok));
  for (const bad of [
    { ...ok, weight: 101 },
    { ...ok, weight: 50.5 },
    { ...ok, severity: 5 },
    { ...ok, outcome: "maybe" },
    { ...ok, extra: 1 },
    { ...ok, subject: "  " },
    { ...ok, part: { kind: "planet", id: "x" } },
    { ...ok, suppression: { until: "2027-02-29" } },
    { ...ok, suppression: { where: "file:" } },
    ["r", "c"],
  ]) {
    assert.throws(() => readRecord(bad), Error, JSON.stringify(bad));
  }
});
