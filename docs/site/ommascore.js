// OmmaScore in the browser: a second implementation of docs/spec.md, for the docs page only.
// It must give every golden case the same answer as the Rust crate (docs/site-test/golden.test.mjs).
// No IO, no clock, no dependencies.

export const POLICIES = {
  "strict@2": {
    name: "strict",
    version: 2,
    hash: "26348a2236bd3bebd1d2ea4e6e3fa881f7fa3096c20fbd6f78e064ef453e4a8c",
    looser: false,
    score: {
      warn_credit: 0.5,
      confidence_weighting: true,
      critical_cap: { health_max: 49, min_severity: 90, min_confidence: 70 },
      suppression_days: { critical: 7, high: 30, medium: 60, low: 90, info: 90 },
    },
    accept: {
      no_fail_at: { min_severity: 40, min_confidence: 0 },
      min_health: 90,
      min_coverage: 80,
      required_members: "all-ran",
      suppressions: "unexpired",
      unknown_health: "reject",
      max_suppressed_share: 10,
      min_checker_health: 90,
      min_certainty: 70,
    },
  },
  "strict@1": {
    name: "strict",
    version: 1,
    hash: "fb43f2247082e8f7b38a05d21bf2bf088e1d51f07eddc8f2ec4559da13a0adf5",
    looser: true,
    score: {
      warn_credit: 0.5,
      confidence_weighting: true,
      critical_cap: { health_max: 49, min_severity: 90, min_confidence: 70 },
    },
    accept: {
      no_fail_at: { min_severity: 40, min_confidence: 0 },
      min_health: 90,
      min_coverage: 80,
      required_members: "all-ran",
      suppressions: "unexpired",
      unknown_health: "reject",
    },
  },
  "standard@1": {
    name: "standard",
    version: 1,
    hash: "8a88a048cb65962a6741b25ffa9738fe15095cc2d763ccda819fa49ebe2148e9",
    looser: true,
    score: {
      warn_credit: 0.5,
      confidence_weighting: true,
      critical_cap: { health_max: 49, min_severity: 90, min_confidence: 70 },
    },
    accept: {
      no_fail_at: { min_severity: 90, min_confidence: 70 },
      min_health: 50,
      min_coverage: 50,
      required_members: "all-ran",
      suppressions: "unexpired",
      unknown_health: "reject",
    },
  },
};

const OUTCOMES = ["pass", "good", "fail", "warn", "info", "n-a", "unknown", "error"];
const KINDS = ["component", "package", "directory", "service", "dependency", "file"];
const STATES = ["active", "expired", "unused", "no-reason"];
// White space as the schema spells it (not the same set as `\s`, which also holds U+FEFF).
const SPACES = [9, 10, 11, 12, 13, 32, 0x85, 0xa0, 0x1680, 0x2028, 0x2029, 0x202f, 0x205f, 0x3000];
for (let point = 0x2000; point <= 0x200a; point += 1) SPACES.push(point);
const isBlank = (value) => Array.from(value).every((c) => SPACES.includes(c.codePointAt(0)));
const MAX_SUPPRESSION_DAYS = 90;

/** Days since 1970-01-01 of a strict YYYY-MM-DD calendar date, or null. */
export function dayNumber(text) {
  const found = /^([0-9]{4})-([0-9]{2})-([0-9]{2})$/.exec(text);
  if (!found) return null;
  const [year, month, day] = found.slice(1).map(Number);
  const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
  const days = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
  if (days === undefined || day < 1 || day > days) return null;
  const y = year - (month <= 2 ? 1 : 0);
  const era = Math.floor(y / 400);
  const yoe = y - era * 400;
  const mp = month > 2 ? month - 3 : month + 9;
  const doy = Math.floor((153 * mp + 2) / 5) + day - 1;
  const doe = yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy;
  return era * 146097 + doe - 719468;
}

function fail(message) {
  throw new Error(message);
}

function object(value, keys, what) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) fail(`${what} is not an object`);
  for (const key of Object.keys(value)) {
    if (!keys.includes(key)) fail(`${what}: unknown field ${key}`);
  }
  return value;
}

function text(value, what) {
  if (typeof value !== "string") fail(`${what} is not a text`);
  return value;
}

function choice(value, allowed, what) {
  if (!allowed.includes(value)) fail(`${what} must be one of ${allowed.join(", ")}`);
  return value;
}

function score(value, what) {
  if (!Number.isInteger(value) || value < 0 || value > 100) fail(`${what} must be an integer 0 to 100`);
  return value;
}

/** Copy the optional text fields that are present and not null. */
function optionalTexts(from, to, keys, what) {
  for (const key of keys) {
    if (from[key] !== undefined && from[key] !== null) to[key] = text(from[key], `${what}${key}`);
  }
}

function readPart(value) {
  object(value, ["kind", "id", "parent"], "part");
  const part = { kind: choice(value.kind, KINDS, "part.kind"), id: text(value.id, "part.id") };
  optionalTexts(value, part, ["parent"], "part.");
  return part;
}

function readSuppression(value, version2) {
  object(value, ["who", "why", "added", "until", "where", "state"], "suppression");
  const out = {};
  optionalTexts(value, out, ["who", "why", "added", "until", "where"], "suppression.");
  if (value.state !== undefined && value.state !== null) {
    out.state = choice(value.state, STATES, "suppression.state");
  }
  for (const key of ["added", "until"]) {
    if (key in out && dayNumber(out[key]) === null) {
      fail(`suppression.${key} ${JSON.stringify(out[key])} is not a YYYY-MM-DD calendar date`);
    }
  }
  const kinds = version2 ? /^(file|inline|baseline|flag):[\s\S]/ : /^(file|inline|baseline):[\s\S]/;
  if ("where" in out && !kinds.test(out.where)) {
    fail("suppression.where is not file:<path>, inline:<path:line> or baseline:<file> (version 2: or flag:<name>)");
  }
  return out;
}

const VERSION_2_FIELDS = ["finding", "location", "fix", "url"];

/** Read and check one record; returns it as a report writes it. */
export function readRecord(value) {
  object(
    value,
    [
      "schema",
      ...VERSION_2_FIELDS,
      "subject",
      "check",
      "checker",
      "outcome",
      "weight",
      "severity",
      "confidence",
      "evidence",
      "part",
      "suppression",
    ],
    "record",
  );
  if ("weight" in value === "severity" in value) fail("a record needs exactly one of weight and severity");
  const record = { subject: text(value.subject, "subject"), check: text(value.check, "check") };
  for (const key of ["subject", "check"]) {
    if (isBlank(record[key])) fail(`${key} is empty`);
  }
  record.outcome = choice(value.outcome, OUTCOMES, "outcome");
  record.weight = score("weight" in value ? value.weight : value.severity, "weight");
  record.confidence = score(value.confidence, "confidence");
  optionalTexts(value, record, ["checker", "evidence", "schema", ...VERSION_2_FIELDS], "");
  if (record.schema === undefined) {
    const held = VERSION_2_FIELDS.find((key) => key in record);
    if (held !== undefined) fail(`${held} is a check-result/2 field and the record has no schema`);
  } else if (record.schema !== "check-result/2") {
    fail(`schema ${JSON.stringify(record.schema)} is not check-result/2`);
  }
  if (record.finding !== undefined && isBlank(record.finding)) fail("finding is empty");
  if (value.part !== undefined && value.part !== null) record.part = readPart(value.part);
  if (value.suppression !== undefined && value.suppression !== null) {
    record.suppression = readSuppression(value.suppression, record.schema !== undefined);
  }
  return record;
}

/** Read JSON Lines: one record per line, blank lines ignored. */
export function readLines(source) {
  const records = [];
  source.split("\n").forEach((line, index) => {
    if (line.trim() === "") return;
    try {
      records.push(readRecord(JSON.parse(line)));
    } catch (error) {
      fail(`line ${index + 1}: ${error.message}`);
    }
  });
  return records;
}

/** `[score.suppression_days]`: the most days a suppression on a record of this weight holds. */
function suppressionDays(weight, days) {
  const bands = [[90, "critical"], [70, "high"], [40, "medium"], [1, "low"], [0, "info"]];
  const [, level] = bands.find(([lowest]) => weight >= lowest);
  return Math.min(days?.[level] ?? MAX_SUPPRESSION_DAYS, MAX_SUPPRESSION_DAYS);
}

/** The weight a record is judged with: the policy's when `[score.weights]` names it, else the producer's. */
export function weightOf(record, params) {
  const own = (table, key) => (table !== undefined && Object.hasOwn(table, key) ? table[key] : undefined);
  const byCheck = own(params?.weights?.checks, record.check);
  if (byCheck !== undefined) return byCheck;
  if (record.checker !== undefined) {
    const name = withoutVersion(record.checker);
    const found = Object.entries(params?.weights?.checkers ?? {}).find(([key]) => withoutVersion(key) === name);
    if (found) return found[1];
  }
  return record.weight;
}

function replacedWeights(records, params) {
  const seen = new Map();
  for (const r of records) {
    const to = weightOf(r, params);
    if (to === r.weight) continue;
    const entry = { check: r.check, ...(r.checker === undefined ? {} : { checker: r.checker }), from: r.weight, to };
    seen.set(JSON.stringify(entry), entry);
  }
  return [...seen.values()];
}

export function isSuppressed(record, today, params) {
  const s = record.suppression;
  if (!s || s.why === undefined || isBlank(s.why)) return false;
  if (s.state !== undefined && s.state !== "active") return false;
  const now = dayNumber(today);
  const added = s.added === undefined ? null : dayNumber(s.added);
  if (now === null || added === null) return false;
  let last = added + suppressionDays(weightOf(record, params), params?.suppression_days);
  if (s.until !== undefined && s.until !== null) {
    const until = dayNumber(s.until);
    if (until === null) return false;
    last = Math.min(last, until);
  }
  return now >= added && now <= last;
}

const roundHalfUp = (a, b) => Math.floor((2 * a + b) / (2 * b));
const counted = (r) => ["pass", "good", "warn", "fail"].includes(r.outcome);
const unchecked = (r) => r.outcome === "unknown" || r.outcome === "error";
const bad = (r) => r.outcome === "fail" || r.outcome === "warn";

/** Health and coverage of one subject's records. */
export function aggregate(records, params, today) {
  const warn = Math.round(params.warn_credit * 1000);
  const cap = params.critical_cap;
  let num = 0;
  let den = 0;
  let checkedWeight = 0;
  let uncheckedWeight = 0;
  let capFails = 0;
  let suppressedCount = 0;
  let suppressedWeight = 0;
  let sure = 0;
  let askable = 0;
  for (const given of records) {
    const r = { ...given, weight: weightOf(given, params) };
    if (isSuppressed(r, today, params)) {
      suppressedCount += 1;
      // At full confidence: a finding nobody judges must not shrink by calling itself unsure.
      if (counted(r) || unchecked(r)) suppressedWeight += Math.max(r.weight, 1) * 100;
      continue;
    }
    if (counted(r)) {
      const w = Math.max(r.weight, 1) * (params.confidence_weighting ? r.confidence : 100);
      const credit = r.outcome === "fail" ? 0 : r.outcome === "warn" ? warn : 1000;
      num += w * credit;
      den += w * 1000;
      checkedWeight += w;
      // Certainty reads `confidence` whether or not health does.
      sure += Math.max(r.weight, 1) * r.confidence;
      askable += Math.max(r.weight, 1) * 100;
      if (cap && r.outcome === "fail" && r.weight >= cap.min_severity && r.confidence >= cap.min_confidence) {
        capFails += 1;
      }
    } else if (unchecked(r)) {
      uncheckedWeight += Math.max(r.weight, 1) * 100;
    }
  }
  const uncapped = den > 0 ? roundHalfUp(100 * num, den) : null;
  const capped = cap && capFails > 0 && uncapped !== null && uncapped > cap.health_max;
  const total = checkedWeight + uncheckedWeight;
  const coverage = total > 0 ? roundHalfUp(100 * checkedWeight, total) : null;
  const all = total + suppressedWeight;
  return {
    suppressedCount,
    suppressedWeightShare: all > 0 ? roundHalfUp(100 * suppressedWeight, all) : 0,
    health: capped ? cap.health_max : uncapped,
    uncapped,
    coverage,
    partial: coverage !== null && coverage < 50,
    certainty: askable > 0 ? roundHalfUp(100 * sure, askable) : null,
    cap: capped ? { rule: "critical-cap", fails: capFails, health_max: cap.health_max } : null,
  };
}

// The checker without a trailing version: `tool 1.2.0` and `tool 1.3.0` are one checker.
const withoutVersion = (checker) => checker.replace(/ v*[0-9][^ ]*$/, "");
const ofChecker = (r, name) => r.checker !== undefined && withoutVersion(r.checker) === withoutVersion(name);

/** The required checkers and checks, in policy order, without any counted record. */
function missingRequired(records, accept) {
  const ran = records.filter(counted);
  return {
    checkers: (accept.required_checkers ?? []).filter((name) => !ran.some((r) => ofChecker(r, name))),
    checks: (accept.required_checks ?? []).filter((id) => !ran.some((r) => r.check === id)),
  };
}

const checkerOf = (r) => (r.checker === undefined ? null : withoutVersion(r.checker));

/** The records grouped by checker, in order of first appearance. */
const byChecker = (records) =>
  [...new Set(records.map(checkerOf))].map((name) => ({ name, own: records.filter((r) => checkerOf(r) === name) }));

/** The checkers with a counted fail whose own health is below `min`, and those that only could not check. */
function checkersBelow(records, params, min, today) {
  return byChecker(records)
    .map(({ name, own }) => {
      const health = aggregate(own, params, today).health;
      const live = own.filter((r) => !isSuppressed(r, today, params));
      // A floor of 0 never rejects.
      const below = health === null ? min > 0 && live.some(unchecked) : health < min && live.some((r) => r.outcome === "fail");
      return { name, value: health, below };
    })
    .filter((c) => c.below);
}

/** The checkers whose own certainty, their warnings left out, is below `min`. */
function checkersUnsure(records, params, min, today) {
  return byChecker(records)
    .map(({ name, own }) => ({ name, value: aggregate(own.filter((r) => r.outcome !== "warn"), params, today).certainty }))
    .filter((c) => c.value !== null && c.value < min);
}

const namedCheckers = (checkers) => checkers.map((c) => `${c.name ?? "(no checker)"} ${c.value ?? "unknown"}`).join(", ");

function recordsBehind(rule, records, policy, today) {
  const accept = policy.accept;
  const missing = missingRequired(records, accept);
  const live = (r) => !isSuppressed(r, today, policy.score);
  const below =
    rule === "min_checker_health"
      ? checkersBelow(records, policy.score, accept.min_checker_health, today).map((c) => c.name)
      : [];
  const filters = {
    no_fail_at: (r) =>
      r.outcome === "fail" &&
      live(r) &&
      weightOf(r, policy.score) >= accept.no_fail_at.min_severity &&
      r.confidence >= accept.no_fail_at.min_confidence,
    min_health: (r) => live(r) && bad(r),
    min_coverage: (r) => live(r) && unchecked(r),
    required_members: (r) =>
      r.outcome === "error" ||
      missing.checks.includes(r.check) ||
      missing.checkers.some((name) => ofChecker(r, name)),
    suppressions: (r) => r.suppression !== undefined && live(r) && bad(r),
    unknown_health: () => true,
    max_suppressed_share: (r) => !live(r),
    min_checker_health: (r) => live(r) && (bad(r) || unchecked(r)) && below.includes(checkerOf(r)),
    min_certainty: (r) => live(r) && counted(r) && r.confidence < accept.min_certainty,
  };
  return records.filter(filters[rule]);
}

/** The area of a record by `[areas]`: its check's, else its checker's (without a version), else null. */
function areaOf(record, areas) {
  if (areas?.checks && Object.hasOwn(areas.checks, record.check)) return areas.checks[record.check];
  if (record.checker !== undefined) {
    const name = withoutVersion(record.checker);
    const found = Object.entries(areas?.checkers ?? {}).find(([key]) => withoutVersion(key) === name);
    if (found) return found[1];
  }
  return null;
}

/** Health of each area, in order of first appearance; none when `[areas]` names nothing. */
function byArea(records, areas, params, today) {
  if (![areas?.checks, areas?.checkers].some((table) => Object.keys(table ?? {}).length > 0)) return [];
  const groups = new Map();
  for (const r of records) {
    const area = areaOf(r, areas);
    if (!groups.has(area)) groups.set(area, []);
    groups.get(area).push(r);
  }
  return [...groups].map(([area, own]) => {
    const { health, coverage, partial } = aggregate(own, params, today);
    return { area, health, coverage, partial, records: own.length };
  });
}

/** The named area held worst: unknown health first, then lowest health, lowest coverage, first to appear. */
function weakestArea(areas) {
  const ranked = areas.filter((a) => a.area !== null && (a.health !== null || a.coverage !== null));
  const worse = (a, b) =>
    (a.health ?? -1) - (b.health ?? -1) || (a.coverage ?? -1) - (b.coverage ?? -1);
  return ranked.reduce((worst, a) => (worst === null || worse(a, worst) < 0 ? a : worst), null);
}

/** The verdict-report/1 object; `chosen` is a built-in name or a policy object. Throws when the set is undecidable. */
export function report(records, chosen, today) {
  const policy = typeof chosen === "string" ? (POLICIES[chosen] ?? fail(`unknown policy ${chosen}`)) : chosen;
  if (dayNumber(today) === null) fail(`today ${JSON.stringify(today)} is not a YYYY-MM-DD calendar date`);
  const other = records.find((r) => r.subject !== records[0].subject);
  if (other) {
    fail(
      `records of different subjects (${JSON.stringify(records[0].subject)} and ` +
        `${JSON.stringify(other.subject)}): judge one subject at a time`,
    );
  }
  const a = policy.accept;
  const health = aggregate(records, policy.score, today);
  const behind = (rule) => recordsBehind(rule, records, policy, today);
  const rules = [];
  const rule = (name, ok, detail) => rules.push({ rule: name, ok, detail });
  if (a.no_fail_at) {
    const hits = behind("no_fail_at");
    const first = hits.length > 0 ? ` [check ${hits[0].check}]` : "";
    rule(
      "no_fail_at",
      hits.length === 0,
      `${hits.length} active fail at weight >= ${a.no_fail_at.min_severity} ` +
        `and confidence >= ${a.no_fail_at.min_confidence}${first}`,
    );
  }
  if (health.health === null) rule("min_health", true, "health unknown, see unknown_health");
  else rule("min_health", health.health >= a.min_health, `health ${health.health} >= ${a.min_health}`);
  const coverage = health.coverage ?? 0;
  rule("min_coverage", coverage >= a.min_coverage, `coverage ${coverage} % >= ${a.min_coverage}`);
  const errors = records.filter((r) => r.outcome === "error").length;
  const { checkers, checks } = missingRequired(records, a);
  const missing = [...checkers.map((name) => `checker ${name}`), ...checks.map((id) => `check ${id}`)];
  rule(
    "required_members",
    (a.required_members === "any" || errors === 0) && missing.length === 0,
    `${errors} checker(s) did not run` + (missing.length > 0 ? `; missing required: ${missing.join(", ")}` : ""),
  );
  const valid = records.filter((r) => isSuppressed(r, today, policy.score)).length;
  const lapsed = behind("suppressions");
  const expired = lapsed.length;
  const undated = lapsed.filter((r) => !r.suppression.added && (r.suppression.why ?? "").trim() !== "").length;
  rule(
    "suppressions",
    a.suppressions === "ignore" || expired === 0,
    `${valid} valid, ${expired} expired or without a reason` +
      (undated > 0 ? `; ${undated} of them without an added date, so it cannot hold` : ""),
  );
  const known = health.health !== null;
  rule("unknown_health", known || a.unknown_health === "accept", known ? "health known" : "no counted result");
  if (a.max_suppressed_share !== undefined) {
    const share = health.suppressedWeightShare;
    rule(
      "max_suppressed_share",
      share <= a.max_suppressed_share,
      `${share} % of the weight is suppressed (${health.suppressedCount} record(s)) <= ${a.max_suppressed_share}`,
    );
  }
  if (a.min_checker_health !== undefined) {
    const min = a.min_checker_health;
    const below = checkersBelow(records, policy.score, min, today);
    rule(
      "min_checker_health",
      below.length === 0,
      `${below.length} checker(s) below health ${min}` + (below.length > 0 ? `: ${namedCheckers(below)}` : ""),
    );
  }
  if (a.min_certainty !== undefined) {
    if (health.certainty === null) rule("min_certainty", true, "certainty unknown, see unknown_health");
    else {
      const unsure = checkersUnsure(records, policy.score, a.min_certainty, today);
      const named = unsure.length > 0 ? `; ${unsure.length} checker(s) below: ${namedCheckers(unsure)}` : "";
      rule(
        "min_certainty",
        health.certainty >= a.min_certainty && unsure.length === 0,
        `certainty ${health.certainty} >= ${a.min_certainty}${named}`,
      );
    }
  }
  const areas = byArea(records, policy.areas, policy.score, today);
  const weakest = weakestArea(areas);
  const replaced = replacedWeights(records, policy.score);
  const weights = policy.score.weights;
  const reweighed = [weights?.checks, weights?.checkers].some((table) => Object.keys(table ?? {}).length > 0);
  return {
    schema: "verdict-report/1",
    verdict: rules.every((r) => r.ok) ? "accept" : "reject",
    subject: records.length > 0 ? records[0].subject : null,
    today,
    policy: { name: policy.name, version: policy.version, hash: policy.hash, looser_than_default: policy.looser || reweighed },
    health: health.health,
    health_uncapped: health.uncapped,
    coverage: health.coverage,
    partial: health.partial,
    certainty: health.certainty,
    cap: health.cap,
    suppressed_count: health.suppressedCount,
    suppressed_weight_share: health.suppressedWeightShare,
    required_listed: (a.required_checkers?.length ?? 0) + (a.required_checks?.length ?? 0) > 0,
    ...(replaced.length > 0 ? { replaced_weights: replaced } : {}),
    rules,
    failed: rules
      .filter((r) => !r.ok)
      .map((r) => ({ rule: r.rule, detail: r.detail, records: behind(r.rule) })),
    ...(areas.length > 0 ? { areas } : {}),
    ...(weakest === null ? {} : { weakest_area: weakest.area }),
  };
}
