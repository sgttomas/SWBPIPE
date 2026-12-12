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
  if (!step.observed.every(o => typeof o.value === "string" && o.value === o.expected)) {
    return "observation mismatch";
  }
  if (step.falsified !== "failed") return "falsified outcome did not fail";
  return null;
}

const claimsItem = (step, item) => step.items.some(entry => entry === item || entry?.item === item);
const shown = (step, label) => step.observed.some(o => o.label === label && o.value === o.expected && o.falsified === "failed");
const labels = value => Array.isArray(value) && value.length > 0 && value.every(nonempty);

/** Why an item's declared expectations cannot be used, or null when they are one consistent form. */
export function declarationProblem(entry) {
  if (!entry || typeof entry !== "object" || Array.isArray(entry) || Object.keys(entry).length !== 1) return "inconsistent declaration";
  if (Object.hasOwn(entry, "observe")) return labels(entry.observe) ? null : "inconsistent declaration";
  const parts = entry.parts;
  if (!parts || typeof parts !== "object" || Array.isArray(parts) || !Object.keys(parts).length) return "inconsistent declaration";
  return Object.keys(parts).every(nonempty) && Object.values(parts).every(labels) ? null : "inconsistent declaration";
}

function gap(item, id, steps, coverage) {
  const named = steps.filter(step => step.requirements.includes(id) && claimsItem(step, item));
  if (!named.length) return { item, reason: "no step" };
  const passing = named.filter(step => !rejection(step));
  if (!passing.length) return { item, reason: rejection(named[0]) };
  if (!Object.hasOwn(coverage, item)) return { item, reason: "no declared observation" };
  const problem = declarationProblem(coverage[item]);
  if (problem) return { item, reason: problem };
  if (coverage[item].observe) {
    const missingObservations = coverage[item].observe.filter(label => !passing.some(step => shown(step, label)));
    return missingObservations.length ? { item, reason: "missing observations", missingObservations } : null;
  }
  const missingParts = Object.entries(coverage[item].parts).filter(([part, required]) => !required.every(label =>
    passing.some(step => step.items.some(entry => entry?.item === item && entry.part === part) && shown(step, label))))
    .map(([part]) => part);
  return missingParts.length ? { item, reason: "missing clauses", missingParts } : null;
}

/** Combine witnesses in one window, keeping gaps in PRD and ledger order. */
export function report({ prd, ledger: rows, deliverables: registered, results, window = "product", coverage = {} }) {
  const population = typeof prd === "string" ? requirements(prd) : prd;
  const items = typeof rows === "string" ? ledger(rows) : rows;
  const pieces = typeof registered === "string" ? deliverables(registered) : registered;
  const steps = results.window === window ? results.steps.filter(step => pieces.has(step.piece)) : [];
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
      const problem = gap(item, id, steps, coverage);
      if (problem) missing.push(problem);
    }
    if (missing.length) unproved.push({ id, name, missing });
  }
  const linked = new Set(items.filter(row => row.requirements.some(id => population.some(req => req.id === id))).map(row => row.item));
  const coverageProblems = Object.keys(coverage).sort().flatMap(item => {
    const problem = declarationProblem(coverage[item]) ?? (linked.has(item) ? null : "declared item not linked to a requirement");
    return problem ? [{ item, reason: problem }] : [];
  });
  return { window, unproved, missingAssignments: [...assignments.values()], coverageProblems };
}

const validWindow = value => ["purpose-built", "product"].includes(value);
const nonempty = value => typeof value === "string" && value.trim() !== "";
const list = (value, valid) => Array.isArray(value) && value.every(valid);

function validStep(step) {
  return nonempty(step.file) && nonempty(step.piece) && nonempty(step.id)
    && list(step.requirements, nonempty)
    && list(step.items, entry => nonempty(entry) || (nonempty(entry.item) && nonempty(entry.part)))
    && ["passed", "failed", "skipped"].includes(step.status)
    && list(step.observed, o => nonempty(o.label) && typeof o.value === "string" && typeof o.expected === "string"
      && ["failed", "passed"].includes(o.falsified))
    && ["failed", "passed", null].includes(step.falsified);
}

function main() {
  const { values } = parseArgs({ options: {
    results: { type: "string" }, window: { type: "string", default: "product" },
    coverage: { type: "string", default: fileURLToPath(new URL("./coverage.json", import.meta.url)) },
  } });
  const results = JSON.parse(readFileSync(values.results === "-" ? 0 : values.results, "utf8"));
  const coverage = JSON.parse(readFileSync(values.coverage, "utf8")).items;
  if (!validWindow(values.window) || !validWindow(results.window)
    || results.schema !== "swbpipe-real-window-results/v1"
    || typeof results.head !== "string" || !/^[a-f0-9]{40}$/i.test(results.head)
    || typeof results.invocation !== "string" || !/^[a-f0-9]+$/i.test(results.invocation)
    || !list(results.steps, validStep)
    || !coverage || typeof coverage !== "object" || Array.isArray(coverage)) {
    throw new Error("Invalid report input");
  }
  const root = fileURLToPath(new URL("../../../", import.meta.url));
  const checked = spawnSync("git", ["rev-parse", "HEAD"], { cwd: root, encoding: "utf8" }).stdout?.trim();
  if (results.head !== checked) throw new Error("Results are not from the checked-out revision");
  const { ledger: ledgerText, deliverables: deliverablesText } = registers();
  const output = report({
    prd: readFileSync(new URL("../../../docs/PRD.md", import.meta.url), "utf8"),
    ledger: ledgerText,
    deliverables: deliverablesText,
    results, window: values.window, coverage,
  });
  console.log(JSON.stringify(output, null, 2));
  return output.unproved.length || output.coverageProblems.length ? 1 : 0;
}

if (import.meta.main) {
  try {
    process.exitCode = main();
  } catch {
    console.error("Cannot read coverage report inputs.");
    process.exitCode = 2;
  }
}
