import test from "node:test";
import assert from "node:assert/strict";
import { Script } from "node:vm";
import { mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { checkReport, driver, privateRack } from "./perf.mjs";
import { rack, rackPath, root, verifyCase, workload } from "./rack.mjs";
import { finishDisplay } from "./measure.mjs";
import { auditCase } from "./audit.mjs";
import { sizeFailures } from "../real-window/judged-launch.mjs";

const request = rack("HEAD");

function complete() {
  const cases = request.cases.map(({id, modulus}) => ({id, outcome:"converged", converged:1, iterations:modulus ? 3 : 1}));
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
    settings:{grid:true, labels:true},
    display:{before:2,drawn:{at:80,revision:2,sequence:3,grid:true,labels:true,colours:1000}, job:"new", colour:"global_nodal_displacement_y",
      basis:"load_case:" + cases[0].id, key:"Nodal displacement Y · load_case:" + cases[0].id, table:Array(8).fill(["cell"])},
    bends:request.bends.map(b => ({...b,kind:"curved_bend_macro_element_review", unit:"unitless", basis:"unstated"})),
    history:{revision:2, states:[{state:request.state, solves:[{
      solve:"new", state:request.state, revision:2, rows:total,
      cases:cases.map(({id}) => ({id,basis:"load_case",result:{end:"solved"}})),
    }]}]},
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
    r => {r.settings.grid=false;}, r => {r.settings.labels=false;}, r => {r.display.drawn.colours=0;},
    r => {r.display.drawn.sequence=2;}, r => {r.display.drawn.labels=false;}, r => {r.display.drawn.grid=false;},
    r => {r.cases[0].outcome="not observed";},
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
test("the rack driver reports the actual viewport to the common product launch check", {timeout:3000}, async () => {
  const [{minWidth, minHeight}] = JSON.parse(readFileSync(join(root,"product/app/tauri.conf.json"), "utf8")).app.windows;
  const plan = {window:"product", nonce:"test", head:"sample", launch:1, rack:request};
  for (const [innerWidth, innerHeight] of [[minWidth, minHeight],[minWidth - 1, minHeight],[minWidth, minHeight + 1]]) {
    const {promise, resolve, reject} = Promise.withResolvers();
    const ipc = {
      transformCallback() { return 1; },
      async invoke(command, args) {
        if (command === "native_smoke_plan") return plan;
        if (command === "plugin:event|listen") throw Error("stop after opening the window");
        if (command === "native_smoke_finish") return resolve(args.report);
        reject(Error("unexpected command " + command));
      },
    };
    const document = {body:{dataset:{ready:"true"}}, querySelector:() => null};
    new Script(driver()).runInNewContext({window:{__TAURI_INTERNALS__:ipc,innerWidth,innerHeight}, document, performance});
    const report = await promise;
    assert.equal(report.error, "stop after opening the window");
    assert.deepEqual(Array.from(report.size ?? []), [innerWidth,innerHeight]);
    assert.equal(sizeFailures(plan,report).length, innerWidth === minWidth && innerHeight === minHeight ? 0 : 1);
  }
});

test("the recording trial requires the fresh rack job and all its rows in project history", () => {
  const report = complete();
  const run = {solve:report.outcome.report.job_id, state:request.state, revision:2, rows:report.total,
    cases:request.cases.map(({id},i) => ({id,basis:"load_case",result:i ? {end:"solved"} : {end:"solved_with_warning", warnings:["Check input"]}}))};
  run.cases.push({id:"combination:RK-EXP1",basis:"combination",result:{end:"not_solved"}});
  report.history = {revision:2, states:[{state:request.state, solves:[run]}]};
  const check = sample => checkReport(sample, request, 10);
  check(report);
  for (const damage of [
    r => {delete r.history;}, r => {r.history.revision++;}, r => {r.history.states[0].state += "other";},
    ...[undefined, [], [""], ["  "], ["Check input", null], "Check input"].map(warnings =>
      (_, rows) => {rows[0].cases[0].result.warnings = warnings;}),
    (_, rows) => {delete rows[0].cases[0].result.warnings;},
    (_, rows) => {rows[0].cases[0].result.end = "solved";},
    (_, rows) => rows.pop(), (_, rows) => rows.push(run), (_, rows) => {rows[0].solve += "old";},
    (_, rows) => {rows[0].state += "other";}, (_, rows) => {rows[0].revision--;}, (_, rows) => {rows[0].rows--;},
    (_, rows) => rows[0].cases.shift(), (_, rows) => {rows[0].cases[1].id = rows[0].cases[0].id;},
    (_, rows) => {rows[0].cases[1].basis = "combination";}, (_, rows) => {rows[0].cases[1].result.end = "not_solved";},
  ]) {
    const trial = structuredClone(report);
    damage(trial, trial.history.states[0].solves);
    assert.throws(() => check(trial), /recorded rack solve/);
  }
});

test("only a hidden rehearsal ends at submission, with discard confined to the private home", async t => {
  const scratch = realpathSync(mkdtempSync(join(tmpdir(), "rack-plan-")));
  t.after(() => rmSync(scratch, {recursive:true}));
  const other = join(scratch, "rack.json");
  writeFileSync(other, "unrelated work");
  const homes = new Set();
  for (const mode of ["probe","exercise","rehearse","rehearse-hidden"]) {
    const {home,plan} = privateRack(mode, "head", 1, scratch, request);
    assert.equal(dirname(home), scratch);
    assert.ok(!homes.has(home));
    homes.add(home);
    assert.equal(realpathSync(plan.file), join(home, "rack.json"));
    assert.equal(statSync(plan.file).mode & 0o777, 0o400);
    assert.deepEqual(readFileSync(plan.file), readFileSync(join(root,rackPath)));
    assert.equal(plan.ending, "quit");
    assert.equal(plan.discard, true);
    assert.equal(plan.background_session, mode === "rehearse-hidden");
    assert.equal(plan.turn, mode === "probe" || mode === "exercise");
    assert.equal(plan.audit, plan.turn);
    let frames = 0;
    const end = await finishDisplay(plan, async () => { frames++; });
    assert.equal(end, mode === "rehearse-hidden" ? "submission" : "paint");
    assert.equal(frames, mode === "rehearse-hidden" ? 0 : 2);
    if (plan.turn) await assert.rejects(finishDisplay({...plan,background_session:true}), /hidden/);
  }
  assert.equal(readFileSync(other,"utf8"), "unrelated work");
});
