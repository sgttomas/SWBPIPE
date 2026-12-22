import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { challenge, productFailures } from "./product.mjs";
import { ROOT, discover, run, runProduct } from "./run.mjs";

const head = "c".repeat(40);
const invocation = "fresh";
const step = { id: "first", requirements: [], items: ["SOW-001"], read: "Title", expect: "Ready" };

function files(t) {
  const root = mkdtempSync(join(tmpdir(), "two-windows-"));
  t.after(() => rmSync(root, {recursive: true, force: true}));
  const app = join(root, "app");
  writeFileSync(app, "unrelated");
  const stepsDir = join(root, "steps");
  function add(file, window, steps = [step]) {
    const [piece, name] = file.split("/");
    mkdirSync(join(stepsDir, piece), {recursive: true});
    writeFileSync(join(stepsDir, piece, name + ".json"), JSON.stringify({window, steps}));
  }
  const build = {head, invocation, app, sha256: createHash("sha256").update("unrelated").digest("hex")};
  return {root, app, stepsDir, add, options: {head, invocation, build, stepsDir, homeRoot: root}};
}

test("a supplied table cannot double as a fresh solve or a scripted edit", t => {
  const {stepsDir, add} = files(t);
  add("DEL-10-09/supplied", "product");
  const file = join(stepsDir, "DEL-10-09/supplied.json");
  const plan = {window: "product", supplied: "cantilever", steps: [{...step, read: "Shown value"}]};
  writeFileSync(file, JSON.stringify(plan));
  assert.equal(discover(stepsDir)[0].supplied, "cantilever");
  for (const invalid of [{supplied: "other"}, {setup: [{}]}, {steps: [{...step, click: "Solve"}]},
    {steps: [step, {restart: "quit"}, {...step, id: "second"}]}]) {
    writeFileSync(file, JSON.stringify({...plan, ...invalid}));
    assert.throws(() => discover(stepsDir), /supplied results/);
  }
  const identity = {solve: "supplied", revision: 1, state: "original"};
  const page = {identity, current: true};
  const sample = {identity, page, stored: page, si: page, visible: identity.solve,
    drawn: [{id: "first", job: identity.solve}],
    status: {solve: identity.solve, revision: 1, current: true, report: {
      job_id: identity.solve, revision: 1, state: "completed", result_available: true,
      resource: {worker_pid: null, received: false},
    }}};
  const good = {identity: {title: "SWBPIPE", capabilities: ["read_capabilities"]},
    steps: [{id: "first"}], supplied: JSON.parse(JSON.stringify(sample))};
  assert.deepEqual(productFailures(plan, good, 20), []);
  challenge(plan, good, 20);
  assert.deepEqual(productFailures(plan, good, 20), []);
  assert.match(productFailures({...plan, supplied: undefined}, good, 20)[0], /PRODUCT-SUPPLIED/);
  assert.match(productFailures(plan, {...good, supplied: undefined}, 20)[0], /PRODUCT-SUPPLIED/);
  for (const change of [{visible: "another"}, {status: {}}, {page: {...page, current: false}},
    {drawn: []}, {drawn: [{id: "other", job: identity.solve}]}, {drawn: null},
    {status: {...sample.status, revision: 2}}, {status: {...sample.status, current: false}},
    {status: {...sample.status, report: {...sample.status.report, result_available: false}}},
    {status: {...sample.status, report: {...sample.status.report, resource: {worker_pid: null, received: true}}}},
    {stored: {identity: {...identity, revision: 2}}}, {si: {...page, identity: {...identity, solve: "another"}}}]) {
    assert.match(productFailures(plan, {...good, supplied: {...good.supplied, ...change}}, 20)[0], /PRODUCT-SUPPLIED/);
  }
});

test("a product file never runs in the purpose-built window, even with the same labels", async t => {
  const {app, stepsDir, add} = files(t);
  add("DEL-10-06/opening", "product");
  await assert.rejects(run({ app, stepsDir, head, invocation }), /No steps for the purpose-built/);
  add("DEL-01-04/check", "purpose-built");
  const results = await run({app, stepsDir, head, invocation, withStub: false, launch: async ({plan}) => {
    assert.equal(plan.window, "purpose-built");
    return {pid: 11, failures: [], report: {steps: [{id: "first", observed: [{label: "Title", value: "Ready"}]}]}};
  }});
  assert.equal(results.window, "purpose-built");
  assert.deepEqual(results.steps.map(s => [s.piece, s.status]), [["DEL-01-04", "passed"]]);
});

test("the product requires the first shell step, the checked build and this invocation", async t => {
  const {options, add} = files(t);
  add("DEL-01-04/control", "purpose-built");
  await assert.rejects(runProduct(options), /No steps for the product/);
  add("DEL-06-04/open", "product");
  await assert.rejects(runProduct(options), /first product step/);
  add("DEL-10-06/opening", "product");
  assert.throws(() => runProduct({...options, head: "b".repeat(40)}), /another invocation or revision/);
  assert.throws(() => runProduct({...options, invocation: "stale"}), /another invocation or revision/);
  await assert.rejects(runProduct({...options, build: {...options.build, sha256: "different"}}), /executable changed/);
  await assert.rejects(runProduct(options), /Missing product test hook/);
});

test("unknown targets, a relabelled runner file and a stub call cannot earn product evidence", t => {
  const {stepsDir, add} = files(t);
  add("DEL-01-04/self", "other");
  assert.throws(() => discover(stepsDir), /unknown window/);
  add("DEL-01-04/self", "product");
  assert.throws(() => discover(stepsDir), /cannot demonstrate/);
  add("DEL-01-04/self", "purpose-built");
  add("DEL-10-06/opening", "product", [{id: "echo", requirements: [], items: [], call: {}, expect: "Ready"}]);
  assert.throws(() => discover(stepsDir), /window observation/);
});

test("each launch needs the real title and native list and exactly its own planned steps in order", () => {
  const plan = {steps: [{id: "first"}, {id: "last"}]};
  const good = {...plan, identity: {title: "SWBPIPE", capabilities: ["read_capabilities"]}};
  assert.deepEqual(productFailures(plan, good), []);
  for (const identity of [null, {...good.identity, title: "Real-window check"}, {...good.identity, capabilities: []}]) {
    assert.match(productFailures(plan, {...good, identity})[0], /PRODUCT-WINDOW/);
  }
  for (const steps of [undefined, [], plan.steps.toReversed(), [...plan.steps, ...plan.steps]]) {
    assert.match(productFailures(plan, {...good, steps})[0], /PRODUCT-STEPS/);
  }
});

test("the independent result reader rejects stale, missing, wrong or misattributed evidence", () => {
  execFileSync("python3", ["-B", "-m", "unittest", "product.checks.real-window.test_product",
    "product.checks.real-window.test_supplied"], {cwd: ROOT});
});

test("a solve can start from exactly one window button or one verified Engine call", t => {
  const {stepsDir, add} = files(t);
  const solve = {job:"Job", revision:"Revision", progress:"Progress", outcome:"Outcome for "};
  const call = {via:"engine", tool:"solve", arguments:{id:"queue", request:"R", expected:{model:2},
    arguments:{mode:"sparse_interactive"}}};
  const toolCheck = {effect:"solve", fields:{state:"queued"}};
  const action = {...step, solve, call, toolCheck};
  const stage = input => {
    add("DEL-11-01/run", "product", [input]);
    return discover(stepsDir);
  };
  assert.equal(stage(action)[0].steps[0].call.tool, "solve");
  assert.equal(stage({...step, solve, click:"Solve"})[0].steps[0].click, "Solve");
  for (const wrong of [{...action, click:"Solve"}, {...action, solve:undefined},
      {...action, solve:{...solve, job:""}}, {...action, call:{...call, tool:"read_model"}},
      {...action, toolCheck:{...toolCheck, effect:"read"}}, {...step, solve}]) {
    assert.throws(() => stage(wrong));
  }
});

test("the script runs in sequence and the displayed result must agree with the worker and current revision", () => {
  const call = { via:"engine", tool:"edit", arguments:{ id:"one", request:"R", expected:{model: 2}, arguments:{} } };
  const toolCheck = {effect:"change", fields:{"model":3}};
  const plan = {setup: [{}], steps: [{id: "one", call, toolCheck}, {id: "two", solve: {}}]};
  const native = {revision: 3, solved: 3, id: "S", worker: 52, current: true, available: true, phase: "completed",
    status: {id: "S", revision: 3, current: true, phase: "completed"}, progress: [{revision: 3, state: "queued"}]};
  const key = {session:"window", request:"R", sequence:1};
  const change = {operation:"edit", author:"assistant", request:"R"};
  const state = {revision:3, state:"b".repeat(64)};
  const tool = {route:"engine", name:"edit", input:call.arguments, key, started:key, ended:key,
    before:{revision:2,state:"a".repeat(64)}, after:state, visible:state, refusal:null,
    result:{model:3,changes:[change]}, events:[{event:"change",model:3,...change}]};
  const solve = {native, job: "S", revision: "3", progress: ["Queued"], outcome: "Completed",
    panel: "Job S\nQueued\nOutcome for S\nCompleted"};
  const good = {opened: 2, identity: { title: "SWBPIPE", capabilities: ["read_capabilities","edit"] },
    steps: [{id: "one", tool}, {id: "two", solve}]};
  assert.deepEqual(productFailures(plan, good, 20), []);
  challenge(plan, good, 20);
  assert.deepEqual(productFailures(plan, good, 20), []);
  assert.match(productFailures(plan, good, 52)[0], /PRODUCT-SOLVE/);
  const later = structuredClone(good);
  const after = later.steps[1].solve;
  after.revision = "4";
  after.native.status.revision = after.native.revision = after.native.solved = after.native.progress[0].revision = 4;
  assert.match(productFailures(plan, later, 20)[0], /PRODUCT-SOLVE/);
  after.native.laterPersonEdit = 4;
  assert.deepEqual(productFailures(plan, later, 20), []);
  const inactive = structuredClone(later);
  inactive.steps[1].solve.native.progress[0].state = "not_started";
  inactive.steps[1].solve.progress[0] = "Not started";
  inactive.steps[1].solve.panel = inactive.steps[1].solve.panel.replace("Queued", "Not started");
  assert.deepEqual(productFailures(plan, inactive, 20), []);
  for (const panel of [undefined, null, "", "A different job", "Completed",
    ...["Result standing", "Numerical STANDING", "Numerical health: 1 sensitive", "Numerical health",
      "Not assessed", "Quality unresolved", "Solve failed", "Sensitive", "solver checks found no problem", "Checks passed",
      "needs\nrecompute", "Published solve quality", "not numerically eligible", "Qualified", "approved",
      "Compliant"].map(text => solve.panel + "\n" + text)]) {
    const altered = structuredClone(good);
    altered.steps[1].solve.panel = panel;
    assert.match(productFailures(plan, altered, 20)[0], /PRODUCT-SOLVE/, String(panel));
  }
  const opening = { ...good, steps: [], opened: undefined };
  assert.match(productFailures({setup: [{}], steps: []}, opening, 20)[0], /PRODUCT-SETUP/);
  for (const edit of [
    r => { r.opened = 3; }, r => { r.steps[0].tool.result.model = 2; },
    r => { r.steps[0].tool.route = "stub"; }, r => { r.steps[0].tool.events[0].model = 7; },
    r => { r.steps[0].tool.route = "interim"; }, r => { r.identity.capabilities.pop(); },
    r => { r.steps[1].solve.native.worker = 0; }, r => { r.steps[1].solve.native.available = false; },
    r => { r.steps[1].solve.native.progress[0].revision = 2; }, r => { r.steps[1].solve.revision = "4"; },
    r => { r.steps[1].solve.native.status.id = "unrelated"; },
  ]) {
    const altered = structuredClone(good);
    edit(altered);
    assert.ok(productFailures(plan, altered, 20).length > 0);
  }
});

test("the load edit separates the second job's queued message from its original completed outcome", () => {
  const steps = discover(join(ROOT,"product/checks/real-window/steps"))
    .find(file => file.file.endsWith("/DEL-10-08/solve-and-edit.json")).steps;
  const sequence = steps.filter(s => s.solve || s.holdOutcome);
  const [first, hold, late] = sequence;
  assert.equal(sequence.length,3);
  assert.equal(hold.click,"Solve");
  const editAt = steps.findIndex(s => s.click === "Change magnitude");
  assert.ok(steps.indexOf(hold) < editAt && editAt < steps.indexOf(late));
  assert.deepEqual(late.solve.delayed,{start:hold.id,target:"pull",field:"force_y"});
  const modelState = "a".repeat(64);
  const outcome = (job,current) => ({job, revision:"6", progress:["Queued"], outcome:"Completed",
    panel:"Job "+job+" Completed", native:{id:job,revision:6,solved:6,modelState,worker:82,
      current:true,available:true,phase:"completed",progress:[{revision:6,state:"queued"}],
      status:{id:job,revision:6,current,phase:"completed"}}});
  const solve=outcome("second",false);
  solve.preview="Earlier revision";
  solve.native.delivery={start:hold.id,job:"second",order:[0,1,2,3],author:"person",revision:7,model:7,
    state:"b".repeat(64),kind:"point_load",target:"pull",field:"force_y",
    entered:{value:850,unit:"N"},visible:{value:850,unit:"N"},
    source:{solve:"second",revision:6,state:modelState,current:false,target:"pull",value:{value:1,unit:"kN"}}};
  const plan={steps:sequence};
  const report={identity:{title:"SWBPIPE",capabilities:["read_capabilities"]},
    steps:[{id:first.id,solve:outcome("first",true)},{id:hold.id,held:{job:"second",revision:6,modelState}},
      {id:late.id,solve}]};
  assert.deepEqual(productFailures(plan,report,81),[]);
  challenge(plan,report,81);
  for (const corrupt of [d=>{d.job="first";},d=>{d.state=modelState;},d=>{d.author="assistant";},
    d=>{d.order=[0,1,3,2];},d=>{d.order=[0,1,1,2];},d=>{d.source.solve="first";},
    d=>{d.source.revision=7;},d=>{d.source.value=d.visible;}]) {
    const bad=structuredClone(report);
    corrupt(bad.steps[2].solve.native.delivery);
    assert.ok(productFailures(plan,bad,81).length);
  }
});
