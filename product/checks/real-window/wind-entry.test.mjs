import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {checkWindOpening,checkWindSteps,verifyWindWindow} from "./wind-entry.mjs";

const read = path => JSON.parse(readFileSync(new URL(path,import.meta.url)));
const plan = name => read("./steps/DEL-10-05/"+name+".json");
const person={author:"person",origin:{kind:"entered"},pending:false};
const entered=value=>({entered:{value,source:person}});

test("another product launch cannot replace the wind comparison",()=>{
  for (const launches of [[],[{file:"steps/DEL-10-05/seismic-entry.json"}]]) {
    assert.throws(()=>verifyWindWindow({window:"product",launches,steps:[]}),/wind-entry launch/);
  }
});

test("every shown wind reading must match its own label, declared value and falsification",()=>{
  for (const [name,id] of [["wind-profile-reference","named-up"],["wind-entry","signed-up"],
    ["wind-members","valid-span-pipe"],["wind-profile-reference","review-low-speed"],
    ["wind-profile-reference","restored-mark"],["wind-profile-reference","replacement-number"]]) {
    const steps=plan(name).steps.map(({id,read,expect,items,requirements})=>({
      id,items,requirements,status:"passed",falsified:"failed",
      observed:[{label:read,value:expect,expected:expect,falsified:"failed"}]
    }));
    checkWindSteps(name,steps);
    for (const patch of [{value:"+X",expected:"+X"},{label:"other"},{falsified:"passed"}]) {
      const altered=structuredClone(steps);
      Object.assign(altered.find(s=>s.id===id).observed[0],patch);
      assert.throws(()=>checkWindSteps(name,altered),new RegExp(id+" reading"));
    }
    assert.throws(()=>checkWindSteps(name,steps.filter(s=>s.id!==id)),/steps/);
  }
});

test("the chosen profile fixture leaves up absent and preserves every entered level",()=>{
  const document=read("../../app/tests/fixtures/entry-choices.json");
  const model={document,revision:2,state:"8232e43adeedc745f8c744a451833a5060d210d7a1e23f2e45bda0a9f94c7002"};
  const check=()=>checkWindOpening("wind-profile-reference",{model,history:{model:2,pack:1,steps:[]}});
  check();
  document.project.fields.up=entered("+Z");
  assert.throws(check,/opening document/);
  delete document.project.fields.up;
  document.records.find(row=>row.id==="base-wind").fields.elevation.entered.value.value=4;
  assert.throws(check,/opening document/);
});

test("the initial solve belongs to the declared wind-free input before a load or span is added",()=>{
  const {setup}=plan("wind-entry");
  const kinds=["material","section","node","node","node","pipe","pipe","support","case","case","point_load","point_load"];
  function row(kind,id,values) {
    return {id,kind,source:person,fields:Object.fromEntries(Object.entries(values).map(([k,v])=>[k,entered(v)]))};
  }
  const project=row("project","project",{up:"+Z",pressure_treatment:"exact_pressure_v3",shear_model:"euler_bernoulli"});
  const records=setup.slice(3).map(({arguments:{target,values}},i)=>row(kinds[i],target,values));
  records[8].fields.loads=entered(["base"]);
  records[9].fields.loads=entered(["tip"]);
  const changes=setup.map(({id,operation,arguments:{target}})=>({id,operation,target}));
  const step={step:1,applied:true,changes,author:"person",request:"fixture",scope:null,documents:{model:true,pack:false}};
  const state="631af9fe2247252dd6eaee0f22af66b4bc96ddd66695eb143c66a87863a8a1f1";
  const model={revision:2,document:{project,records,schema_version:"1.0.0"},state};
  const reading={model,history:{model:2,pack:1,steps:[step]}};
  const status={id:"first",current:true,revision:2,phase:"completed"};
  const native={...status,status,available:true,modelState:state,solved:2};
  const check=()=>checkWindOpening("wind-entry",reading,{job:"first",outcome:"Completed",native});
  check();
  assert.throws(()=>checkWindOpening("wind-entry",reading),/initial wind-free solve/);
  for (const patch of [{modelState:"0".repeat(64)},{available:false},{revision:3},{id:"second"}]) {
    assert.throws(()=>checkWindOpening("wind-entry",reading,{job:"first",outcome:"Completed",native:{...native,...patch}}),
      assert.AssertionError);
  }
  project.fields.up=entered("-Z");
  assert.throws(check,/opening document/);
  project.fields.up=entered("+Z");
  changes.pop();
  assert.throws(check,/opening history/);
});
