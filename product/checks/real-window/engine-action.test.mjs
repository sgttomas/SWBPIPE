import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";
import assert from "node:assert/strict";
import { test } from "node:test";
import { actionOf } from "./run.mjs";
import { engineAnswer } from "./engine-action.mjs";
import { productFailures, challenge } from "./product.mjs";

const identity={title:"SWBPIPE",capabilities:["read_capabilities","add","read_record","save_model","undo"]};
const key={session:"window",request:"entry",sequence:1};
const before={revision:3,state:"a".repeat(64)};
const after={revision:4,state:"b".repeat(64)};
const edit={tool:"add",via:"engine",arguments:{id:"add-1",expected:{model:3},request:"entry",arguments:{target:"tip"}}};
const proof={effect:"change",fields:{"changes.0.operation":"add","model":4}};
const report={route:"engine",key,started:key,ended:key,name:"add",input:edit.arguments,before,after,visible:after,
  events:[{event:"change",model:4,request:"entry",author:"assistant",operation:"add"}],
  result:{model:4,changes:[{operation:"add",request:"entry",author:"assistant"}]},refusal:null};

test("the Engine receipt must start the job displayed by this window without editing the model", () => {
  const input = {...edit.arguments, arguments:{mode:"sparse_interactive"}};
  const call = {via:"engine", tool:"solve", arguments:input};
  const toolCheck = {effect:"solve", fields:{state:"queued"}};
  const plan = {steps:[{id:"run", call, toolCheck, solve:{}}]};
  const tool = {...report, name:"solve", input, after:before, visible:before, events:[],
    result:{job_id:"job", revision:3, state:"queued", resource:{received:false}}};
  const status = {id:"job", revision:3, current:true, phase:"completed"};
  const native = {...status, status, solved:3, worker:45, available:true, progress:[{revision:3,state:"queued"}]};
  const solve = {job:"job", native, revision:"3", progress:["Queued"], outcome:"Completed",
    panel:"Job job\nQueued\nOutcome for job\nCompleted"};
  const good = {identity:{...identity,capabilities:[...identity.capabilities,"solve"]},steps:[{id:"run",tool,solve}]};
  assert.deepEqual(productFailures(plan,good,40),[]);
  challenge(plan,good,40);
  assert.equal(engineAnswer(plan.steps[0],tool,"job",solve),false);
  for (const change of [s=>{s.tool.result.job_id="other";},s=>{s.tool.result.revision=2;},
    s=>{s.tool.events=report.events;},s=>{s.tool.result.resource.received=true;},
    s=>{s.solve.panel += "\nNumerical standing";},
    s=>{s.solve.native.progress[0].state="running";s.solve.progress[0]="Running";}]) {
    const bad = structuredClone(good);
    change(bad.steps[0]);
    assert.ok(productFailures(plan,bad,40).length);
  }
});

test("a value from the preceding job at the same revision cannot stand in for the selected result", () => {
  const input = {...edit.arguments, arguments:{solve:"@last",revision:3}};
  const call = {via:"engine", tool:"read_view_array", arguments:input};
  const step = {call, read:"Shown value", toolCheck:{effect:"read", fields:{current:true}}};
  const sent = {...input,arguments:{...input.arguments,solve:"second"}};
  const tool = {...report,name:call.tool,input:sent,after:before,visible:before,events:[],tableJob:"second",
    result:{current:true,identity:{...before,solve:"second"}}};
  assert.ok(engineAnswer(step, tool, "second"));
  for (const tableJob of ["first", undefined]) {
    assert.equal(engineAnswer(step, {...tool,tableJob}, "second"),false);
  }
  assert.equal(engineAnswer(step, tool, "first"),false);
  tool.result.identity.solve = "first";
  assert.equal(engineAnswer(step, tool, "second"),false);
});

function exercise(call,toolCheck,tool) {
  const step={id:"item",call,toolCheck,read:"Revision",expect:"4"};
  const plan={steps:[step]};
  const good={identity,steps:[{id:"item",tool}]};
  assert.equal(actionOf(step).toolCheck,undefined);
  assert.deepEqual(productFailures(plan,good,40),[]);
  challenge(plan,good,40);
  return bad=>{
    const trial=structuredClone(good);
    bad(trial.steps[0].tool);
    assert.ok(productFailures(plan,trial,40).some(item=>item.includes("PRODUCT-TOOL")));
  };
}

test("a real Engine change needs the exact call, the native event, and the same visible revision",()=>{
  const reject=exercise(edit,proof,report);
  for(const change of [t=>{t.route="interim";},t=>{t.input.arguments.target="wrong";},
    t=>{t.events=[];},t=>{t.key.request="other";},t=>{t.key.sequence=0;},
    t=>{t.after.state=before.state;},t=>{t.events[0].author="person";},
    t=>{t.result.changes[0].operation="other";},t=>{t.result.model=5;},
    t=>{t.started=null;},t=>{t.ended=null;},t=>{t.visible={...after,revision:5};}]) reject(change);
});

test("reads and refusals preserve the model, while undo needs the assistant's history event",()=>{
  const observation={...report,name:"read_record",after:before,visible:before,events:[],result:{...before,record:{id:"tip"}}};
  const read=exercise({...edit,tool:"read_record"},{effect:"read",fields:{"record.id":"tip"}},observation);
  read(t=>{t.result.record.id="elsewhere";});
  read(t=>{t.result.state=after.state;});
  read(t=>{t.after={...after};t.visible=t.after;});
  const denied=exercise({...edit,tool:"save_model"},{effect:"refused",fields:{reason:"unknown_tool"}},
    {...observation,name:"save_model",result:null,refusal:{reason:"unknown_tool"}});
  denied(t=>{t.refusal.reason="unavailable";});
  denied(t=>{t.events=report.events;});
  const undo=exercise({...edit,tool:"undo"},{effect:"history",fields:{model:4}},
    {...report,name:"undo",result:{model:4,event:"history",movement:{request:"entry",author:"assistant",redo:false}},
      events:[{event:"history",author:"assistant",request:"entry",model:4,redo:false}]});
  undo(t=>{t.events[0].redo=true;});
  undo(t=>{t.events[0].request="other";});
  undo(t=>{t.result.movement.author="person";});
});

test("only the current declared edit of a kept field proves a kept refusal", () => {
  const {name} = JSON.parse(readFileSync(new URL("../../crates/operations/declarations/find_and_change.json", import.meta.url)));
  const run = {range:["tip"], field:"kept.TAG", find:"07 A", replace:"other"};
  const input = {...edit.arguments, arguments:{target:"tip",run}};
  const call = {...edit,tool:name,arguments:input};
  const refusal = {reason:"kept_attribute"};
  const step = {call,toolCheck:{effect:"refused",fields:refusal}};
  const tool = {...report,name,input,after:before,visible:before,events:[],result:null,refusal};
  const check = (sent, actual=tool, proof=step.toolCheck) =>
    engineAnswer({call:sent,toolCheck:proof},actual);
  const revise = (request) => check({...call,arguments:request},{...tool,input:request});
  const attempt = (values) => revise({...input,arguments:{target:"tip",run:values}});
  assert.ok(check(call));
  assert.ok(attempt({...run,field:"kept",find:"absent"}));
  assert.ok(attempt({...run,field:"kept[0].bytes"}));
  for (const field of ["name","keptish","kept.","kept[","notes.kept",null]) {
    assert.equal(attempt({...run,field}),false);
  }
  for (const values of [{...run,range:["wrong"]},{...run,find:null},{...run,handler:"other"},
    {field:run.field,range:run.range,find:run.find}]) assert.equal(attempt(values),false);
  for (const expected of [{model:2},{model:4},{model:3,pack:1}]) assert.equal(revise({...input,expected}),false);
  assert.equal(check({...call,tool:"add"},{...tool,name:"add"}),false);
  assert.equal(check({...call,via:"window"}),false);
  for (const change of [{route:"window"},{name:"add"},{input:edit.arguments},{events:report.events},
    {result:{}},{visible:after},{after,visible:after},{started:null},{ended:null},
    {key:{...key,sequence:0}},{key:{...key,request:"other"}},{refusal:{reason:"stale"}},
    {refusal:{reason:"unknown_tool"}},{refusal:{reason:"other"}},{refusal:{...refusal,extra:true}}]) {
    assert.equal(check(call,{...tool,...change}),false);
  }
  for (const fields of [{extra:true},{...refusal,extra:true}]) {
    assert.equal(check(call,{...tool,refusal:{...refusal,extra:true}},{...step.toolCheck,fields}),false);
  }
});

test("history array counts are exact, own properties and use canonical indexes",()=>{
  const call={...edit,tool:"read_history"};
  const receipt={...report,name:call.tool,after:before,visible:before,events:[],
    result:{steps:[{changes:[]}],text:"abc",object:{length:"long"}}};
  const read=fields=>engineAnswer({call,toolCheck:{effect:"read",fields}},receipt);
  assert.ok(read({"steps.length":1,"steps.0.changes.length":0,"object.length":"long"}));
  for(const [path,value] of [["steps.length",0],["steps.length",true],["steps.length","1"],
    ["steps.00.changes.length",0],["steps.1.changes.length",0],["steps.0.length",1],
    ["text.length",3],["steps.length.length",1],["steps.__proto__.length",0]]) {
    assert.equal(read({[path]:value}),false,path);
  }
});

test("only the assistant's unchanged pending confirmation can keep the model hash",()=>{
  const name=JSON.parse(readFileSync(new URL("../../crates/operations/declarations/confirm_value.json",import.meta.url))).name;
  const input={...edit.arguments,arguments:{target:"tip",field:"name"}};
  const entry={value:"Tip",source:{author:"assistant",pending:true,origin:{kind:"entered_by_assistant"}}};
  const snapshot={record:{id:"tip",fields:{name:{entered:entry}}}};
  const change={...report.result.changes[0],operation:name,target:"tip",entries:{name:entry},
    records:[{before:snapshot,after:structuredClone(snapshot)}]};
  const next={...after,state:before.state};
  const actual={...report,name,input,after:next,visible:next,events:[{...report.events[0],operation:name,change:structuredClone(change)}],
    result:{model:4,changes:[change]}};
  const plan={call:{...edit,tool:name,arguments:input},toolCheck:{effect:"change",fields:{model:4}}};
  assert.ok(engineAnswer(plan,actual));
  for (const mutate of [
    t=>{t.events[0].change.target="other";}, t=>{t.events[0].author="person";},
    t=>{t.after.state=after.state;},t=>{t.result.changes[0].records[0].after.record.fields.name.entered.source.pending=false;},
    t=>{t.result.changes[0].entries.name.source.author="person";},
    t=>{t.result.changes[0].entries.name.source.confirmation={by:"person"};}
  ]) {
    const bad=structuredClone(actual);
    mutate(bad);
    if(isDeepStrictEqual(bad.events,actual.events)) bad.events[0].change=structuredClone(bad.result.changes[0]);
    assert.equal(engineAnswer(plan,bad),false);
  }
});

test("a reduced command list needs the corresponding declaration only for the evidence it checks", async t => {
  const root = mkdtempSync(join(tmpdir(), "window-operations-"));
  t.after(() => rmSync(root, {recursive:true, force:true}));
  const folder = join(root, "checks", "real-window");
  mkdirSync(folder, {recursive:true});
  const target = join(folder, "engine-action.mjs");
  copyFileSync(new URL("./engine-action.mjs", import.meta.url), target);
  const {engineAnswer: verify} = await import(pathToFileURL(target).href);
  assert.ok(verify({call:edit, toolCheck:proof}, report));
  const name = JSON.parse(readFileSync(new URL("../../crates/operations/declarations/confirm_value.json", import.meta.url))).name;
  const trial = () => verify({call:{...edit, tool:name}, toolCheck:{effect:"change",fields:{model:4}}}, {...report,name});
  assert.throws(trial, {code:"ENOENT"});
  const files = join(root, "crates", "operations", "declarations");
  mkdirSync(files, {recursive:true});
  writeFileSync(join(files, name + ".json"), JSON.stringify({name,effect:{action:"modify"}}));
  assert.throws(trial, /Invalid confirmation declaration/);
  const replacement = JSON.parse(readFileSync(new URL("../../crates/operations/declarations/find_and_change.json", import.meta.url)));
  const call = {...edit,tool:replacement.name,arguments:{...edit.arguments,arguments:replacement.example}};
  const refusal = {reason:"kept_attribute"};
  const refused = () => verify({call,toolCheck:{effect:"refused",fields:refusal}},
    {...report,name:call.tool,input:call.arguments,after:before,visible:before,events:[],result:null,refusal});
  assert.throws(refused, {code:"ENOENT"});
  for (const wrong of [{...replacement,name:"other"},{...replacement,effect:{action:"expand",fields:["field"]}}]) {
    writeFileSync(join(files, call.tool + ".json"), JSON.stringify(wrong));
    assert.throws(refused, /Invalid replacement declaration/);
  }
});
