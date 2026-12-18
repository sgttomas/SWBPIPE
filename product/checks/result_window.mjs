import assert from "node:assert/strict";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { callTool } from "./real-window/client.mjs";
import { judgedLaunch } from "./real-window/judged-launch.mjs";
import { createThrowawayHome } from "./real-window/launch-env.mjs";
import { newNonce } from "./real-window/launch-outcome.mjs";
import { installProduct, productFailures, challenge } from "./real-window/product.mjs";
import { actionOf, judgeRead } from "./real-window/run.mjs";
import { productDriver } from "./real-window/session.mjs";

async function observe({ call, perform, plan, report, session }, client) {
  const check = (condition, reason) => { if (!condition) throw Error(reason); };
  const digest = async rows => {
    const bytes = new TextEncoder().encode(JSON.stringify(rows));
    const result = await crypto.subtle.digest("SHA-256", bytes);
    return [...new Uint8Array(result)].map(n => n.toString(16).padStart(2, "0")).join("");
  };
  const act = async action => {
    const result = await perform(action, session);
    check(!result.error, result.error);
    return result.observed[0]?.value;
  };
  const windowCall = (name, value) => call(name, new TextEncoder().encode(JSON.stringify(value)));
  const job = report.steps[0].solve.native;
  const target = { solve: job.id, revision: job.revision };
  const packet = args => ({id: "read", request: "table", expected: {model: job.revision}, arguments: args});
  const read = async (label, action = {}) => act({ ...action, read:label });
  const original = await windowCall("read_model", packet({}));
  const result = { state:original.state, pages:[], measurements:[] };
  const drawn = element => {
    const box = element.getBoundingClientRect();
    check(box.width > 0 && box.height > 0 && element.checkVisibility({checkOpacity:true, checkVisibilityCSS:true}),
      "hidden result column or cell");
    return element;
  };
  const headers = () => [...document.querySelectorAll('table[aria-label="Solved results"] th button')]
    .map(e => drawn(e).firstChild.textContent.trim());
  const rows = () => [...document.querySelectorAll('table[aria-label="Solved results"] tbody tr')]
    .map(row => [...drawn(row).cells].map(cell => drawn(cell).innerText));
  if (plan.reference) {
    const ids = [];
    for (const node of ["N0", "N1"]) {
      for (const dof of ["ux", "uy", "uz", "rx", "ry", "rz"]) ids.push("result:disp:" + node + ":" + dof);
    }
    for (const component of ["Fx", "Fy", "Fz", "Mx", "My", "Mz"]) {
      ids.push("result:support-action:4:case:8:rigid:N0:" + component);
    }
    ids.push("result:force:M1:axial:end-j", "result:moment:M1:torsion:end-j");
    for (const axis of ["y", "z"]) {
      const end = "result:moment:M1:bending-" + axis;
      ids.push(end, "result:moment:M1:midspan:bending-" + axis, end + ":end-j");
    }
    result.columns = headers();
    result.identity = {...target, state:original.state};
    result.phase = job.phase;
    result.sources = [];
    for (const id of ids) {
      await read("Result rows", {enter:{label:"Search results",text:id}});
      const query = {offset:0, limit:1, filter:{ids:[id]}};
      const page = await windowCall("read_result_page", packet({...target,query}));
      const [visible] = rows();
      check(visible?.[10] === id, "wrong displayed reference row " + id);
      const sign = await read("Sign convention", {scroll:"Sign convention"});
      result.sources.push({id, page, visible, sign});
    }
    report.table = result;
    return;
  }
  const press = name => act({click:name});
  const basis = {ref_type:"load_case",ref_id:"tip-load"};
  const kind = "global_nodal_displacement_y";
  const array = await windowCall("read_result_array", packet({...target,basis,kind}));
  check(array.identity.state === original.state && array.identity.solve === job.id
    && array.identity.revision === job.revision && array.current, "wrong array identity");
  check(array.entries.length === 2 && array.entries.every(({row}) =>
    row.kind === kind && row.basis_ref.ref_type === basis.ref_type && row.basis_ref.ref_id === basis.ref_id)
    && array.entries.map(({row}) => row.entity_ref).sort().join() === "a,b", "wrong array places");
  await read("Result rows", {enter:{label:"Search results",text:"global"}});
  await read("Result rows", {select:{label:"Display units",text:"SI"}});
  await read("Result rows", {click:"Sort by Value"});
  result.columns = headers();
  const query = {filter:{text:"global"}, sort:{column:"value", direction:"descending"}, offset:0, limit:8};
  const args = packet({...target, units:"si", query});
  const bridge = (name, input) => call("native_smoke_assistant", {session:"results",request:"table",name,input});
  await bridge("begin", "");
  const send = client(async (url, options) => {
    const {jsonrpc,id,method,params} = JSON.parse(options.body);
    check(method === "tools/call" && options.method === "POST" && url.hostname === "127.0.0.1", "wrong tools call");
    check(options.headers.authorization === "Bearer " + plan.nonce, "wrong session");
    const value = await bridge(params.name, JSON.stringify(params.arguments));
    return Response.json({jsonrpc, id, result:value});
  });
  const tool = (name, input) => send({url:"http://127.0.0.1", secret:plan.nonce, name, args:input});
  try {
    const table = await tool("prepare_result_table", args);
    result.identity = table.identity;
    result.total = table.total;
    result.assistant = await digest(table.rows.map(row => row.cells));
    result.assistantSelection = table.selection;
    await call("native_smoke_choose", {path:plan.refused});
    try {
      await tool("save_result_table", packet({...target,selection:1}));
    } catch (error) {
      result.refused = String(error);
    }
    result.untaken = await call("native_smoke_clear_choices");
  } finally {
    await bridge("finish", "completed");
  }
  for (;;) {
    const drawn = rows();
    check(drawn.length > 0, "empty page in the window");
    const native = await windowCall("read_result_page", packet({...target,query}));
    check(native.identity.state === original.state && native.identity.solve === job.id
      && native.identity.revision === job.revision && native.current, "wrong result identity");
    check(native.rows.length === drawn.length && native.total === result.total, "page lost rows");
    const list = [];
    for (const [index,{ordinal,row}] of native.rows.entries()) {
      const cells = drawn[index];
      const entity = row.entity_ref === plan.guarded ? "'" + plan.guarded : row.entity_ref;
      check(cells[10] === row.id && cells[1] === entity && cells[9] === row.kind, "wrong displayed place");
      check(cells[2] === row.basis_ref.ref_type + ":" + row.basis_ref.ref_id, "wrong displayed case");
      check(cells[4] === row.metadata.coordinate_system && cells[3] === row.metadata.location, "wrong displayed axes");
      list.push(ordinal);
      if (row.entity_ref === "b" && row.kind === "global_nodal_displacement_y") {
        result.measurements.push({value:row.value, unit:row.unit, shown:cells[6], symbol:cells[7], id:row.id});
      }
    }
    result.pages.push({count:drawn.length, digest:await digest(drawn), ordinals:list});
    query.offset += drawn.length;
    if (query.offset >= result.total) break;
    await press("Next");
  }
  await call("native_smoke_choose", {path:plan.chosen});
  result.message = await read("CSV save", {click:"Save CSV"});
  result.after = await call("native_smoke_clear_choices");
  report.table = result;
}

const [directory, scenario] = process.argv.slice(2);
const build = JSON.parse(readFileSync(0,"utf8"));
assert.ok(["inclined", "cantilever", "guarded", "spaced"].includes(scenario));
const reference = scenario === "inclined";
const entry = new URL("./real-window/steps/DEL-07-01/" + (reference ? "inclined" : "cantilever") + ".json", import.meta.url);
const {setup,steps} = JSON.parse(readFileSync(entry));
const guarded = {guarded:"-N1", spaced:"-N  1"}[scenario];
if (guarded) {
  const anchors = setup.filter(change => change.arguments.values.family === "anchor");
  assert.equal(anchors.length, 1);
  assert.equal(anchors[0].arguments.target, "fixed");
  assert.equal(anchors[0].arguments.values.node, "a");
  anchors[0].arguments.target = guarded;
}
const start = reference ? steps : steps.slice(0,3);
const {home,tmpdir} = createThrowawayHome(directory);
const chosen = join(home,"Downloads","Beam Δ.csv");
const plan = { window:"product", head:build.head, nonce:newNonce(), launch:1, ending:"quit", discard:true,
  setup, steps:start.map(actionOf), reference, guarded, chosen, refused:join(home,"Downloads","refused.csv") };
const {path:app} = installProduct(build, directory);
const original = readFileSync(productDriver(directory),"utf8");
const marker = "report.completed = report.steps.length === plan.steps.length && report.steps.every((s) => !s.error);";
assert.equal(original.split(marker).length,2);
const module = "(fetch) => { let sequence = 0; return " + callTool.toString() + "; }";
const extra = "if(report.completed) await (" + observe.toString() + ")({ call, perform, plan, report, session }, " + module + ");";
const driver = join(directory,"table-driver.js");
writeFileSync(driver, original.replace(marker, () => marker + "\n" + extra),{flag:"wx"});
const {report,pid,failures} = await judgedLaunch({app,home,tmpdir,driver,plan,reportPath:join(directory,"report.json")});
assert.deepEqual(failures,[],JSON.stringify([failures,report?.error,report?.steps?.map(s=>s.error)]));
assert.deepEqual(productFailures(plan, report, pid), []);
challenge(plan,report,pid);
for (const [i, step] of start.entries()) {
  const check = judgeRead(step, report.steps[i],pid,[]);
  assert.ok(check.passed, step.id + " " + check.reason);
}
if (reference) {
  assert.deepEqual(readdirSync(join(home,"Downloads")),[]);
  assert.equal(report.table.identity.solve,report.steps[0].solve.job);
  assert.equal(report.table.identity.revision,report.opened);
  assert.equal(report.table.identity.state,report.table.state);
  writeFileSync(join(directory,"table.json"),JSON.stringify(report.table),{flag:"wx"});
} else {
  assert.deepEqual(readdirSync(join(home,"Downloads")),["Beam Δ.csv"]);
  assert.equal(report.table.identity.solve,report.steps[0].solve.job);
  assert.equal(report.table.identity.revision,report.opened);
  assert.equal(report.table.identity.state,report.table.state);
  assert.equal(report.table.assistantSelection,null);
  assert.match(report.table.refused,/Unknown or unavailable/);
  assert.equal(report.table.untaken,1);
  assert.equal(report.table.after,0);
  writeFileSync(join(directory,"table.json"),JSON.stringify({file:chosen,...report.table}),{flag:"wx"});
}
