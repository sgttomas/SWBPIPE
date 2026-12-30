import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { deliverables, ledger, registers, report, requirements } from "./report.mjs";
import { discover, falsify, judgeRead } from "./run.mjs";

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

// Why: The window examples exercise only part of each commitment.
for (const [req, item, readings] of [
  ["REQ-002", "SOW-012", [
    ["records-and-notes", ["person-X"], "person", "X source note", "Sample east datum"],
    ["records-and-notes", ["person-Y"], "person", "Y source note", "Sample north datum"],
    ["records-and-notes", ["person-Z"], "person", "Z origin", "Entered · person"],
    ["records-and-notes", ["assistant-X", "saved-datum"], "assistant", "X source note", "Reference point A"],
    ["records-and-notes", ["assistant-Y", "saved-datum-y"], "assistant", "Y source note", "Reference point B"],
    ["records-and-notes", ["assistant-Z"], "assistant", "Z origin", "Entered · person"],
  ]],
  ["REQ-003", "SOW-014", [
    ["loads-direct", ["blank-target"], "blank", "Target node", "Choose…"],
    ["loads-direct", ["blank-magnitude"], "blank", "Magnitude", ""],
    ["loads-direct", ["missing-target"], "missing target", "Revision", "5"],
    ["loads-direct", ["missing-magnitude"], "missing magnitude", "Revision", "5"],
    ["loads-direct", ["reopened-target"], "reopened", "Target node", "Choose…"],
    ["loads-direct", ["reopened-magnitude"], "reopened", "Magnitude", ""],
    ["settings", ["observe-7"], "offered", "Offered default", "5 mm"],
    ["settings", ["observe-8"], "offered", "study · Near node distance", "Not entered"],
    ["settings", ["observe-10"], "chosen", "study · Near node distance", "5 mm"],
    ["settings", ["observe-12"], "undone", "study · Near node distance", "Not entered"],
    ["settings", ["observe-14"], "redone", "study · Near node distance", "5 mm"],
  ]],
  ["REQ-007", "SOW-022", [
    ["records-and-notes", ["original-name"], "person undo", "Name", "Bypass"],
    ["records-and-notes", ["new-name"], "person redo", "Name", "Sample return"],
    ["records-and-notes", ["prior-name"], "assistant undo", "Name", "Sample return"],
    ["records-and-notes", ["tool-title"], "assistant redo", "Name", "Sample branch"],
  ]],
  ["REQ-071", "SOW-147", [
    ["records-and-notes", ["mark", "proposal-mark"], "pending", "Name review", "Pending"],
    ["records-and-notes", ["cleared"], "personal change", "Name origin", "Entered · person"],
    ["records-and-notes", ["undo-change-mark", "proposal-restored", "saved-pending"], "restored", "Name review",
      "Pending"],
    ["records-and-notes", ["decision", "saved-confirmation"], "personal confirmation", "Name review",
      "Confirmed by person"],
    ["records-and-notes", ["kept-origin", "saved-origin"], "personal confirmation", "Name origin",
      "Proposed · assistant · Review tag · Confirmed by person"],
  ]],
]) {
  test(`${item} stays open with only the original DEL-10-08 readings`, () => {
    const { items } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
    const plans = discover(fileURLToPath(new URL("./steps", import.meta.url)));
    const parts = {};
    const groups = readings.map(([scenario, ids, part, label, value]) => {
      const file = `steps/DEL-10-08/${scenario}.json`;
      const plan = plans.find(row => row.file === file);
      assert.equal(plan?.target, "product", file);
      (parts[part] ??= []).push(label);
      const witnesses = ids.map(id => {
        const reading = plan.steps.find(row => row.id === id);
        assert.ok(reading?.requirements.includes(req), id);
        assert.ok(reading.items.some(ref => ref.item === item && ref.part === part), id);
        const judged = judgeRead(reading, { observed: [{ label, value }] }, undefined, []);
        assert.ok(judged.passed, id);
        return { ...reading, file, piece: plan.piece, status: "passed", ...judged };
      });
      return { part, witnesses };
    });
    const samples = groups.flatMap(group => group.witnesses);
    const gap = (steps, coverage, requirement = req) => {
      const result = report({ ...real, coverage, results: { ...results(steps), window: "product" } });
      assert.deepEqual(result.coverageProblems, []);
      return result.unproved.find(row => row.id === requirement)?.missing.find(row => row.item === item);
    };

    // Why: Isolate each witness so another reading of the same field cannot conceal a failed comparison.
    const examples = { [item]: { parts } };
    assert.equal(gap(samples, examples), undefined);
    for (const { part, witnesses } of groups) {
      const missing = { item, reason: "missing clauses", missingParts: [part] };
      const rest = samples.filter(row => !witnesses.includes(row));
      assert.deepEqual(gap(rest, examples), missing, part);
      for (const sample of witnesses) {
        assert.equal(gap([...rest, sample], examples), undefined, sample.id);
        const [reading] = sample.observed;
        for (const changed of [{ falsified: "passed" }, { value: falsify(reading.value) }]) {
          const invalid = { ...sample, observed: [{ ...reading, ...changed }] };
          assert.deepEqual(gap([...rest, invalid], examples), missing, sample.id);
        }
        if (witnesses.length > 1) {
          assert.equal(gap(samples.filter(row => row !== sample), examples), undefined, sample.id);
        }
      }
    }
    for (const requirement of realRows.find(row => row.item === item).requirements) {
      assert.ok(gap(samples, items, requirement), `${requirement} credited ${item} for partial evidence`);
    }
  });
}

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

test("operating conditions need both stored assignments and all three links on each case", () => {
  const { items } = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url), "utf8"));
  const { steps } = JSON.parse(readFileSync(new URL("./steps/DEL-10-05/operating-conditions.json", import.meta.url), "utf8"));
  const samples = steps.filter(s => s.requirements.includes("REQ-012")).map(s => ({
    ...s, piece:"DEL-10-05", status:"passed", falsified:"failed", observed:[observation(s.read, s.expect)],
  }));
  const missing = rows => report({...real, coverage:items, results:{...results(rows), window:"product"}})
    .unproved.find(r => r.id === "REQ-012")?.missing.find(gap => gap.item === "SOW-057");
  const stored = samples.filter(s => s.scroll && s.read.includes(" · "));
  assert.equal(stored.length, 18);
  assert.equal(missing(stored), undefined);
  assert.ok(missing(samples.filter(s => s.enter || s.select)));
  for (const reading of stored) {
    const [{part}] = reading.items;
    const rest = samples.filter(s => s !== reading);
    const gap = {item:"SOW-057", reason:"missing clauses", missingParts:[part]};
    assert.deepEqual(missing(rest), gap, reading.id);
    const field = reading.read.split(" · ")[1];
    const other = stored.find(s => s.items[0].part !== part && s.read.split(" · ")[1] === field);
    assert.ok(other, reading.id);
    assert.deepEqual(missing([...rest, {...reading, observed:other.observed}]), gap, reading.id);
    if (field === "Element") assert.equal(other.expect, reading.expect);
    else {
      assert.notEqual(other.expect, reading.expect);
      const wrong = {...reading.observed[0], value:other.expect};
      assert.deepEqual(missing([...rest, {...reading, observed:[wrong]}]), gap, reading.id);
    }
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

function projectCoverage(item, req) {
  const coverage = JSON.parse(readFileSync(new URL("./coverage.json", import.meta.url))).items;
  const evidence = file => {
    const {steps} = JSON.parse(readFileSync(new URL("./steps/" + file, import.meta.url)));
    return steps.filter(s => s.requirements?.includes(req)).flatMap(s =>
      s.items.filter(clause => clause.item === item).map(clause => {
        const label = typeof s.read === "string" ? s.read : "Window " + s.read.list;
        const value = typeof s.expect === "string" ? s.expect : JSON.stringify(s.expect);
        return {...step(req, clause, file.split("/")[0], observation(label, value)), id:s.id, file};
      }));
  };
  const gap = rows => report({...real, coverage, results:{...results(rows), window:"product"}})
    .unproved.find(r => r.id === req)?.missing.find(g => g.item === item);
  return { evidence, gap, coverage };
}

function requireProjectObservations(all, declaredParts, gap) {
  assert.equal(gap(all), undefined);
  const population = {};
  for (const s of all) {
    const part = s.items[0].part;
    const label = s.observed[0].label;
    (population[part] ??= new Set()).add(label);
  }
  const declared = Object.fromEntries(Object.entries(declaredParts).map(([k,v]) => [k,new Set(v)]));
  assert.deepEqual(declared, population);
  for (const [part, labels] of Object.entries(population)) {
    for (const label of labels) {
      const failed = all.map(s => s.items[0].part === part && s.observed[0].label === label
        ? {...s, observed:[{...s.observed[0], falsified:"passed"}]} : s);
      assert.deepEqual(gap(failed)?.missingParts, [part], part + " / " + label);
    }
  }
  return population;
}

test("the chosen file needs every model-file and project clause, including reopened contents", () => {
  const { evidence, gap, coverage } = projectCoverage("SOW-163", "REQ-080");
  const model = evidence("DEL-06-04/properties.json");
  const project = evidence("DEL-06-01/project-history.json");
  const all = [...model, ...project];
  const parts = rows => new Set(rows.map(s => s.items[0].part));
  assert.equal(parts(model).size, 27);
  assert.equal(parts(project).size, 3);
  assert.equal(parts(all).size, 30);
  assert.equal(gap(all), undefined);
  assert.deepEqual(new Set(gap(project).missingParts), parts(model));
  assert.deepEqual(new Set(gap(model).missingParts), parts(project));
  assert.deepEqual(new Set(gap([...project, ...model.map(s => ({...s,status:"failed"}))]).missingParts), parts(model));
  const population = requireProjectObservations(all, coverage["SOW-163"].parts, gap);
  assert.ok(population["Reopen the chosen file"].has("Window layout rows"));
  assert.ok(population["Open after restart"].has("Window drawing symbols"));
});

test("history needs both unfiltered pages, solved names and positions, and the unchanged drawing", () => {
  const { evidence, gap, coverage } = projectCoverage("SOW-103", "REQ-035");
  const rows = evidence("DEL-06-01/project-history.json");
  const population = requireProjectObservations(rows, coverage["SOW-103"].parts, gap);
  for (const side of ["first","second"]) {
    assert.ok(population["Unfiltered " + side + " solve"].has("Recorded rows"));
    const start = rows.findIndex(s => s.id === side + "-unfiltered");
    const search = rows.findIndex(s => s.id === (side === "first" ? "reaction" : "tip"));
    assert.ok(start >= 0 && start < search);
  }
  assert.ok(population["Person’s solve"].has("Solved position"));
  assert.ok(population["Person’s solve"].has("Solved state name"));
  assert.ok(population["Assistant’s solve"].has("Solved state name"));
  assert.ok(population["Open model after inspection"].has("Window drawing symbols"));
});
