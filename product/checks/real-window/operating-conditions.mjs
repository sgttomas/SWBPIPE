import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const file = "steps/DEL-10-05/operating-conditions.json";
const plan = JSON.parse(readFileSync(new URL(file,import.meta.url)));
const person = {author:"person",origin:{kind:"entered"},pending:false};
const entered = value => ({entered:{value,source:person}});
const quantity = (value,unit) => ({value,unit});
const fields = (doc,id) => doc.records.find(row=>row.id===id).fields;

function row(kind,id,values) {
  const entries=Object.entries(values).map(([key,value])=>[key,entered(value)]);
  return {kind,id,source:person,fields:Object.fromEntries(entries)};
}

// Why: The native state identifies the entire canonical IF-02 document, including unchanged siblings.
function stateOf(document) {
  const text=JSON.stringify(document,(_,value)=>
    value && typeof value==="object" && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(key=>[key,value[key]]))
      : value);
  return createHash("sha256").update(text).digest("hex");
}

function opening() {
  const document={schema_version:"1.0.0",project:row("project","project",{}),records:[]};
  const kinds={create_material:"material",create_section:"section",create_node:"node",
    connect_pipe_run:"pipe",create_support:"support",create_load_case:"case"};
  const changes=plan.setup.map(({id,operation,arguments:{target,values,position}})=>{
    if (operation==="set_model_setting") {
      assert.equal(target,"project");
      Object.assign(document.project.fields,row("project",target,values).fields);
    } else {
      assert.ok(kinds[operation],operation);
      assert.equal(position,document.records.length);
      document.records.push(row(kinds[operation],target,values));
    }
    return {id,operation,target};
  });
  return {document,changes};
}

function check(actions) {
  const {document,changes}=opening();
  const documents={model:true,pack:false};
  const history=[{step:1,applied:true,author:"person",request:"fixture",scope:null,documents,changes}];
  const byId=new Map(actions.map((a,i)=>[a.id,i]));
  let revision=2, count=0;
  function expect(id,expected) {
    const index=byId.get(id+"-model");
    const model=actions[index].tool, log=actions[byId.get(id+"-history")].tool;
    assert.equal(model.name,"read_model");
    assert.equal(log.name,"read_history");
    assert.equal(model.result.revision,revision,id);
    assert.deepEqual(model.result.document,expected,id+" document");
    assert.equal(model.result.state,stateOf(expected),id+" state");
    assert.equal(log.result.model,revision,id);
    assert.equal(log.result.pack,1,id+" pack revision");
    assert.deepEqual(log.result.steps,history,id+" history");
    if (id.endsWith("-before")) {
      assert.equal(actions[index+1].id,id.replace(/-before$/,"-commit"));
    } else if (id!=="initial") {
      assert.equal(actions[index-1].id,id);
    }
    count++;
  }
  expect("initial",document);
  function edit(name,operation,target,apply) {
    const before=structuredClone(document);
    expect(name+"-before",before);
    apply();
    const step={step:history.length+1,applied:true,author:"person",request:"window",scope:null,documents,
      changes:[{id:"entry-0",operation,target}]};
    history.push(step);
    for (const phase of ["commit","undo","redo"]) {
      revision++;
      step.applied=phase!=="undo";
      expect(name+"-"+phase,step.applied ? document : before);
    }
  }
  for (const id of ["circulate","flush"]) {
    edit(id,"create_load_case",id,()=>document.records.push(row("case",id,{
      category:"Operating",loads:[],pressure_regions:[]
    })));
  }
  function condition(id,name,loadCase,temperature,pressure,contents,density) {
    edit(id,"create_condition_set",id,()=>document.records.push(row("condition",id,{name})));
    const assignment=id+"-outlet";
    edit(assignment,"assign_condition_set",assignment,()=>document.records.push(row("operating_values",assignment,{
      condition:id,element:"outlet",temperature,pressure,contents_name:contents,contents_density:density
    })));
    edit(loadCase+"-use","set_load_case_condition_use",loadCase,()=>{
      for (const key of ["temperature_condition","pressure_condition","contents_condition"]) {
        fields(document,loadCase)[key]=entered(id);
      }
    });
  }
  condition("hot","Hot run","circulate",quantity(257,"degF"),quantity(150,"psi"),"Oil",quantity(0.031,"lb/in^3"));
  condition("cold","Cold run","flush",quantity(14,"degC"),quantity(620,"kPa"),"Brine",quantity(1045,"kg/m^3"));
  for (const [id,key,value] of [["draw","force_z",quantity(-46.75,"lbf")],["torque","moment_y",quantity(3.625,"kN*m")]]) {
    edit(id,"create_primitive_load",id,()=>{
      fields(document,"circulate").loads.entered.value.push(id);
      document.records.push(row("point_load",id,{node:"c",axes:"model",[key]:value}));
    });
  }
  assert.equal(actions.filter(a=>a.tool?.name==="read_model").length,count);
  assert.equal(actions.filter(a=>a.tool?.name==="read_history").length,count);
  return count;
}

export function checkOperatingSteps(steps) {
  assert.deepEqual(steps.map(s=>s.id),plan.steps.map(s=>s.id),"operating-conditions steps");
  for (const [i,{id,read,expect}] of plan.steps.entries()) {
    const step=steps[i];
    assert.equal(step.status,"passed",id);
    assert.equal(step.falsified,"failed",id);
    assert.deepEqual(step.observed,[{label:read,value:expect,expected:expect,falsified:"failed"}],id+" reading");
  }
}

export function verifyOperatingConditions(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(l=>l.file===file);
  assert.equal(launches.length,1,"operating-conditions launch");
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(s=>s.file===file);
  checkOperatingSteps(steps);
  assert.deepEqual(actions.map(a=>a.id),steps.map(s=>s.id));
  const count=check(actions);
  function reject(id,alter) {
    const index=actions.findIndex(a=>a.id===id);
    const changed=structuredClone(actions[index]);
    alter(changed.tool.result);
    assert.throws(()=>check(actions.with(index,changed)),error=>error instanceof assert.AssertionError &&
      error.message.startsWith(id.replace(/-(model|history)$/,"")));
  }
  const corrupt=(id,target,edit)=>reject(id+"-model",r=>edit(fields(r.document,target)));
  corrupt("cold-outlet-commit","hot-outlet",f=>{f.temperature.entered.value.unit="degC";});
  corrupt("flush-use-undo","circulate",f=>{f.contents_condition.entered.value="cold";});
  corrupt("flush-use-redo","flush",f=>{f.pressure_condition.entered.value="hot";});
  corrupt("draw-before","spare",f=>{f.loads.entered.value.push("draw");});
  corrupt("draw-commit","draw",f=>{f.force_z.entered.value.value=46.75;});
  corrupt("torque-undo","draw",f=>{f.force_z.entered.value.unit="N";});
  corrupt("torque-redo","torque",f=>{f.moment_y.entered.value.unit="N*m";});
  corrupt("torque-redo","cold-outlet",f=>{f.contents_density.entered.source.pending=true;});
  reject("hot-outlet-undo-history",r=>{r.steps.at(-1).applied=true;});
  reject("torque-undo-history",r=>{r.pack=2;});
  reject("torque-redo-history",r=>{r.steps[1].changes[0].target="flush";});
  return count;
}
