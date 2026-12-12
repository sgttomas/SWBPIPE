import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

/** Read the stable references and their complete statements in document order. */
export function requirements(prdText) {
  const section = prdText.split(/^## 4\. Requirements\s*$/m)[1]?.split(/^## /m)[0];
  if (!section) throw new Error("Missing requirements section");
  const entries = [];
  let current;
  for (const line of section.split(/\r?\n/)) {
    const match = /^- \*\*(REQ-\d+)\*\*\s+(.+)$/.exec(line);
    if (match) {
      current = { id: match[1], name: match[2].trim() };
      entries.push(current);
    } else if (current && /^\s+\S/.test(line)) {
      current.name += " " + line.trim();
    } else if (line.startsWith("- ")) {
      throw new Error("Malformed requirement");
    }
  }
  if (!entries.length || new Set(entries.map(r => r.id)).size !== entries.length) {
    throw new Error("Missing or duplicate requirements");
  }
  return entries;
}

function records(text, columns) {
  const source = text.replace(/^\uFEFF/, "");
  const field = /(?:"((?:[^"]|"")*)"|([^",\r\n]*))(,|\r\n?|\n|$)/y;
  const rows = [];
  let row = [];
  while (field.lastIndex < source.length || row.length) {
    const match = field.exec(source);
    if (!match) throw new Error("Invalid CSV field");
    row.push(match[1] === undefined ? match[2] : match[1].replaceAll('""', '"'));
    if (match[3] === ",") continue;
    if (row.length > 1 || row[0] !== "") rows.push(row);
    row = [];
  }
  const header = rows.shift();
  if (!header || !columns.every(key => header.includes(key)) || new Set(header).size !== header.length) {
    throw new Error("Invalid CSV header");
  }
  return rows.map(values => {
    if (values.length !== header.length) throw new Error("Invalid CSV row");
    return Object.fromEntries(columns.map(key => [key, values[header.indexOf(key)].trim()]));
  });
}

/** The two registers' text, from the one reader allowed to read them. */
export function registers() {
  const reader = fileURLToPath(new URL("./registers.py", import.meta.url));
  const result = spawnSync("python3", ["-B", reader], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  if (result.status !== 0) throw new Error("Cannot read the registers");
  return JSON.parse(result.stdout);
}

/** Read the IN items and their requirement and deliverable links. */
export function ledger(csvText) {
  return records(csvText, ["ScopeItemID", "InOutStatus", "SourceRef", "DeliverableIDs"])
    .filter(row => row.InOutStatus === "IN")
    .map(row => ({
      item: row.ScopeItemID,
      requirements: row.SourceRef.match(/\bREQ-\d+\b/g) ?? [],
      deliverables: row.DeliverableIDs.split(";").map(id => id.trim()).filter(Boolean),
    }));
}

/** Read the registered deliverable IDs. */
export function deliverables(csvText) {
  return new Set(records(csvText, ["DeliverableID"]).map(row => row.DeliverableID));
}

function rejection(step) {
  if (step.status !== "passed") return "step " + step.status;
  if (!step.observed?.length) return "no observation";
  if (!step.observed.some(o => typeof o.value === "string" && o.value === o.expected)) {
    return "observation mismatch";
  }
  if (step.falsified !== "failed") return "falsified outcome did not fail";
  return null;
}

function gap(item, id, steps, clauses) {
  const claims = steps.filter(step => step.requirements.includes(id));
  if (steps.some(step => step.items.some(entry => entry.item === item))) {
    if (!clauses[item]?.length) return { item, reason: "no declared clauses" };
    const covered = new Set();
    for (const step of claims) {
      if (rejection(step)) continue;
      for (const entry of step.items) {
        if (entry.item === item) covered.add(entry.part);
      }
    }
    const missingParts = clauses[item].filter(part => !covered.has(part));
    return missingParts.length ? { item, reason: "missing clauses", missingParts } : null;
  }
  const reasons = claims.filter(step => step.items.includes(item)).map(rejection);
  if (reasons.includes(null)) return null;
  return { item, reason: reasons[0] ?? "no step" };
}

/** Combine witnesses in one window, keeping gaps in PRD and ledger order. */
export function report({ prd, ledger: rows, deliverables: registered, results, window = "product", clauses = {} }) {
  const population = typeof prd === "string" ? requirements(prd) : prd;
  const items = typeof rows === "string" ? ledger(rows) : rows;
  const pieces = typeof registered === "string" ? deliverables(registered) : registered;
  const steps = results.window === window ? results.steps : [];
  const unproved = [];
  const assignments = new Map();
  for (const { id, name } of population) {
    const linked = items.filter(row => row.requirements.includes(id));
    const missing = [];
    if (!linked.length) {
      unproved.push({ id, name, reason: "no assigned items", missing });
      continue;
    }
    for (const { item, deliverables: assigned } of linked) {
      const unknown = assigned.filter(piece => !pieces.has(piece));
      if (!assigned.length || unknown.length) {
        const reason = assigned.length ? "unknown assignment" : "missing assignment";
        assignments.set(item, { item, reason, unknown });
        missing.push({ item, reason });
        continue;
      }
      const problem = gap(item, id, steps, clauses);
      if (problem) missing.push(problem);
    }
    if (missing.length) unproved.push({ id, name, missing });
  }
  return { window, unproved, missingAssignments: [...assignments.values()] };
}

const validWindow = value => ["purpose-built", "product"].includes(value);
const nonempty = value => typeof value === "string" && value.trim() !== "";
const list = (value, valid) => Array.isArray(value) && value.every(valid);

function validStep(step) {
  return nonempty(step.file) && nonempty(step.piece) && nonempty(step.id)
    && list(step.requirements, nonempty)
    && list(step.items, entry => nonempty(entry) || (nonempty(entry.item) && nonempty(entry.part)))
    && ["passed", "failed", "skipped"].includes(step.status)
    && list(step.observed, o => nonempty(o.label) && typeof o.value === "string" && typeof o.expected === "string")
    && ["failed", "passed", null].includes(step.falsified);
}

function main() {
  const { values } = parseArgs({ options: {
    results: { type: "string" }, window: { type: "string", default: "product" }, clauses: { type: "string" },
  } });
  const results = JSON.parse(readFileSync(values.results === "-" ? 0 : values.results, "utf8"));
  const clauses = values.clauses === undefined ? {} : JSON.parse(readFileSync(values.clauses, "utf8"));
  if (!validWindow(values.window) || !validWindow(results.window)
    || results.schema !== "swbpipe-real-window-results/v1"
    || typeof results.head !== "string" || !/^[a-f0-9]{40}$/i.test(results.head)
    || typeof results.invocation !== "string" || !/^[a-f0-9]+$/i.test(results.invocation)
    || !list(results.steps, validStep)
    || !clauses || typeof clauses !== "object" || Array.isArray(clauses)
    || !Object.values(clauses).every(parts => list(parts, nonempty))) {
    throw new Error("Invalid report input");
  }
  const { ledger: ledgerText, deliverables: deliverablesText } = registers();
  const output = report({
    prd: readFileSync(new URL("../../../docs/PRD.md", import.meta.url), "utf8"),
    ledger: ledgerText,
    deliverables: deliverablesText,
    results, window: values.window, clauses,
  });
  console.log(JSON.stringify(output, null, 2));
  return output.unproved.length ? 1 : 0;
}

if (import.meta.main) {
  try {
    process.exitCode = main();
  } catch {
    console.error("Cannot read coverage report inputs.");
    process.exitCode = 2;
  }
}
