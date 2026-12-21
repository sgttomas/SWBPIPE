import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = path => JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8"));
const {setup, steps} = read("./steps/DEL-07-01/case-reactions.json");
const parts = read("./coverage.json").items["SOW-052"]?.parts;
const axes = ["X", "Y", "Z"];
const cases = ["east", "west"];

function evidence(part) {
  const rows = steps.filter(step => step.requirements.includes("REQ-011") &&
    step.items.some(ref => ref.item === "SOW-052" && ref.part === part));
  assert.ok(parts?.[part]?.length, part);
  assert.deepEqual(rows.map(row => row.read), parts[part], part);
  return Object.fromEntries(rows.map(row => [row.read, row]));
}

function entry(fields, label) {
  const row = fields[label];
  const input = row.enter ?? row.select;
  assert.deepEqual(input, {label, text:row.expect});
  return input.text;
}

function action(id, kind) {
  const rows = evidence(id + " " + kind.toLowerCase());
  assert.equal(entry(rows, "Load case"), id);
  assert.equal(entry(rows, "Target node"), "b");
  assert.equal(entry(rows, "Action"), kind);
  assert.equal(entry(rows, "Axes"), "Model");
  const commit = rows["Case " + id];
  assert.equal(commit.click, "Add point load");
  assert.ok(steps.indexOf(commit) < steps.findIndex(step => step.solve));
  const unit = kind === "Force" ? "N" : "N*m";
  const vector = axes.map(axis => {
    const scale = {[unit]:1, ["k" + unit]:1000}[entry(rows, axis + " unit")];
    const value = scale * Number(entry(rows, axis));
    assert.ok(Number.isFinite(value) && value !== 0);
    return value;
  });
  return {load:entry(rows, "Load ID"), commit, vector};
}

test("both named cases hold their own force and couple before one solve", () => {
  assert.deepEqual(setup, read("./steps/DEL-10-10/cantilever.json").setup);
  const commits = steps.filter(step => ["Define case", "Add point load"].includes(step.click));
  assert.deepEqual(commits.map(step => step.read), [
    "Case east", "Case west", "Case west", "Case east", "Case west", "Case east",
  ]);
  const names = new Set();
  for (const id of cases) {
    const fields = evidence(id + " case");
    assert.equal(entry(fields, "Case ID"), id);
    names.add(entry(fields, "Category"));
    assert.equal(entry(fields, "Initial loads"), "Start empty");
    assert.equal(entry(fields, "Pressure regions"), "No pressure regions");
    assert.equal(fields["Case " + id].click, "Define case");
    assert.equal(fields["Case " + id].expect, "No loads");
    const force = action(id, "Force");
    const couple = action(id, "Moment");
    const [first, second] = id === "east" ? [force, couple] : [couple, force];
    assert.ok(steps.indexOf(first.commit) < steps.indexOf(second.commit));
    assert.equal(first.commit.expect, first.load);
    assert.equal(second.commit.expect, first.load + ", " + second.load);
  }
  assert.equal(names.size, 2);
  const solve = evidence("one solve");
  assert.equal(solve.Revision.expect, "8");
  assert.deepEqual(steps.filter(row => row.click === "Solve"), [solve.Preview]);
  assert.ok(solve.Preview.solve);
  assert.equal(solve["Table status"].expect, "Current revision");
  assert.equal(solve["Result family"].select.text, "Support loads");
});

test("the twelve signed readings balance the loads of their own case at the anchor", () => {
  const support = read("../../crates/operations/declarations/create_support.json");
  const supports = setup.filter(row => row.operation === support.name);
  assert.equal(supports.length, 1);
  assert.equal(supports[0].arguments.target, "fixed");
  assert.equal(supports[0].arguments.values.node, "a");
  assert.equal(supports[0].arguments.values.family, "anchor");
  const node = read("../../crates/operations/declarations/create_node.json");
  const nodes = setup.filter(row => row.operation === node.name).map(row => row.arguments);
  assert.deepEqual(nodes.map(node => node.target), ["a", "b"]);
  for (const [i, node] of nodes.entries()) {
    for (const axis of ["x", "y", "z"]) {
      assert.deepEqual(node.values[axis], {value:axis === "x" ? 2 * i : 0, unit:"m"});
    }
  }
  const magnitudes = new Set();
  for (const id of cases) {
    const [fx, fy, fz] = action(id, "Force").vector;
    const [tx, ty, tz] = action(id, "Moment").vector;
    // Why: The support acts on the pipe, so its couple cancels T + (b - a) × F.
    const balance = {Fx:-fx, Fy:-fy, Fz:-fz, Mx:-tx, My:2 * fz - ty, Mz:-2 * fy - tz};
    for (const [component, value] of Object.entries(balance)) {
      const query = id + " " + component;
      const rows = evidence(query);
      const find = rows["Result rows"];
      assert.deepEqual(find.enter, {label:"Search results", text:query});
      assert.ok(steps.indexOf(find) > steps.findIndex(step => step.solve));
      assert.equal(find.expect, "1–1 of 1");
      assert.equal(rows.Quantity.expect, "Support reaction component");
      assert.equal(rows.Entity.expect, "fixed");
      assert.equal(rows.Case.expect, "load_case:" + id);
      assert.equal(rows.Frame.expect, "global");
      assert.equal(rows.Component.expect, component);
      const unit = component.startsWith("F") ? "N" : "N*m";
      assert.equal(rows["Shown value"].expect, value.toPrecision(6) + " " + unit);
      magnitudes.add(Math.abs(value) + " " + unit);
    }
  }
  assert.equal(magnitudes.size, 12);
});
