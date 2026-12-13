// The page: read the textarea, judge, show. All text goes in through textContent, never as markup.
import { EXAMPLES } from "./examples.js";
import { readLines, report } from "./ommascore.js";

const byId = (id) => document.getElementById(id);
const records = byId("records");
const policy = byId("policy");
const today = byId("today");

function element(tag, content, className) {
  const node = document.createElement(tag);
  node.textContent = content;
  if (className) node.className = className;
  return node;
}

const known = (value, unit) => (value === null ? "unknown" : `${value}${unit}`);

function show(result) {
  byId("verdict").textContent = result.verdict;
  byId("verdict").className = result.verdict;
  byId("health").textContent = known(result.health, "");
  byId("health-note").textContent = result.cap
    ? `capped from ${result.health_uncapped} by ${result.cap.rule}: ${result.cap.fails} critical fail`
    : "";
  byId("coverage").textContent = known(result.coverage, " %") + (result.partial ? " (partial)" : "");
  byId("looser").textContent = result.policy.looser_than_default ? "Looser than the default strict@1." : "";
  byId("rules").replaceChildren(
    ...result.rules.map((r) => {
      const row = document.createElement("tr");
      const name = element("th", r.rule);
      name.scope = "row";
      row.append(name, element("td", r.ok ? "holds" : "fails", r.ok ? "accept" : "reject"), element("td", r.detail));
      return row;
    }),
  );
  byId("report").textContent = JSON.stringify(result, null, 2);
}

function judge() {
  try {
    show(report(readLines(records.value), policy.value, today.value));
    byId("error").textContent = "";
    byId("result").hidden = false;
  } catch (error) {
    byId("error").textContent = `Undecidable (exit 2): ${error.message}`;
    byId("result").hidden = true;
  }
}

function load(example) {
  records.value = example.records.map((r) => JSON.stringify(r)).join("\n");
  // The examples are written for this day, so their suppressions hold.
  today.value = "2026-12-06";
  judge();
}

byId("examples").append(
  ...EXAMPLES.map((example) => {
    const button = element("button", example.label);
    button.type = "button";
    button.addEventListener("click", () => load(example));
    return button;
  }),
);
for (const input of [records, policy, today]) input.addEventListener("input", judge);
load(EXAMPLES[1]);
