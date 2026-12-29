import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { deliverables, ledger, registers, report, requirements } from "./report.mjs";

const window = "purpose-built";
const empty = { window, unproved: [], missingAssignments: [], coverageProblems: [] };
const results = steps => ({
  schema: "swbpipe-real-window-results/v1", window, head: "a".repeat(40), invocation: "beef", steps,
});
const observation = (label, value) => ({ label, value, expected: value, falsified: "failed" });

function step(req, item, piece = "DEL-01-04", observed = observation("Count", "1")) {
  return {
    file: "steps/" + piece + "/synthetic.json", piece,
    id: [req, item.item ?? item, item.part].filter(Boolean).join("/"),
    requirements: [req], items: [item], status: "passed", observed: [observed], falsified: "failed",
  };
}

const header = "ScopeItemID,InOutStatus,SourceRef,DeliverableIDs\n";
const fixture = {
  prd: "## 4. Requirements\n- **REQ-001** Count.\n",
  ledger: header + "SOW-001,IN,REQ-001,DEL-01-04\n",
  deliverables: "DeliverableID\nDEL-01-04\n",
};
const witness = step("REQ-001", "SOW-001");
const count = { id: "REQ-001", name: "Count." };
const problem = reason => ({ ...count, missing: [{ item: "SOW-001", reason }] });
const counted = { "SOW-001": { observe: ["Count"] } };
const check = (steps, options = {}) => report({ ...fixture, window, results: results(steps), coverage: counted, ...options });

test("only section four declarations count, including wrapped statements and nested clauses", () => {
  const text = [
    "- **REQ-099** Outside.", "## 4. Requirements", "### 4.1 Names",
    "- **REQ-001** See REQ-009", "  for details.", "  - A clause.",
    "## 5. Outside", "- **REQ-002** Outside.",
  ].join("\r\n");
  assert.deepEqual(requirements(text), [{ id: "REQ-001", name: "See REQ-009 for details. - A clause." }]);
  assert.throws(() => requirements("## 5. Outside"));
  assert.throws(() => requirements(fixture.prd + "- **REQ-001** Another."));
});

test("both registers handle escaped quotes, commas, embedded newlines, CRLF and a final unterminated row", () => {
  const csv = '\uFEFFName,DeliverableID\r\n"Two, ""quoted""\r\nlines",DEL-01-04\r\nOther,"DEL-10-02"';
  assert.deepEqual(deliverables(csv), new Set(["DEL-01-04", "DEL-10-02"]));
  const rows = ledger(header + 'SOW-001,IN,"PRD 3, ""name""\nREQ-001; REQ-002","DEL-01-04; DEL-10-02"\n'
    + "SOW-002,OUT,REQ-001,\n");
  assert.deepEqual(rows, [{
    item: "SOW-001", requirements: ["REQ-001", "REQ-002"], deliverables: ["DEL-01-04", "DEL-10-02"],
  }]);
  assert.throws(() => ledger(header + 'SOW-001,IN,"open,DEL-01-04'));
  assert.throws(() => ledger(header + "SOW-001,IN,REQ-001"));
  assert.throws(() => deliverables("Name\nOther"));
});

for (const [title, change, reason] of [
  ["no steps", null, "no step"],
  ["claim without observation", { observed: [] }, "no observation"],
  ["skipped", { status: "skipped" }, "step skipped"],
  ["failed", { status: "failed" }, "step failed"],
  ["passes when falsified", { falsified: "passed" }, "falsified outcome did not fail"],
  ["no falsification", { falsified: null }, "falsified outcome did not fail"],
  ["wrong value", { observed: [{ label: "Count", value: "0", expected: "1" }] }, "observation mismatch"],
  ["unrelated item", { items: ["SOW-002"] }, "no step"],
  ["unrelated requirement", { requirements: ["REQ-002"] }, "no step"],
]) {
  test(title + " leaves the requirement visible", () => {
    const steps = change ? [{ ...witness, ...change }] : [];
    assert.deepEqual(check(steps), { ...empty, unproved: [problem(reason)] });
  });
}

test("purpose-built results cannot close product gaps and vice versa", () => {
  assert.deepEqual(check([witness]), empty);
  const gap = check([]);
  assert.deepEqual(check([witness], { window: "product" }), { ...gap, window: "product" });
  const product = { ...results([witness]), window: "product" };
  assert.deepEqual(check([], { results: product }), gap);
  assert.deepEqual(report({ ...fixture, results: product, coverage: counted }), { ...empty, window: "product" });
});

test("OUT items and absent links leave a requirement with no assigned items", () => {
  const expected = { ...empty, unproved: [{ ...count, reason: "no assigned items", missing: [] }] };
  assert.deepEqual(check([witness], { ledger: header, coverage: {} }), expected);
  assert.deepEqual(check([witness], { ledger: header + "SOW-001,OUT,REQ-001,", coverage: {} }), expected);
});

test("empty and partly unknown assignments stay visible despite witnesses", () => {
  const rows = header + "SOW-001,IN,REQ-001,\nSOW-002,IN,REQ-001,DEL-01-04;DEL-99-99\n";
  const absent = { item: "SOW-001", reason: "missing assignment" };
  const unknown = { item: "SOW-002", reason: "unknown assignment" };
  assert.deepEqual(check([witness, step(count.id, "SOW-002")], { ledger: rows }), {
    window, unproved: [{ ...count, missing: [absent, unknown] }],
    missingAssignments: [{ ...absent, unknown: [] }, { ...unknown, unknown: ["DEL-99-99"] }], coverageProblems: [],
  });
});

test("shared items need witnesses under each requirement and a missing assignment is reported once", () => {
  const shared = {
    prd: fixture.prd + "- **REQ-002** Another.\n",
    ledger: header + "SOW-001,IN,REQ-001;REQ-002,DEL-01-04",
  };
  const other = step("REQ-002", "SOW-001");
  assert.deepEqual(check([other], shared), { ...empty, unproved: [problem("no step")] });
  assert.deepEqual(check([witness, other], shared), empty);
  const both = { ...witness, requirements: [count.id, "REQ-002"] };
  assert.deepEqual(check([both], shared), empty);
  const absent = check([both], { ...shared, deliverables: "DeliverableID\n" });
  assert.equal(absent.unproved.length, 2);
  assert.equal(absent.missingAssignments.length, 1);
});

test("a whole claim and parts under another requirement cannot replace a failed part", () => {
  const shared = {
    prd: fixture.prd + "- **REQ-002** Another.\n",
    ledger: header + "SOW-001,IN,REQ-001;REQ-002,DEL-01-04",
    coverage: { "SOW-001": { parts: { first: ["Count"], second: ["Count"] } } },
  };
  const part = (id, part) => step(id, { item: "SOW-001", part });
  const steps = [witness, part(count.id, "first"), part("REQ-002", "first"), part("REQ-002", "second")];
  const last = part(count.id, "second");
  const failed = { ...last, falsified: "passed" };
  assert.deepEqual(check([...steps, failed], shared), {
    ...empty, unproved: [{ ...count, missing: [
      { item: "SOW-001", reason: "missing clauses", missingParts: ["second"] },
    ] }],
  });
  assert.deepEqual(check([...steps, failed, last], shared), empty);
});

const prd = readFileSync(new URL("../../../docs/PRD.md", import.meta.url), "utf8");
const { ledger: scope, deliverables: registry } = registers();
const realRows = ledger(scope);
const realIds = new Set(requirements(prd).map(req => req.id));
const realCoverage = Object.fromEntries(realRows.filter(row => row.requirements.some(id => realIds.has(id)))
  .map(row => [row.item, { observe: ["Count"] }]));
const real = { prd: requirements(prd), ledger: realRows, deliverables: deliverables(registry), coverage: realCoverage };

function enumerate() {
  const section = prd.slice(prd.indexOf("## 4. Requirements"), prd.indexOf("## 5."));
  const declarations = section.matchAll(/^- \*\*(REQ-\d+)\*\* (.+(?:\r?\n +.+)*)/gm);
  const pieces = new Set(registry.trim().split(/\r?\n/).slice(1).map(row => row.split(",")[0]));
  const rows = scope.replace(/"(?:[^"]|"")*"/g, field => field.replace(/[,\n"]/g, " "))
    .trim().split(/\r?\n/).slice(1).map(row => row.split(","));
  const links = [];
  const unproved = [];
  for (const [, id, statement] of declarations) {
    const name = statement.replace(/\r?\n +/g, " ");
    const missing = [];
    for (const [item, status, , refs, , assigned] of rows) {
      if (status !== "IN" || !refs.split(";").some(ref => ref.trim() === id)) continue;
      const ids = assigned.split(";").map(piece => piece.trim());
      for (const piece of ids) assert.ok(pieces.has(piece), item + " has an unregistered assignment");
      links.push(step(id, item, ids[0]));
      missing.push({ item, reason: "no step" });
    }
    assert.ok(missing.length, id + " has no items");
    unproved.push({ id, name, missing });
  }
  return { links, unproved };
}

const { links, unproved } = enumerate();

test("empty results match the independent enumeration of the complete PRD and both registers", () => {
  assert.equal(unproved.length, 64);
  assert.deepEqual(check([], real), { ...empty, unproved });
});

test("passing pieces combine exactly and dropping each sole witness restores just its own gap", () => {
  assert.ok(new Set(links.map(s => s.piece)).size > 1);
  assert.deepEqual(check(links, real), empty);
  for (const omitted of links) {
    const { id, name } = unproved.find(req => req.id === omitted.requirements[0]);
    const missing = [{ item: omitted.items[0], reason: "no step" }];
    assert.deepEqual(check(links.filter(s => s !== omitted), real), {
      ...empty, unproved: [{ id, name, missing }],
    }, omitted.id);
  }
});

test("stress evidence needs both ends and the greatest stress and place on both sections", () => {
  const item = "SOW-106";
  const others = links.filter(s => !s.items.includes(item));
  const { id, name } = unproved.find(req => req.id === "REQ-044");
  const gap = details => ({ ...empty, unproved: [{ id, name, missing: [{ item, ...details }] }] });
  assert.deepEqual(check(others, real), gap({ reason: "no step" }));
  const parts = ["nominal", "reduced"].flatMap(section =>
    ["member end A", "member end B", "greatest stress and place"].map(label => section + " " + label));
  const declared = { ...realCoverage, [item]: { parts: Object.fromEntries(parts.map(part => [part, [part]])) } };
  const { [item]: _undeclared, ...undeclared } = realCoverage;
  const steps = parts.map(part => step(id, { item, part }, "DEL-03-08",
    observation(part, part.includes("place") ? "3 at 2" : "1")));
  assert.deepEqual(check([...others, ...steps], { ...real, coverage: declared }), empty);
  assert.deepEqual(check([...links, ...steps], { ...real, coverage: undeclared }), gap({ reason: "no declared observation" }));
  const plain = links.filter(s => s.items.includes(item));
  assert.deepEqual(check([...others, ...plain], { ...real, coverage: declared }), gap({ reason: "missing clauses", missingParts: parts }));
  const oneShowsAll = step(id, { item, part: parts[0] }, "DEL-03-08", observation("Count", "1"));
  assert.deepEqual(check([...others, ...parts.map(part => ({ ...oneShowsAll, items: [{ item, part }] }))], { ...real, coverage: declared }),
    gap({ reason: "missing clauses", missingParts: parts }));
  for (const missingParts of [parts.slice(3), ...parts.map(part => [part])]) {
    const present = steps.filter(s => !missingParts.includes(s.items[0].part));
    assert.deepEqual(check([...others, ...present], { ...real, coverage: declared }),
      gap({ reason: "missing clauses", missingParts }));
  }
});

test("combination entry cannot replace formation, and section and signed result fail separately", () => {
  const { id, name } = unproved.find(req => req.id === "REQ-018");
  const others = links.filter(s => !["SOW-069", "SOW-070"].includes(s.items[0]));
  const section = step(id, "SOW-069", "DEL-04-01", observation("Position, section, factors", "2, reduced, 2 and 1"));
  const combined = step(id, "SOW-070", "DEL-03-08", observation("Signed sum at 2, reduced", "2 × -3 + 1 × 2 = -4"));
  const gaps = (items, reason, more = {}) => ({
    ...empty, unproved: [{ id, name, missing: items.map(item => ({ item, reason, ...more[item] })) }],
  });
  const formation = { ...realCoverage, "SOW-069": { observe: ["Position, section, factors"] }, "SOW-070": { observe: ["Signed sum at 2, reduced"] } };
  const real18 = { ...real, coverage: formation };
  assert.deepEqual(check(others, real18), gaps(["SOW-069", "SOW-070"], "no step"));
  assert.deepEqual(check([...others, section, combined], real18), empty);
  const entry = (item) => step(id, item, "DEL-04-01", observation("Combination entered", "yes"));
  assert.deepEqual(check([...others, entry("SOW-069"), entry("SOW-070")], real18), gaps(["SOW-069", "SOW-070"], "missing observations",
    { "SOW-069": { missingObservations: ["Position, section, factors"] }, "SOW-070": { missingObservations: ["Signed sum at 2, reduced"] } }));
  assert.deepEqual(check([...others, entry("SOW-069"), combined], real18), gaps(["SOW-069"], "missing observations",
    { "SOW-069": { missingObservations: ["Position, section, factors"] } }));
  for (const [bad, good] of [[section, combined], [combined, section]]) {
    const changed = { ...bad, observed: [{ ...bad.observed[0], value: "wrong" }] };
    assert.deepEqual(check([...others, changed, good], real18), gaps(bad.items, "observation mismatch"));
  }
});

const HEAD = spawnSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim();
const current = steps => ({ ...results(steps), head: HEAD });

function cli(input, ...args) {
  const script = fileURLToPath(new URL("./report.mjs", import.meta.url));
  return spawnSync(process.execPath, [script, ...args], { input, encoding: "utf8" });
}

test("CLI defaults to product and succeeds only for a complete report in the selected window", () => {
  const input = JSON.stringify(current(links));
  const folder = mkdtempSync(path.join(tmpdir(), "real-window-coverage-"));
  const declared = path.join(folder, "coverage.json");
  writeFileSync(declared, JSON.stringify({ items: realCoverage }));
  const product = cli(input, "--results", "-", "--coverage", declared);
  assert.equal(product.status, 1, product.stderr);
  assert.deepEqual(JSON.parse(product.stdout), { ...empty, window: "product", unproved });
  const synthetic = cli(input, "--results", "-", "--window", window, "--coverage", declared);
  assert.equal(synthetic.status, 0, synthetic.stderr);
  assert.deepEqual(JSON.parse(synthetic.stdout), empty);
  const undeclared = cli(input, "--results", "-", "--window", window);
  assert.equal(undeclared.status, 1);
  rmSync(folder, { recursive: true, force: true });
});

test("CLI rejects absent, malformed and structurally invalid results without disclosing input", () => {
  const absent = cli("", "--results", "absent-coverage-input.json");
  assert.equal(absent.status, 2);
  assert.equal(absent.stdout, "");
  assert.equal(absent.stderr, "Cannot read coverage report inputs.\n");
  for (const input of ["{", "{}", JSON.stringify(current([{}])), JSON.stringify({ ...current([]), head: "bad" }),
    JSON.stringify(results(links))]) {
    const output = cli(input, "--results", "-");
    assert.equal(output.status, 2);
    assert.equal(output.stdout, "");
    assert.equal(output.stderr, absent.stderr);
  }
});

test("the register reader takes no arguments and fails when a register is missing", (t) => {
  const tree = mkdtempSync(path.join(tmpdir(), "real-window-registers-"));
  t.after(() => rmSync(tree, { recursive: true, force: true }));
  const reader = path.join(tree, "product/checks/real-window/registers.py");
  mkdirSync(path.dirname(reader), { recursive: true });
  copyFileSync(fileURLToPath(new URL("./registers.py", import.meta.url)), reader);
  const missing = spawnSync("python3", ["-B", reader], { encoding: "utf8" });
  assert.notEqual(missing.status, 0);
  assert.equal(missing.stdout, "");
  mkdirSync(path.join(tree, "execution/_Decomposition"), { recursive: true });
  writeFileSync(path.join(tree, "execution/_Decomposition/ScopeLedger.csv"), "ScopeItemID\n");
  writeFileSync(path.join(tree, "execution/_Decomposition/Deliverables.csv"), "DeliverableID\n");
  const elsewhere = path.join(tree, "elsewhere.csv");
  writeFileSync(elsewhere, "Injected\n");
  const fixed = spawnSync("python3", ["-B", reader, elsewhere], { encoding: "utf8" });
  assert.equal(fixed.status, 0);
  assert.deepEqual(JSON.parse(fixed.stdout), { ledger: "ScopeItemID\n", deliverables: "DeliverableID\n" });
});

test("malformed register text is refused, not read as empty", () => {
  assert.throws(() => ledger("ScopeItemID,InOutStatus\nSOW-1,IN\n"), /Invalid CSV header/);
  assert.throws(() => ledger('ScopeItemID,InOutStatus,SourceRef,DeliverableIDs\nSOW-1,IN,"REQ-001\n'), /Invalid CSV/);
  assert.throws(() => deliverables("DeliverableID,Name\nDEL-01-01\n"), /Invalid CSV row/);
});

test("a plain claim of an item whose clauses are declared earns nothing until every clause is shown", () => {
  const coverage = { "SOW-001": { parts: { "first end": ["Count"], "second end": ["Count"] } } };
  assert.deepEqual(check([witness], { coverage }), { ...empty, unproved: [{ ...count, missing: [{ item: "SOW-001", reason: "missing clauses", missingParts: ["first end", "second end"] }] }] });
  const both = [step("REQ-001", { item: "SOW-001", part: "first end" }), step("REQ-001", { item: "SOW-001", part: "second end" })];
  assert.deepEqual(check([witness, ...both], { coverage }), empty);
});

test("a step with any observation other than the expected one earns nothing", () => {
  const mixed = { ...witness, observed: [observation("Count", "1"), { label: "Other", value: "wrong", expected: "2" }] };
  assert.deepEqual(check([mixed]), { ...empty, unproved: [problem("observation mismatch")] });
});

test("a step from a piece that is not registered earns nothing", () => {
  assert.deepEqual(check([step("REQ-001", "SOW-001", "DEL-99-99")]), { ...empty, unproved: [problem("no step")] });
});

test("a step naming an item earns nothing unless it shows the observation declared for that item", () => {
  const processOnly = step("REQ-001", "SOW-001", "DEL-01-04", observation("Process", "4242"));
  assert.deepEqual(check([processOnly]), { ...empty, unproved: [{ ...count, missing: [{ item: "SOW-001", reason: "missing observations", missingObservations: ["Count"] }] }] });
  assert.deepEqual(check([witness], { coverage: {} }), { ...empty, unproved: [problem("no declared observation")] });
  assert.deepEqual(check([processOnly, witness]), empty);
});

test("each declared observation must itself have failed when falsified", () => {
  const unfalsified = { ...witness, observed: [{ ...observation("Count", "1"), falsified: "passed" }] };
  assert.deepEqual(check([unfalsified]), { ...empty, unproved: [{ ...count, missing: [{ item: "SOW-001", reason: "missing observations", missingObservations: ["Count"] }] }] });
});

test("an inconsistent or unlinked declaration earns nothing and is named", () => {
  for (const entry of [{}, { observe: [] }, { observe: ["Count"], parts: { a: ["Count"] } }, { parts: {} }, { parts: { a: [] } }, { observe: [""] }, ["Count"]]) {
    const outcome = check([witness], { coverage: { "SOW-001": entry } });
    assert.deepEqual(outcome.unproved, [problem("inconsistent declaration")], JSON.stringify(entry));
    assert.deepEqual(outcome.coverageProblems, [{ item: "SOW-001", reason: "inconsistent declaration" }]);
  }
  assert.deepEqual(check([witness], { coverage: { ...counted, "SOW-999": { observe: ["Count"] } } }).coverageProblems,
    [{ item: "SOW-999", reason: "declared item not linked to a requirement" }]);
});

test("CSV coverage needs the filtered table and the save receipts in both unit systems", () => {
  const { items } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
  const coverage = { "SOW-112": items["SOW-112"] };
  const { steps } = JSON.parse(readFileSync(new URL("./steps/DEL-07-01/cantilever.json", import.meta.url), "utf8"));
  const samples = steps.filter(s => s.requirements.includes("REQ-043")).map(s => ({
    ...s, piece:"DEL-07-01", status:"passed", falsified:"failed", observed:[observation(s.read, s.expect)],
  }));
  const gaps = supplied => check(supplied, {...real, coverage}).unproved.map(row => row.id);
  const missing = gaps([]);
  assert.deepEqual(missing, [...realIds]);
  assert.deepEqual(gaps(samples), missing.filter(id => id !== "REQ-043"));
  for (const dropped of samples) assert.deepEqual(gaps(samples.filter(s => s !== dropped)), missing, dropped.id);
  const saves = samples.filter(s => s.choose);
  assert.deepEqual(saves.map(s => s.choose.csv), ["Tip SI.csv", "Tip stored.csv"]);
  for (const save of saves) {
    assert.ok(save.requirements.includes("REQ-076"));
    assert.ok(save.items.some(item => item.item === "SOW-154"));
  }
});

test("the product declarations alone prove nothing and a direct edit needs both observations", () => {
  const declared = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
  assert.deepEqual(declared.items["SOW-144"], {observe: ["Model records", "Revision"]});
  const product = steps => report({...real, window:"product", coverage:declared.items, results:{...results(steps),window:"product"}});
  const none = product([]);
  assert.deepEqual(none.unproved.map(row=>row.id), [...realIds]);
  assert.deepEqual(none.coverageProblems, []);
  const records=step("REQ-070","SOW-144","DEL-11-01",observation("Model records","8"));
  const revision={...step("REQ-070","SOW-144","DEL-11-01",observation("Revision","8")),id:"revision"};
  const gaps = steps => product(steps).unproved.find(row=>row.id==="REQ-070").missing.map(gap=>gap.item);
  for (const supplied of [[records],[revision]]) assert.ok(gaps(supplied).includes("SOW-144"));
  assert.ok(!gaps([records,revision]).includes("SOW-144"));
  assert.ok(gaps([records,revision]).includes("SOW-143"));
});

test("the shell observes both work areas after each entered row without claiming shared selection", () => {
  const {steps} = JSON.parse(readFileSync(new URL("./steps/DEL-10-06/rows.json", import.meta.url), "utf8"));
  const {items} = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
  assert.ok(items["SOW-020"].parts["layout to drawing"].includes("Window drawing spans"));
  const spans = [];
  for (const step of steps) {
    const claims = step.items.map(entry => entry.item ?? entry);
    assert.ok(claims.length > 0, step.id);
    assert.ok(!claims.includes("SOW-021"), step.id);
    if (step.id === "first-open") {
      assert.ok(claims.includes("SOW-001"));
      continue;
    }
    assert.deepEqual(step.requirements, ["REQ-006"]);
    if (!step.read.list) {
      assert.ok(claims.includes("SOW-018"), step.id);
      continue;
    }
    assert.ok(step.items.some(entry => entry.item === "SOW-020" && entry.part === "layout to drawing"), step.id);
    if (step.read.list === "drawing spans") {
      assert.ok(claims.includes("SOW-001") && claims.includes("SOW-209"), step.id);
      spans.push(step.expect.length - 1);
    }
  }
  assert.deepEqual(spans, [1,2,3]);
});

test("the drawing needs submitted geometry and visible results, while shared selection stays separate", () => {
  const {items} = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
  for (const [id, own, others] of [
    ["REQ-006", ["SOW-019", "SOW-020"], ["SOW-018", "SOW-021"]],
    ["REQ-041", ["SOW-109"], ["SOW-110"]],
  ]) {
    const prd = real.prd.filter(r => r.id === id);
    const coverage = Object.fromEntries(own.map(name => [name, items[name]]));
    const rows = own.flatMap(item => Object.entries(coverage[item].parts).flatMap(([part, labels]) =>
      labels.map(label => step(id, {item, part}, "DEL-10-03", observation(label, "sample")))));
    const missing = steps => check(steps, {...real, prd, coverage}).unproved[0].missing;
    assert.deepEqual(missing(rows), others.map(item => ({item, reason:"no step"})));
    for (const row of rows) {
      const [{item, part}] = row.items;
      const gap = missing(rows.filter(r => r !== row)).find(g => g.item === item);
      assert.deepEqual(gap?.missingParts, [part], part + " " + row.observed[0].label);
    }
    const labelsOnly = rows.filter(r => !r.observed[0].label.startsWith("Window drawing "));
    assert.deepEqual(missing(labelsOnly).map(g => g.item).sort(), [...own, ...others].sort());
  }
  const drawn = items["SOW-019"].parts;
  assert.ok(drawn["Drawn node positions"].includes("Window drawing nodes"));
  for (const [name, labels] of Object.entries(drawn)) {
    if (name !== "Drawn node positions") assert.ok(labels.includes("Window drawing symbols"), name);
  }
  const results = items["SOW-109"].parts;
  for (const phase of ["first", "other", "again", "sum"]) {
    const labels = results["five spans " + phase];
    for (const list of ["shape", "reactions", "peak"]) assert.ok(labels.includes("Window drawing " + list));
  }
});

test("dropping any required reading leaves its own carry or trace incomplete", () => {
  const { items } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
  const prd = real.prd.filter(row => row.id === "REQ-090");
  const coverage = { "SOW-025": items["SOW-025"], "SOW-026": items["SOW-026"] };
  const samples = Object.entries(coverage).flatMap(([item, declaration]) =>
    Object.entries(declaration.parts).flatMap(([part, labels]) => labels.map(label =>
      step("REQ-090", { item, part }, "DEL-10-02", observation(label, "sample")))));
  const gaps = steps => check(steps, { ...real, prd, coverage }).unproved;
  assert.deepEqual(gaps(samples), []);
  for (const omitted of samples) {
    const [{ item, part }] = omitted.items;
    const remaining = samples.filter(row => row !== omitted);
    assert.deepEqual(gaps(remaining), [{ ...prd[0], missing: [{ item, reason: "missing clauses", missingParts: [part] }] }]);
  }
});

test("every connection and support reading matters and layout alone leaves drawing and result gaps", () => {
  const { items } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
  for (const [id, supplied, other] of [
    ["REQ-001", ["SOW-004", "SOW-005", "SOW-006", "SOW-007", "SOW-008", "SOW-009", "SOW-010"], []],
    ["REQ-006", ["SOW-018"], ["SOW-019", "SOW-020", "SOW-021"]],
    ["REQ-044", ["SOW-007"], ["SOW-105", "SOW-106", "SOW-107", "SOW-116"]],
  ]) {
    const requirement = real.prd.find(row => row.id === id);
    const samples = supplied.flatMap(item => Object.entries(items[item].parts).flatMap(([part, labels]) =>
      labels.map(label => step(id, { item, part }, "DEL-10-02", observation(label, "sample")))));
    const coverage = Object.fromEntries(supplied.map(item => [item, items[item]]));
    const gaps = steps => {
      const result = check(steps, { ...real, prd: [requirement], coverage });
      assert.deepEqual(result.coverageProblems, []);
      return result.unproved;
    };
    const missing = other.map(item => ({ item, reason: "no step" }));
    assert.deepEqual(gaps(samples), missing.length ? [{ ...requirement, missing }] : []);
    for (const omitted of samples) {
      const [{ item, part }] = omitted.items;
      const gap = { item, reason: "missing clauses", missingParts: [part] };
      assert.deepEqual(gaps(samples.filter(row => row !== omitted)), [{ ...requirement, missing: [gap, ...missing] }]);
    }
  }
});

test("the recorded number and offsets, the traced field and the stored carries need observations of their own", () => {
  const { items } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
  const parts = id => items[id].parts;
  const columns = parts("SOW-018");
  assert.equal(Object.keys(columns).length, 12);
  for (const [name, required] of Object.entries(columns)) {
    const read = name === "Change the proposed number" ? ["Last element"] : ["ΔX (m)", "ΔY (m)", "ΔZ (m)"];
    for (const label of [...read, "Inspected element", "Stored end number"]) {
      assert.ok(required.includes(label), name + " " + label);
    }
  }
  assert.ok(parts("SOW-005").Tee.includes("Stored branch node"));
  const carried = parts("SOW-025");
  for (const phase of ["Entered on r2", "Offered from r2", "Pressure changed on r3", "Offered from the entered r3"]) {
    assert.ok(carried[phase].includes("Revision"), phase);
  }
  for (const row of ["r3", "r4"]) {
    const stored = carried["Stored on " + row];
    assert.ok(stored.includes("Inspected element"));
    for (const label of carried["Entered on r1"]) {
      if (label !== "Last element" && !label.endsWith(" source")) assert.ok(stored.includes(label), row + " " + label);
    }
  }
  const traces = parts("SOW-026");
  for (const [part, labels] of Object.entries(traces)) {
    if (!part.startsWith("Save ") && !part.startsWith("Reopen ")) {
      assert.deepEqual(labels, ["Inspected element", "Traced field", "Carried into"], part);
    }
    if (part.includes(" · Hot ")) assert.deepEqual(traces[part.replace(" · Hot ", " · Cold ")], labels);
  }
  assert.ok(traces["Material across the expansion joint"] && carried["Across the expansion joint"]);
});

test("renumbering cannot prove another block edit or borrow a neighbouring outcome", () => {
  const { items: coverage } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url)));
  const { steps } = JSON.parse(readFileSync(new URL("./steps/DEL-05-04/renumber.json", import.meta.url)));
  const samples = steps.flatMap(({items, read, expect}) => items.map(item =>
    step("REQ-092", item, "DEL-05-04", typeof read === "string"
      ? observation(read, expect) : observation("Window " + read.list, JSON.stringify(expect)))));
  function missing(rows, item) {
    const result = check(rows, { ...real, coverage });
    const gap = result.unproved.find(row => row.id === "REQ-092")?.missing.find(row => row.item === item);
    return gap?.missingParts ?? (gap ? [gap.reason] : []);
  }
  assert.deepEqual(missing(samples, "SOW-030"), []);
  const outstanding = missing(samples, "SOW-032");
  for (const edit of ["renumber by panel", "renumber by tool", "range by panel"]) {
    const labels = ["Node a", "Node b", "Node c", "Node spare", "Revision"];
    assert.deepEqual(coverage["SOW-030"].parts[edit], labels);
    for (const move of ["undo", "redo"]) {
      assert.deepEqual(coverage["SOW-032"].parts[move+" "+edit], [...labels, "Window layout rows"]);
    }
  }
  for (const edit of ["generate", "repeat joined", "repeat apart", "copy", "mirror", "rotate", "split", "find and change"]) {
    for (const actor of ["panel", "tool"]) {
      for (const move of ["undo", "redo"]) assert.ok(outstanding.includes(move+" "+edit+" by "+actor), edit);
      assert.ok(outstanding.includes("connections after "+edit+" by "+actor), edit);
    }
  }
  for (const sample of samples) {
    const [{ item, part }] = sample.items;
    assert.ok(!missing(samples, item).includes(part), part);
    const others = samples.filter(row => row !== sample);
    assert.ok(missing(others, item).includes(part), part);
    const altered = structuredClone(sample);
    altered.observed[0].value = "wrong";
    assert.ok(missing([...others, altered], item).includes(part), part);
  }
});

test("find results, history, connections and refusals need separate witnesses for each actor and range", () => {
  const { items: coverage } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url)));
  const samples = ["kept", "quantity", "refusal", "refusal-tool"].flatMap(name => {
    const file = "steps/DEL-05-04/find-" + name + ".json";
    const { steps } = JSON.parse(readFileSync(new URL(file, import.meta.url)));
    return steps.filter(s => s.items.length).map(({id, requirements, items, read, expect}) => ({
      ...step("REQ-092", items[0], "DEL-05-04", typeof read === "string"
        ? observation(read, expect) : observation("Window " + read.list, JSON.stringify(expect))),
      file, id, requirements, items, name,
    }));
  });
  const missing = (rows, item) => {
    const gap = check(rows, { ...real, coverage }).unproved.find(r => r.id === "REQ-092").missing.find(g => g.item === item);
    return gap?.missingParts ?? (gap ? [gap.reason] : []);
  };
  assert.deepEqual(missing(samples, "SOW-031"), []);
  assert.deepEqual(missing(samples, "SOW-234"), ["line", "pipe", "support", "valve"]);
  for (const actor of ["panel", "tool"]) {
    for (const [name, edit] of [["kept", "find and change"], ["quantity", "quantity change"]]) {
      const without = samples.filter(row => row.name !== name);
      for (const phase of ["undo", "redo", "connections after"]) {
        const part = phase + " " + edit + " by " + actor;
        assert.ok(!missing(samples, "SOW-032").includes(part));
        assert.ok(missing(without, "SOW-032").includes(part));
      }
    }
    for (const match of ["matching", "absent"]) {
      const part = "refuse " + match + " kept field by " + actor;
      assert.ok(Object.hasOwn(coverage["SOW-031"].parts, part));
      assert.ok(Object.hasOwn(coverage["SOW-234"].parts, part));
    }
  }
  for (const sample of samples) {
    const others = samples.filter(row => row !== sample);
    const altered = structuredClone(sample);
    altered.observed[0].value = "wrong";
    for (const {item, part} of sample.items) {
      assert.ok(!missing(samples, item).includes(part), part);
      assert.ok(missing(others, item).includes(part), part);
      assert.ok(missing([...others, altered], item).includes(part), part);
    }
  }
});

function blockSamples(name) {
  const file = "steps/DEL-05-04/" + name + ".json";
  const { steps } = JSON.parse(readFileSync(new URL(file, import.meta.url)));
  return steps.filter(s => s.items.length).map(({ id, items, requirements, read, expect }) => ({
    ...step("REQ-092", items[0], "DEL-05-04", typeof read === "string"
      ? observation(read, expect) : observation("Window " + read.list, JSON.stringify(expect))),
    file, id, items, requirements,
  }));
}

// Why: The expected edits must be independent of the declarations and of the steps earning credit.
function historyParts(...edits) {
  return edits.flatMap(edit => (edit === "range" ? ["panel"] : ["panel", "tool"]).flatMap(actor =>
    ["undo", "redo", "connections after"].map(phase => phase + " " + edit + " by " + actor)));
}

function layoutParts(...edits) {
  return edits.flatMap(edit => ["panel", "tool"].flatMap(actor =>
    [edit + " by " + actor, "undo " + edit + " by " + actor]));
}

const otherHistory = ["generate", "repeat joined", "repeat apart", "copy", "find and change", "quantity change"];

function exactParts(actual, expected) {
  assert.deepEqual([...actual].sort(), [...expected].sort());
}

test("a missing, extra or substituted history cannot hide behind another edit", () => {
  const { items: coverage } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url)));
  const parts = coverage["SOW-032"].parts;
  const expected = historyParts("renumber", "range", "mirror", "rotate", "split", ...otherHistory);
  exactParts(Object.keys(parts), expected);
  const rows = ["renumber", "component-copy", "rotate-split"].flatMap(blockSamples);
  function outstanding(samples, declarations = parts) {
    const items = {...coverage, "SOW-032": {parts:declarations}};
    const result = check(samples, {...real, coverage:items});
    return result.unproved.find(r => r.id === "REQ-092").missing.find(g => g.item === "SOW-032").missingParts;
  }
  const pending = historyParts(...otherHistory);
  exactParts(outstanding(rows), pending);
  const omitted = "redo repeat joined by tool";
  const extra = "redo unnamed by tool";
  const reduced = {...parts};
  delete reduced[omitted];
  const remaining = pending.filter(part => part !== omitted);
  exactParts(outstanding(rows, reduced), remaining);
  exactParts(outstanding(rows, {...parts, [extra]:parts[omitted]}), [...pending, extra]);
  const renamed = outstanding(rows, {...reduced, [extra]:parts[omitted]});
  assert.throws(() => exactParts(renamed, pending), assert.AssertionError);
  const missing = rows.filter(row => row.id !== "rotate-tool-redone");
  const duplicate = rows.find(row => row.id === "split-tool-redone");
  exactParts(outstanding([...missing, duplicate]), [...pending, "redo rotate by tool"]);
  const borrowed = rows.map(row => ({...row, items:row.items.map(item =>
    item.part === "undo mirror by panel" ? {...item, part:"undo copy by panel"} : item)}));
  const swapped = outstanding(borrowed);
  exactParts(swapped, [...pending.filter(part => part !== "undo copy by panel"), "undo mirror by panel"]);
  assert.throws(() => exactParts(swapped, pending), assert.AssertionError);
});

test("joined mirror owns six history and connection clauses and keeps its shared layout evidence", () => {
  const { items: coverage } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url)));
  const mirror = blockSamples("component-copy");
  const others = blockSamples("renumber");
  function gaps(rows, item) {
    const result = check([...others, ...rows], { ...real, coverage });
    const missing = result.unproved.find(row => row.id === "REQ-092").missing;
    return missing.find(g => g.item === item).missingParts;
  }
  const clauses = [
    ["connections after mirror by panel", "panel-count-layout"],
    ["undo mirror by panel", "panel-undone", "after-panel-undo-layout"],
    ["redo mirror by panel", "panel-restored-history", "panel-restored-count-layout"],
    ["connections after mirror by tool", "engine-count-layout"],
    ["undo mirror by tool", "engine-undone", "after-engine-undo-layout"],
    ["redo mirror by tool", "engine-restored", "redo-count-layout"],
  ];
  const pending = historyParts(...otherHistory, "rotate", "split");
  exactParts(gaps([], "SOW-032"), [...pending, ...historyParts("mirror")]);
  exactParts(gaps(mirror, "SOW-032"), pending);
  const remaining = gaps(mirror, "SOW-029");
  exactParts(remaining, layoutParts("copy", "mirror", "rotate", "split"));
  assert.ok(remaining.every(part => !part.includes("joined mirror")));
  const reopened = rows => gaps(rows, "SOW-032").filter(part => !pending.includes(part));
  for (const [part, ...ids] of clauses) {
    const strip = mirror.map(row => ({ ...row, items: row.items.filter(item => item.part !== part) }));
    assert.deepEqual(reopened(strip), [part]);
    assert.deepEqual(gaps(strip, "SOW-029"), remaining);
    for (const id of ids) {
      const row = mirror.find(s => s.id === id);
      assert.ok(row.items.some(item => item.item === "SOW-032" && item.part === part));
      const omitted = mirror.filter(s => s !== row);
      const altered = structuredClone(row);
      altered.observed[0].value = "wrong";
      for (const trial of [omitted, [...omitted, altered]]) {
        assert.deepEqual(reopened(trial), [part]);
        const shared = row.items.filter(item => item.item === "SOW-029").map(item => item.part);
        assert.deepEqual(gaps(trial, "SOW-029").filter(name => !remaining.includes(name)), shared);
      }
    }
  }
});

test("rotation and split each need their own connected layout, undo and redo from each actor", () => {
  const { items: coverage } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url)));
  const samples = blockSamples("rotate-split");
  const neighbours = [...blockSamples("renumber"), ...blockSamples("component-copy")];
  function gaps(rows, item) {
    const result = check([...neighbours, ...rows], { ...real, coverage });
    return result.unproved.find(row => row.id === "REQ-092").missing.find(g => g.item === item).missingParts;
  }
  const outstanding = historyParts(...otherHistory);
  const layout = layoutParts("copy", "mirror");
  exactParts(gaps(samples, "SOW-032"), outstanding);
  exactParts(gaps(samples, "SOW-029"), layout);
  for (const edit of ["rotate", "split"]) {
    for (const actor of ["panel", "tool"]) {
      const name = edit + " by " + actor;
      const prefix = edit + "-" + actor + "-";
      const clauses = [
        ["SOW-029", name, "layout", "node"],
        ["SOW-029", "undo " + name, "undo", "restored"],
        ["SOW-032", "connections after " + name, "layout"],
        ["SOW-032", "undo " + name, "undo", "restored"],
        ["SOW-032", "redo " + name, "redo", "redone"],
      ];
      for (const [item, part, ...ids] of clauses) {
        const witnesses = samples.filter(s => s.items.some(i => i.item === item && i.part === part));
        assert.deepEqual(witnesses.map(s => s.id), ids.map(id => prefix + id));
        const without = samples.map(s => ({ ...s, items: s.items.filter(i => i.item !== item || i.part !== part) }));
        assert.ok(gaps(without, item).includes(part), part);
      }
    }
  }
  for (const sample of samples) {
    const others = samples.filter(row => row !== sample);
    const altered = structuredClone(sample);
    altered.observed[0].value = "wrong";
    for (const trial of [others, [...others, altered]]) {
      for (const [item, pending] of [["SOW-029", layout], ["SOW-032", outstanding]]) {
        const reopened = gaps(trial, item).filter(name => !pending.includes(name));
        assert.deepEqual(reopened, sample.items.filter(i => i.item === item).map(i => i.part), sample.id);
      }
    }
  }
});
