import test from "node:test";
import assert from "node:assert/strict";
import { Script } from "node:vm";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { checkReport, driver } from "./perf.mjs";
import { rack, rackPath, root, verifyCase, workload } from "./rack.mjs";
import { auditCase } from "./audit.mjs";

const request = rack("HEAD");

function complete() {
  const cases = request.cases.map(({id, modulus}) => ({id, converged:1, iterations:modulus ? 3 : 1}));
  const quantities = [];
  function add(kind, count, basis) {
    const {label:quantity, units, place, axes, section, sign, combine} = request.kinds.find(d => d.kind === kind);
    quantities.push({kind,count,basis,quantity,units:structuredClone(units),place,axes,section,sign,combine});
  }
  let total = request.count.bends;
  add("curved_bend_macro_element_review",total,null);
  for (const [index, item] of request.cases.entries()) {
    const result = cases[index];
    const {required} = workload(request, item, result.iterations);
    result.counts = required;
    for (const [kind,n] of Object.entries(required)) add(kind,n,{ref_type:"load_case",ref_id:item.id});
    total += Object.values(required).reduce((sum,n) => sum+n);
  }
  return {
    open:{revision:2, nodes:1000, state:request.state, previous:0, cached:false, queued:0},
    time:{requested:1, solved:50, ready:81, elapsedMs:80},
    outcome:{current:true, revision:2, report:{job_id:"new", revision:2, state:"completed", result_available:true,
      resource:{received:true, worker_pid:20}}},
    display:{drawn:{at:80,revision:2}, job:"new", colour:"global_nodal_displacement_y",
      basis:"load_case:" + cases[0].id, key:"Y load_case:" + cases[0].id, table:Array(8).fill(["cell"])},
    bends:request.bends.map(b => ({...b,kind:"curved_bend_macro_element_review", unit:"unitless", basis:"unstated"})),
    request:request.cases, cases, total, quantities,
  };
}

test("same-size edits, attached results, cached solves, stale displays and absent measurements fail", () => {
  new Script(driver());
  const bytes = readFileSync(join(root,rackPath));
  const changed = Buffer.from(bytes);
  changed[changed.indexOf("7850.0")] = 54;
  assert.throws(() => rack("HEAD", changed), /differs/);
  const model = JSON.parse(bytes);
  model.results = [{case:request.cases[0].id}];
  assert.throws(() => rack("HEAD", Buffer.from(JSON.stringify(model))), /differs/);
  checkReport(complete(), request, 10);
  assert.throws(() => checkReport(complete(), request, 10, true), /drawing evidence/);
  for (const damage of [
    r => {r.open.previous++;}, r => {r.open.nodes--;}, r => {r.open.cached = true;},
    r => {r.open.state += "other";}, r => {r.open.queued++;}, r => {r.outcome.report.resource.worker_pid = 10;},
    r => {r.outcome.report.resource.received = false;}, r => {r.request = r.request.slice(1);},
    r => {r.cases[2].id = r.cases[0].id;}, r => {r.cases[0].converged = 0;}, r => {r.cases.pop();},
    r => {r.bends.pop();}, r => {r.bends[0].value++;}, r => {r.bends[0].basis="other";},
    r => {delete r.quantities[0].units;},
    r => {r.quantities.find(q => q.kind === "support_reaction_component_v2").units["N*m"].dimension = "force";},
    r => {r.quantities.pop();}, r => {r.quantities[1].count--;},
    r => {r.total--;}, r => {r.display.table = [];}, r => {r.display.job = "old";},
    r => {r.time.ready = r.time.solved;}, r => {r.time.elapsedMs--;}, r => {delete r.time;},
  ]) {
    const trial = complete();
    damage(trial);
    assert.throws(() => checkReport(trial, request, 10));
  }
});

test("derive the workload before reading the published kinds and refuse omissions in every case", () => {
  const report = complete();
  const choices = checkReport(report, request, 10);
  assert.equal(choices.length, 3);
  for (const [index, item] of request.cases.entries()) {
    const expected = choices[index];
    const {required, excluded} = expected;
    assert.equal(Object.keys(required).length + Object.keys(excluded).length, request.kinds.length);
    assert.equal(required.global_nodal_displacement_x, 1000);
    assert.equal(required.support_reaction_component_v2, request.count.supports * 6);
    assert.equal(required.nonlinear_support_active_set_state_code, request.count.nonlinear);
    assert.equal(!!required.modulus_basis_record, item.modulus);
    assert.ok(workload(request,item,1).excluded.nonlinear_support_observed_max_rotation_delta);
    assert.ok(workload(request,item,2).required.nonlinear_support_observed_max_rotation_delta);
    for (const name of Object.keys(required)) {
      const trial = structuredClone(report.cases[index]);
      trial.counts[name]--;
      assert.throws(() => verifyCase(item,expected,trial));
      delete trial.counts[name];
      assert.throws(() => verifyCase(item,expected,trial));
    }
  }
  for (const kinds of [request.kinds.slice(1).filter(d => d.kind !== "displacement_magnitude"),
    [...request.kinds, {kind:"new_reading"}], [...request.kinds, request.kinds[0]]]) {
    assert.throws(() => workload({...request,kinds},request.cases[0],1));
  }
});

test("table publication, signed reading, SI conversion, basis, place and rounding agree with the view", async () => {
  const declaration = request.kinds.find(d => d.kind === "global_nodal_displacement_y");
  const {kind,label,sign} = declaration;
  const basis = "load_case:s";
  const row = {kind,id:"r",entity_ref:"n",basis_ref:{ref_type:"load_case",ref_id:"s"},value:-2,unit:"mm",
    metadata:{component:"UY",location:"node",coordinate_system:"global"}};
  const reading = {...declaration, quantity:label, entries:[{ordinal:1,row,shown:"-2.00000 mm",
    si_value:-0.002,si_unit:"m",si_shown:"-0.00200000 m"}]};
  const check = (alter = () => {}) => auditCase({}, {required:{[kind]:1}}, [declaration],
    async () => reading, async (offset, limit, filter, units) => {
      const si = units === "si";
      const item = {ordinal:1, sign, sources:[], value:-2,
        cells:[label,"n",basis,"node","global","UY",si ? "-0.00200000" : "-2.00000",si ? "m" : "mm","-2 mm",kind,"r"]};
      if (si) alter(item);
      return {rows:[item],offset,total:1};
    }, basis, async () => ({}), ordinal => assert.equal(ordinal,1));
  await check();
  for (const change of [item => {item.ordinal++;},item => {item.sign = "-";},item => {item.value *= -1;},
    ...[0,1,2,3,4,5,6,7,9,10].map(i => item => {item.cells[i] += "?";})]) {
    await assert.rejects(check(change), /Display mismatch/);
  }
});
