import assert from "node:assert/strict";
import { createHash } from "node:crypto";

const file = "steps/DEL-10-05/seismic-entry.json";
const person = {author:"person", origin:{kind:"entered"}, pending:false};
const entered = value => ({entered:{value, source:person}});
const quantity = (value, unit) => ({value, unit});
const record = (document, id) => document.records.find(row => row.id === id);

// Why: IF-02 hashes the canonical document. This fixture has only nonnumeric ASCII keys.
function stateOf(document) {
  const text = JSON.stringify(document, (_, value) =>
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(key => [key, value[key]]))
      : value);
  return createHash("sha256").update(text).digest("hex");
}

function check(reads) {
  const pending = [...reads];
  const before = reads[0].model;
  assert.deepEqual(record(before.document, "standby").fields.loads, entered(["base"]));
  assert.deepEqual(record(before.document, "spare").fields.loads, entered(["tip"]));
  let document = before.document;
  let state = stateOf(document);
  let revision = 2;
  const steps = [...reads[0].history.steps];
  assert.equal(steps.length, 1);

  function expect(id) {
    const reading = pending.shift();
    assert.equal(reading?.id, id);
    const {model, history} = reading;
    assert.equal(model.revision, revision, id + " revision");
    assert.deepEqual(model.document, document, id + " document");
    assert.equal(model.state, state, id + " state");
    assert.equal(history.model, revision, id + " history revision");
    assert.deepEqual(history.steps, steps, id + " history");
  }

  function edit(id, target, owner, kind, values) {
    const prior = document;
    const oldState = state;
    const next = structuredClone(prior);
    record(next, owner).fields.loads.entered.value.push(target);
    const fields = Object.fromEntries(Object.entries(values).map(([key, value]) => [key, entered(value)]));
    next.records.push({kind, id:target, fields, source:person});
    const newState = stateOf(next);
    assert.notEqual(newState, oldState, id);
    const change = {step:steps.length + 1, applied:true, author:"person", request:"window", scope:null,
      documents:{model:true, pack:false}, changes:[{id:"entry-0", operation:"create_primitive_load", target}]};
    steps.push(change);
    for (const suffix of ["", "-undo", "-redo"]) {
      change.applied = suffix !== "-undo";
      document = change.applied ? next : prior;
      state = change.applied ? newState : oldState;
      revision++;
      expect(id + suffix);
    }
  }

  expect("before");
  expect("empty");
  edit("direct", "direct", "spare", "seismic_load", {
    axes:"model", elements:["outlet"], acceleration_x:quantity(-1.25,"m/s^2"), acceleration_z:quantity(0,"m/s^2")
  });
  for (const id of ["missing-gravity", "missing-unit", "invalid"]) expect(id);
  edit("factors", "factors", "standby", "seismic_load", {
    axes:"model", elements:["outlet","inlet"], g_x:quantity(-0.25,"1"), g_y:quantity(0.125,"1"),
    g_z:quantity(0.5,"1"), gravity:quantity(9.8,"m/s^2")
  });
  edit("point", "push", "spare", "point_load", {axes:"model", node:"c", force_y:quantity(-12.5,"lbf")});
  assert.equal(pending.length, 0);
}

export function verifySeismicWindow(results) {
  assert.equal(results.window, "product");
  const launches = results.launches.filter(launch => launch.file === file);
  assert.equal(launches.length, 1);
  const [{actions, failures}] = launches;
  assert.deepEqual(failures, []);
  const steps = results.steps.filter(step => step.file === file);
  assert.deepEqual(steps.map(step => step.id), actions.map(action => action.id));
  assert.ok(steps.every(step => step.status === "passed" && step.falsified === "failed"));
  const reads = [];
  for (const [index, action] of actions.entries()) {
    if (action.tool?.name !== "read_model") continue;
    const id = action.id.replace(/-model$/, "");
    const history = actions[index + 1];
    assert.equal(action.id, id + "-model");
    assert.equal(history?.id, id + "-history");
    assert.equal(history.tool?.name, "read_history");
    reads.push({id, model:action.tool.result, history:history.tool.result});
  }
  assert.equal(reads.length, 14);
  check(reads);

  function reject(id, field, change) {
    const trial = structuredClone(reads.find(read => read.id === id));
    change(trial.model.document, trial);
    assert.throws(() => check(reads.map(read => read.id === id ? trial : read)),
      error => error instanceof assert.AssertionError && error.message.includes(id + " " + field), id);
  }
  reject("direct", "document", doc => { record(doc,"direct").fields.occasional = entered(true); });
  reject("direct", "document", doc => { record(doc,"direct").fields.notes = entered("silent-note"); });
  reject("direct", "document", doc => { record(doc,"direct").fields.tags = entered(["extra"]); });
  reject("direct", "document", doc => { record(doc,"base").fields.force_z.entered.value.value = 99999; });
  reject("direct", "document", doc => { record(doc,"direct").fields.acceleration_y = entered(quantity(0,"m/s^2")); });
  reject("direct", "document", doc => { record(doc,"direct").fields.gravity = entered(quantity(9.81,"m/s^2")); });
  reject("direct", "document", doc => { delete record(doc,"direct").fields.acceleration_z; });
  reject("direct-undo", "document", doc => { record(doc,"spare").fields.notes = entered("leftover-after-undo"); });
  reject("direct-undo", "state", (_, read) => { read.model.state = "b".repeat(64); });
  reject("direct-redo", "state", (_, read) => { read.model.state = reads[0].model.state; });
  reject("invalid", "document", doc => { record(doc,"standby").fields.category = entered("changed"); });
  reject("invalid", "history", (_, read) => { read.history.steps.push({}); });
  reject("factors", "document", doc => { record(doc,"factors").fields.axes.entered.source.pending = true; });
  reject("factors", "document", doc => { record(doc,"factors").fields.elements.entered.source.author = "assistant"; });
  reject("factors", "document", doc => { record(doc,"standby").fields.loads.entered.source.origin.kind = "other"; });
  reject("factors-undo", "state", (_, read) => { read.model.state = "a".repeat(64); });
  reject("factors-redo", "document", doc => { record(doc,"factors").fields.elements.entered.value.reverse(); });
  reject("point", "document", doc => { record(doc,"spare").fields.loads.entered.value.reverse(); });
  reject("point-undo", "document", doc => { record(doc,"tip").fields.name = entered("leftover"); });
  reject("point-redo", "state", (_, read) => { read.model.state = "c".repeat(64); });
  return reads.length;
}
