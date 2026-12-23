import assert from "node:assert/strict";
import { test } from "node:test";

const layout = ["SOW-019", "SOW-020"];
const results = ["SOW-109"];
const requirements = new Map([["REQ-006", layout], ["REQ-041", results]]);

const label = ({read}) => read.list ? "Window " + read.list : read;

function links({ file, target, steps }) {
  assert.equal(target, "product", file);
  assert.ok(steps.some(step => step.requirements?.length), file);
  for (const step of steps) {
    if (step.restart) continue;
    const items = step.items.map(item => item.item ?? item);
    for (const req of step.requirements) {
      assert.ok(items.some(item => requirements.get(req)?.includes(item)), file + " " + step.id + " " + req);
    }
    for (const item of items) {
      assert.ok(step.requirements.some(req => requirements.get(req)?.includes(item)), file + " " + step.id + " " + item);
    }
  }
}

export function checkDrawingPlans(plans, coverage, ledger) {
  const names = ["cantilever", "drawing", "five-spans", "offset", "reactions", "spatial"];
  assert.deepEqual(plans.map(plan => plan.file), names.map(name => "steps/DEL-10-03/" + name + ".json"));
  for (const [req, items] of requirements) {
    for (const item of items) {
      assert.ok(ledger.some(entry => entry.item === item && entry.requirements.includes(req)), item);
    }
  }
  const seen = new Map();
  for (const plan of plans) {
    links(plan);
    for (const row of plan.steps) {
      for (const {item, part} of row.items ?? []) {
        if (!part) continue;
        const key = item + "/" + part;
        assert.ok(coverage[item].parts[part], "Undeclared " + key);
        if (!seen.has(key)) seen.set(key, new Set());
        seen.get(key).add(label(row));
      }
    }
  }
  const requirePart = (item, part) => {
    assert.deepEqual(seen.get(item + "/" + part), new Set(coverage[item].parts[part]), part);
  };
  for (const item of layout) {
    for (const part of Object.keys(coverage[item].parts)) requirePart(item, part);
  }
  const cases = ["bend input", "bend stations", "gap state", "signed cantilever", "reopened cantilever", "signed range", "case changes",
    "five spans first", "five spans other", "five spans again", "maximum moment for back"];
  for (const quantity of ["rotation", "force", "moment", "stress"]) cases.push("maximum " + quantity + " for out");
  for (const id of ["out", "back"]) {
    for (const key of ["clamp", "slide", "hold"]) cases.push("reactions " + id + " " + key);
  }
  for (const part of cases) requirePart("SOW-109", part);
  const steps = name => plans.find(p => p.file === "steps/DEL-10-03/" + name + ".json").steps;
  const parts = coverage["SOW-019"].parts;
  membersAtNodes(steps("drawing"), parts);
  supportsAtNodes(steps("drawing"), parts);
  offsets(steps("offset"), coverage["SOW-020"].parts);
  for (const name of ["cantilever", "five-spans", "reactions", "spatial"]) {
    assert.ok(steps(name).some(step => step.requirements?.includes("REQ-041")), name);
  }
  const inspections = plans.find(p => p.file.endsWith("/drawing.json")).inspections;
  assert.deepEqual(Object.keys(inspections).sort(), ["extension","guide","label","length","load","overlays","stiffness","symbols"]);
  for (const [name, rows] of Object.entries(inspections)) {
    const count = ["extension","symbols","overlays"].includes(name) ? 0 : 1;
    assert.equal(rows.filter(s => s.solve).length, count, name);
  }
}

const members = [
  ["Pipe from the existing run", "Straight pipe"], ["Bend"], ["Tee"], ["Branch"], ["Reducer"],
  ["Valve"], ["Flange"], ["Expansion joint"], ["Rigid element"], ["Pipe from a new point", "Straight pipe"],
  ["Pipe along +X", "Straight pipe"], ["Pipe along -Y", "Straight pipe"], ["Pipe along +Z", "Straight pipe"],
];
const supports = ["Anchor", "Guide", "Line stop", "Rest with lift-off", "Gap", "Friction support",
  "Linear spring", "Variable spring", "Constant-effort hanger", "Snubber"];

function proof(steps, parts, part, required) {
  const matched = steps.filter(step => step.requirements.includes("REQ-006") &&
    step.items.some(item => item.item === "SOW-019" && item.part === part));
  assert.deepEqual(parts[part]?.toSorted(), required.toSorted(), part);
  assert.deepEqual(matched.map(label).sort(), required.toSorted(), part);
  return Object.fromEntries(matched.map(step => [label(step), step]));
}

function membersAtNodes(steps, parts) {
  assert.deepEqual(Object.keys(parts).sort(), [...members.map(([part]) => part), ...supports, "Drawn node positions"].sort());
  for (const [index, [part, kind = part]] of members.entries()) {
    const n = index + 1;
    const start = n === 1 ? "origin" : n === 10 ? "fresh" : "n" + index;
    const row = proof(steps, parts, part, ["Draw kind", "Draw Element ID", "Draw End ID", "Draw End X", "Draw End Y",
      "Draw End Z", "Draw End unit", "Elements", "Drawing revision", "Window drawing symbols", "Inspected element", "Row kind",
      "Start node", "End node", ...(n === 10 ? ["Draw Start ID", "Draw Start X", "Draw Start Y",
        "Draw Start Z", "Draw Start unit"] : ["Draw Start node"])]);
    assert.equal(row["Draw kind"].expect, kind === "Straight pipe" ? "Pipe" : kind === "Rigid element" ? "Rigid" : kind);
    assert.equal(row["Draw Element ID"].enter.text, "run-" + n);
    if (n === 1) assert.equal(row["Draw Start node"].click, "Select node origin in drawing");
    else if (n === 10) assert.equal(row["Draw Start ID"].enter.text, start);
    else assert.equal(row["Draw Start node"].select.text, start);
    assert.equal(row["Draw End ID"].enter.text, "n" + n);
    assert.equal(row.Elements.click, "Draw element");
    assert.equal(row.Elements.expect, String(n + 1));
    assert.equal(row["Window drawing symbols"].id, "run-" + n + "-symbols");
    assert.equal(row["Drawing revision"].expect, String(3 * n));
    assert.equal(row["Inspected element"].click, "Inspect run-" + n);
    assert.equal(row["Inspected element"].expect, "run-" + n);
    assert.equal(row["Row kind"].expect, kind);
    assert.equal(row["Start node"].expect, start);
    assert.equal(row["End node"].expect, "n" + n);
  }
}

function supportsAtNodes(steps, parts) {
  const shown = n => n ? "support-" + n + " · " + supports[n - 1] : "—";
  const tools = ["Anchor", "Guide", "Line stop", "Rest", "Gap", "Friction", "Linear spring",
    "Variable spring hanger", "Constant effort support", "Snubber"];
  for (const [index, kind] of supports.entries()) {
    const n = index + 1;
    const row = proof(steps, parts, kind, ["Draw kind", "Draw Support ID", "Draw Start node", "Supports",
      "Drawing revision", "Window drawing symbols", "Inspected element", "End node", "Supports at start", "Supports at end"]);
    assert.equal(row["Window drawing symbols"].id, "support-" + n + "-symbols");
    assert.equal(row["Draw kind"].select.text, tools[index]);
    assert.equal(row["Draw Support ID"].enter.text, "support-" + n);
    assert.equal(row["Draw Start node"].select.text, "n" + n);
    assert.equal(row.Supports.click, "Place support");
    assert.equal(row.Supports.expect, String(n));
    assert.equal(row["Drawing revision"].expect, String(3 * (members.length + n)));
    assert.equal(row["Inspected element"].click, "Inspect run-" + n);
    assert.equal(row["End node"].expect, "n" + n);
    assert.equal(row["Supports at end"].expect, shown(n));
    assert.equal(row["Supports at start"].expect, shown(n === 10 ? 0 : index));
  }
}

function offsets(rows, declared) {
  const points = [[0, 0, 0]];
  const step = id => rows.find(row => row.id === id);
  let revision = 2;

  function check(id, part) {
    const index = rows.indexOf(step(id));
    assert.ok(index >= 0);
    const table = [], scene = [];
    for (const [n, xyz] of points.entries()) {
      const node = n ? "n" + n : "origin";
      scene.push([node, ...xyz.map(String)]);
      if (n) table.push(["p" + n, "Straight pipe", n === 1 ? "origin" : "n" + (n - 1), node, "",
        ...xyz.map((value, i) => String(value - points[n - 1][i]))]);
    }
    const expected = [table, [["revision", String(++revision)], ...scene.sort()]];
    for (const [i, list] of ["layout rows", "drawing nodes"].entries()) {
      const reading = rows[index + i + 1];
      assert.deepEqual(reading.read, { list });
      assert.deepEqual(reading.expect, expected[i]);
      assert.deepEqual(reading.items, [{ item: "SOW-020", part }]);
      assert.deepEqual(reading.requirements, ["REQ-006"]);
      assert.deepEqual(Object.keys(reading).sort(), ["expect", "id", "items", "read", "requirements"]);
    }
    const labels = rows.filter(row => row.items.some(item => item.item === "SOW-020" && item.part === part))
      .map(row => row.read.list ? "Window " + row.read.list : row.read);
    assert.deepEqual(declared[part].toSorted(), labels.sort());
  }

  for (let n = 1; n <= 6; n++) {
    const key = "offset-pipe-" + n;
    assert.equal(step(key + "-commit").click, "Draw element");
    assert.equal(step(key + "-unit").select.text, "m");
    points.push(["x", "y", "z"].map(axis => Number(step(key + "-" + axis).enter.text)));
    check(key + "-commit", "Draw pipe " + n);
    if (n !== 4) continue;
    assert.equal(step("offset-inspect").click, "Inspect p2");
    assert.equal(step("offset-unit").select.text, "mm");
    const original = points[2][1], changed = Number(step("offset-y").enter.text) / 1000;
    assert.deepEqual([original, changed], [3, -1.5]);
    for (const [id, action, part, y] of [
      ["offset-apply", "Apply offset", "Change the second offset", changed],
      ["offset-undo", "Undo", "Undo the offset", original],
      ["offset-redo", "Redo", "Redo the offset", changed],
    ]) {
      assert.equal(step(id).click, action);
      for (const position of points.slice(2)) position[1] = y;
      check(id, part);
    }
  }
  assert.equal(revision, 11);
}

if (import.meta.main) test("a geometry change cannot claim a result or an unrelated item", () => {
  const row = {id:"entry", requirements:["REQ-006"], items:[{item:"SOW-019", part:"Bend"}]};
  const plan = steps => ({file:"trial", target:"product", steps});
  links(plan([row, {restart:"quit"}, {id:"menu", requirements:[], items:[]}]));
  assert.throws(() => links(plan([])), /trial/);
  for (const change of [
    {items:["SOW-109"]}, {items:["SOW-019", "SOW-018"]}, {items:[]}, {requirements:["REQ-041"]},
  ]) assert.throws(() => links(plan([{...row,...change}])), /trial entry/);
});
