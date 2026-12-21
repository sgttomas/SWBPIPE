import assert from "node:assert/strict";
import {readFileSync, writeFileSync} from "node:fs";
import {join} from "node:path";
import {test} from "node:test";

const load = model => model.records.find(row => row.kind === "point_load" && row.id === "pull");
const current = model => load(model).fields.force_y.entered;

function shared(model) {
  const record = structuredClone(model.records.find(row => row.kind === "case" && row.id === "tip-load"));
  assert.deepEqual(record.fields.loads.entered.value, ["pull"]);
  record.id = "reserve";
  model.records.push(record);
  const other = structuredClone(load(model));
  other.id = "same-value";
  const separate = structuredClone(record);
  separate.id = "separate";
  separate.fields.loads.entered.value = [other.id];
  model.records.push(other, separate);
  for (const axis of ["force_y","force_z"]) {
    load(model).fields[axis].entered.source = {author:"assistant", pending:true,
      origin:{kind:"entered_by_assistant"}, note:"Invented " + axis};
  }
}

function correction(model) {
  const after = structuredClone(model);
  current(after).value = {value:-0.625, unit:"kN"};
  current(after).source = {author:"person", pending:false, origin:{kind:"entered"}};
  return after;
}

function check(model, results) {
  const changed = correction(model);
  for (const [id, revision, document, other] of [
    ["initial",2,model,"reserve"], ["edit",2,model,"reserve"],
    ["apply",3,changed,"reserve"], ["undo",4,model,"reserve"],
    ["redo",5,changed,"reserve"], ["second",5,changed,"tip-load"], ["sibling",5,changed,"tip-load"],
  ]) {
    const row = results.find(step => step.id === "shared-" + id);
    assert.deepEqual(row.sharing, ["Also used in " + other], id);
    assert.deepEqual(row.impact,id === "edit" ? ["This change updates pull in tip-load, reserve."] : [],id);
    const marked = document === model ? ["Y","Z"] : ["Z"];
    assert.deepEqual(row.marked, marked.map(axis=>["pull · Force " + axis,"Assistant entry · pending"]), id);
    assert.deepEqual(row.native, {revision, document}, id);
    assert.equal(row.history.steps.length, revision === 2 ? 0 : 1, id);
    if (revision > 2) assert.equal(row.history.steps[0].applied, revision !== 4, id);
  }
}

export async function checkSharedLoad(work, run, runner) {
  const {choices} = await import("../../../checks/real-window/choices.mjs");
  const fixture = "Shared load.json";
  const model = JSON.parse(readFileSync(join(work,"product/app/tests/fixtures/supplied-model.json"),"utf8"));
  shared(model);
  writeFileSync(join(work,fixture),JSON.stringify(model),{flag:"wx"});
  const steps = [];
  const add = (id,read,expect,action={}) => steps.push({id:"shared-"+id,read,expect,...action});
  const label = "pull · Force Y";
  add("menu","Revision","1",{click:"Panels"});
  add("files","Revision","1",{click:"Model file"});
  add("open","Revision","2",{click:"Open model",choose:{fixture}});
  add("close","Revision","2",{click:"Close panel"});
  add("items","Revision","2",{click:"Panels"});
  add("cases","Case tip-load","pull",{click:"Cases and loads"});
  add("initial",label,"1000 N",{click:"Inspect loads in tip-load"});
  add("edit","New value","",{click:"Edit "+label});
  add("empty","New unit","Choose…");
  add("value","New value","-0.625",{enter:{label:"New value",text:"-0.625"}});
  add("unit","New unit","kN",{select:{label:"New unit",text:"kN"}});
  add("apply",label,"-0.625 kN",{click:"Apply change"});
  add("before-undo","Revision","3",{click:"Commands"});
  add("undo",label,"1000 N",{click:"Undo"});
  add("before-redo","Revision","4",{click:"Commands"});
  add("redo",label,"-0.625 kN",{click:"Redo"});
  add("back","Case reserve","pull",{click:"Back to cases"});
  add("second",label,"-0.625 kN",{click:"Inspect loads in reserve"});
  add("sibling","pull · Force Z","-400 N");
  const {report,pid} = await run("shared load",undefined,steps,home=>choices(home,work,steps));
  for (const [i,step] of steps.entries()) {
    const result = runner.judgeRead(step,report.steps[i],pid,[]);
    assert.ok(result.passed && result.falsified==="failed",step.id+" "+result.reason);
  }
  check(model,report.steps);
  const silent = structuredClone(report.steps);
  silent.find(row=>row.id==="shared-edit").impact = [];
  assert.throws(()=>check(model,silent),assert.AssertionError);
  for (const change of [
    row => { row.sharing=[]; },
    row => { row.marked=[]; },
    row => { current(row.native.document).value.unit="kN"; },
    row => { row.native.document.records.find(item=>item.id==="reserve").fields.loads.entered.value=[]; },
    row => { load(row.native.document).fields.force_z.entered.source.note="Lost"; },
    row => { row.native.document.records.find(item=>item.id==="same-value").fields.force_y.entered.value.value=-625; },
    row => { row.history.steps[0].applied=true; },
  ]) {
    const trial = structuredClone(report.steps);
    change(trial.find(entry=>entry.id==="shared-undo"));
    assert.throws(()=>check(model,trial),assert.AssertionError);
  }
  console.log("Checked a shared load through correction, undo and redo in both cases");
}

if (import.meta.main) test("both cases must refer to the original load", () => {
  const record = {kind:"case",id:"tip-load",fields:{loads:{entered:{value:["other"]}}}};
  assert.throws(()=>shared({records:[record]}),assert.AssertionError);
});
