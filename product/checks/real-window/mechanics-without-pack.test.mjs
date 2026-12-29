import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { registers, report } from "./report.mjs";
import { judgeRead } from "./run.mjs";

const read = path => JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8"));
const file = read("./steps/DEL-08-01/mechanics-without-pack.json");
const { steps, setup } = file;
const { items } = read("./coverage.json");
const requirement = "REQ-051";
const piece = "DEL-08-01";
const inputs = { ...registers(), prd: [{ id: requirement }] };

test("one personal solve and one reading between two native reads of the empty working pack", () => {
  assert.equal(file.window, "product");
  assert.ok(!("supplied" in file));
  const setting = read("../../crates/operations/declarations/set_model_setting.json");
  assert.equal(setting.effect.action, "setting");
  const create = ({name, effect}, kind) => {
    assert.equal(effect.action, "create");
    assert.equal(effect.record.default ?? effect.record, kind);
    return name;
  };
  const node = create(read("../../crates/operations/declarations/create_node.json"), "node");
  assert.deepEqual(setup.map(x => [x.id, x.operation, x.arguments.target]), [
    ["up", setting.name, "project"],
    ["pressure", setting.name, "project"],
    ["shear", setting.name, "project"],
    ["material", create(read("../../crates/operations/declarations/create_material.json"), "material"), "material"],
    ["section", create(read("../../crates/operations/declarations/create_section.json"), "section"), "section"],
    ["a", node, "a"],
    ["b", node, "b"],
    ["element", create(read("../../crates/operations/declarations/connect_pipe_run.json"), "pipe"), "span"],
    ["support", create(read("../../crates/operations/declarations/create_support.json"), "support"), "fixed"],
    ["case", create(read("../../crates/operations/declarations/create_load_case.json"), "case"), "transverse"],
    ["load", create(read("../../crates/operations/declarations/create_primitive_load.json"), "point_load"), "pull"],
  ]);
  assert.deepEqual(setup.slice(0, 3).map(x => Object.keys(x.arguments.values)), [
    ["up"], ["pressure_treatment"], ["shear_model"],
  ]);
  assert.ok(!Object.hasOwn(setup.at(-1).arguments, "record"));
  assert.ok(steps.every(x => !x.choose && !x.restart && !x.holdOutcome && !x.select));
  assert.deepEqual(steps.filter(x => x.click).map(x => x.click), [
    "Solve", "Panels", "Results", "Panels", "Stress and ratio table",
  ]);
  assert.deepEqual(steps.filter(x => x.enter).map(x => x.enter), [{label:"Search results",text:"result:disp:b:uy"}]);
  const actions = steps.filter(x => x.call || x.solve);
  assert.deepEqual(actions.map(x => x.call?.tool ?? x.click), ["read_pack", "Solve", "prepare_result_table", "read_pack"]);
  const [before, solve, result, after] = actions;
  assert.ok(solve.solve && solve.read === "Preview" && solve.expect === "Current revision");
  for (const row of [before, result, after]) {
    assert.equal(row.call.via, "engine");
    assert.equal(row.toolCheck.effect, "read");
    assert.deepEqual(row.call.arguments.expected, {model:2});
  }
  for (const row of [before, after]) {
    assert.deepEqual(row.call.arguments.arguments, {});
    assert.deepEqual(row.toolCheck.fields, {revision:1, "document.content":null, "document.text":null});
  }
  assert.equal(result.call.arguments.arguments.solve, "@last");
  assert.equal(result.call.arguments.arguments.revision, 2);
  assert.equal(result.read, "Shown value");
  assert.equal(steps.at(-1).click, "Stress and ratio table");
  assert.ok(steps.indexOf(after) < steps.length - 1);
  assert.ok(steps.indexOf(solve) < steps.findIndex(x => x.enter) && steps.findIndex(x => x.enter) < steps.indexOf(result));
});

test("the independently calculated signed tip value agrees with both required readings", () => {
  const arg = id => setup.find(x => x.id === id).arguments;
  const value = (id, field, unit) => {
    const entry = arg(id).values[field];
    assert.equal(entry.unit, unit);
    return entry.value;
  };
  assert.equal(arg("shear").values.shear_model, "euler_bernoulli");
  assert.equal(arg("load").case, "transverse");
  assert.equal(arg("load").values.node, "b");
  assert.equal(arg("load").values.axes, "model");
  const force = value("load", "force_y", "N");
  assert.ok(force < 0);
  const length = value("b", "x", "m") - value("a", "x", "m");
  const diameter = value("section", "outside_diameter", "mm") / 1000;
  const inner = diameter - 2 * value("section", "wall_thickness", "mm") / 1000;
  const inertia = Math.PI * (diameter ** 4 - inner ** 4) / 64;
  const modulus = value("material", "elastic_modulus", "GPa") * 1e9;
  const mm = (1000 * force * length ** 3 / (3 * modulus * inertia)).toPrecision(6);
  const row = steps.find(x => x.call?.tool === "prepare_result_table");
  const fields = row.toolCheck.fields;
  assert.equal(row.expect, mm + " mm");
  assert.equal(fields.total, 1);
  const cell = i => fields["rows.0.cells." + i];
  assert.deepEqual([0,1,2,4,6,7,9,10].map(cell), ["Nodal displacement Y", "b", "load_case:transverse",
    "global", mm, "mm", "global_nodal_displacement_y", "result:disp:b:uy"]);
  for (const [i, label] of [[0,"Quantity"],[1,"Entity"],[2,"Case"],[4,"Frame"]]) {
    assert.equal(steps.find(x => x.read === label).expect, cell(i));
  }
  assert.equal(fields["rows.0.sign"], "Positive along model Y.");
  assert.equal(steps.find(x => x.read === "Sign convention").expect, fields["rows.0.sign"]);
});

function witness(plan, id, item, part, label, value) {
  const step = plan.find(row => row.id === id);
  assert.deepEqual(step.requirements, [requirement]);
  assert.deepEqual(step.items, [{item, part}]);
  const judged = judgeRead(step, {observed: [{label, value}]}, undefined, []);
  assert.ok(judged.passed, id);
  return { ...step, piece, status: "passed", ...judged };
}

function gap(item, steps, coverage = items) {
  const result = report({ ...inputs, coverage: {[item]: coverage[item]}, results: {window:"product", steps} });
  assert.deepEqual(result.coverageProblems, []);
  return result.unproved.find(row => row.id === requirement)?.missing.find(row => row.item === item);
}

function requireEach(item, samples, coverage) {
  assert.equal(gap(item, samples, coverage), undefined);
  for (const sample of samples) {
    const rest = samples.filter(row => row !== sample);
    const missing = { item, reason:"missing clauses", missingParts:[sample.items[0].part] };
    assert.deepEqual(gap(item, rest, coverage), missing, sample.id);
    const observed = [{ ...sample.observed[0], falsified:"passed" }];
    assert.deepEqual(gap(item, [...rest, {...sample, observed}], coverage), missing, sample.id);
    assert.deepEqual(gap(item, [...rest, {...sample, falsified:"passed"}], coverage), missing, sample.id);
  }
}

test("only the visible no-pack outcome alongside the solve and signed reading earns the mechanics item", () => {
  const item = "SOW-122";
  const displacement = "signed tip displacement";
  const samples = [
    ["mechanics", "solve", "Preview", "Current revision"],
    ["locate", displacement, "Result rows", "1–1 of 1"],
    ["quantity", displacement, "Quantity", "Nodal displacement Y"],
    ["entity", displacement, "Entity", "b"],
    ["case", displacement, "Case", "load_case:transverse"],
    ["frame", displacement, "Frame", "global"],
    ["reading", displacement, "Shown value", "-0.394918 mm"],
    ["direction", displacement, "Sign convention", "Positive along model Y."],
    ["no-pack", "no rule pack", "Rule outcomes", "No rule pack is open. No ratio is shown."],
  ].map(([id, part, label, value]) => witness(steps, id, item, part, label, value));
  assert.deepEqual(steps.filter(step => step.items.length || step.requirements.length).map(step => step.id),
    samples.map(step => step.id));
  requireEach(item, samples, items);
  for (const label of ["Revision", "Table status"]) {
    const wrong = {...samples.at(-1), observed:[{label, value:"2", expected:"2", falsified:"failed"}]};
    assert.deepEqual(gap(item, [...samples.slice(0, -1), wrong]).missingParts, ["no rule pack"]);
  }
});

test("the original missing-limit readings show a rule naming no slot, leaving completeness open", () => {
  const item = "SOW-121", part = "a rule without its limit";
  const plan = read("./steps/DEL-08-01/stress-ratio.json").steps;
  const input = JSON.parse(plan.find(x => x.id === "write-pack").enter.text);
  const rule = JSON.parse(input.values.text).check_definitions.find(x => x.name === "My open question");
  assert.ok(rule && !rule.value_slot_refs?.length);
  const samples = [
    ["show-none", "Rows shown", "1–1 of 1"],
    ["open-outcome", "Outcome", "No outcome"],
    ["open-ratio", "Ratio", "No ratio: no outcome"],
    ["open-rule", "Rule", "My open question"],
  ].map(([id, label, value]) => witness(plan, id, item, part, label, value));
  const former = { [item]: {parts:{[part]:["Rows shown", "Outcome", "Ratio", "Rule"]}} };
  requireEach(item, samples, former);
  assert.ok(!Object.hasOwn(items, item));
  const result = report({...inputs, coverage:items, results:{window:"product", steps:samples}});
  assert.deepEqual(result.unproved[0].missing.find(row => row.item === item), {item, reason:"no declared observation"});
});
