import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { deliverables, ledger, registers, report, requirements } from "./report.mjs";

const window = "purpose-built";
const empty = { window, unproved: [], missingAssignments: [] };
const results = steps => ({
  schema: "swbpipe-real-window-results/v1", window, head: "a".repeat(40), invocation: "beef", steps,
});
const observation = (label, value) => ({ label, value, expected: value });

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
const check = (steps, options = {}) => report({ ...fixture, window, results: results(steps), ...options });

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
  assert.deepEqual(report({ ...fixture, results: product }), { ...empty, window: "product" });
});

test("OUT items and absent links leave a requirement with no assigned items", () => {
  const expected = { ...empty, unproved: [{ ...count, reason: "no assigned items", missing: [] }] };
  assert.deepEqual(check([witness], { ledger: header }), expected);
  assert.deepEqual(check([witness], { ledger: header + "SOW-001,OUT,REQ-001," }), expected);
});

test("empty and partly unknown assignments stay visible despite witnesses", () => {
  const rows = header + "SOW-001,IN,REQ-001,\nSOW-002,IN,REQ-001,DEL-01-04;DEL-99-99\n";
  const absent = { item: "SOW-001", reason: "missing assignment" };
  const unknown = { item: "SOW-002", reason: "unknown assignment" };
  assert.deepEqual(check([witness, step(count.id, "SOW-002")], { ledger: rows }), {
    window, unproved: [{ ...count, missing: [absent, unknown] }],
    missingAssignments: [{ ...absent, unknown: [] }, { ...unknown, unknown: ["DEL-99-99"] }],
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
    clauses: { "SOW-001": ["first", "second"] },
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
const real = { prd: requirements(prd), ledger: ledger(scope), deliverables: deliverables(registry) };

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
  const clauses = { [item]: parts };
  const steps = parts.map(part => step(id, { item, part }, "DEL-03-08",
    observation(part, part.includes("place") ? "3 at 2" : "1")));
  assert.deepEqual(check([...others, ...steps], { ...real, clauses }), empty);
  assert.deepEqual(check([...links, ...steps], real), gap({ reason: "no declared clauses" }));
  for (const missingParts of [parts.slice(3), ...parts.map(part => [part])]) {
    const present = steps.filter(s => !missingParts.includes(s.items[0].part));
    assert.deepEqual(check([...others, ...present], { ...real, clauses }),
      gap({ reason: "missing clauses", missingParts }));
  }
});

test("combination entry cannot replace formation, and section and signed result fail separately", () => {
  const { id, name } = unproved.find(req => req.id === "REQ-018");
  const others = links.filter(s => !["SOW-069", "SOW-070"].includes(s.items[0]));
  const section = step(id, "SOW-069", "DEL-04-01", observation("Position, section, factors", "2, reduced, 2 and 1"));
  const combined = step(id, "SOW-070", "DEL-03-08", observation("Signed sum at 2, reduced", "2 × -3 + 1 × 2 = -4"));
  const gaps = (items, reason) => ({
    ...empty, unproved: [{ id, name, missing: items.map(item => ({ item, reason })) }],
  });
  assert.deepEqual(check(others, real), gaps(["SOW-069", "SOW-070"], "no step"));
  assert.deepEqual(check([...others, section, combined], real), empty);
  for (const [bad, good] of [[section, combined], [combined, section]]) {
    const changed = { ...bad, observed: [{ ...bad.observed[0], value: "wrong" }] };
    assert.deepEqual(check([...others, changed, good], real), gaps(bad.items, "observation mismatch"));
  }
});

function cli(input, ...args) {
  const script = fileURLToPath(new URL("./report.mjs", import.meta.url));
  return spawnSync(process.execPath, [script, ...args], { input, encoding: "utf8" });
}

test("CLI defaults to product and succeeds only for a complete report in the selected window", () => {
  const input = JSON.stringify(results(links));
  const product = cli(input, "--results", "-");
  assert.equal(product.status, 1, product.stderr);
  assert.deepEqual(JSON.parse(product.stdout), { ...empty, window: "product", unproved });
  const synthetic = cli(input, "--results", "-", "--window", window);
  assert.equal(synthetic.status, 0, synthetic.stderr);
  assert.deepEqual(JSON.parse(synthetic.stdout), empty);
});

test("CLI rejects absent, malformed and structurally invalid results without disclosing input", () => {
  const absent = cli("", "--results", "absent-coverage-input.json");
  assert.equal(absent.status, 2);
  assert.equal(absent.stdout, "");
  assert.equal(absent.stderr, "Cannot read coverage report inputs.\n");
  for (const input of ["{", "{}", JSON.stringify(results([{}])), JSON.stringify({ ...results([]), head: "bad" })]) {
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
