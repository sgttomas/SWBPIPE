import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";

const file="steps/DEL-10-05/weight-existing-case.json";
const plan=JSON.parse(readFileSync(new URL(file,import.meta.url)));
const person={author:"person",pending:false,origin:{kind:"entered"}};
const assistant={author:"assistant",pending:true,origin:{kind:"entered_by_assistant"}};
const target="working, 2", member="outlet, B";
const q=(value,unit)=>({value,unit});
const fields=(doc,id)=>doc.records.find(row=>row.id===id).fields;
const entered=(value,source)=>({entered:{source,value}});
const entries=(values,source)=>Object.fromEntries(Object.entries(values).map(([k,v])=>[k,entered(v,source)]));
const record=(kind,id,values,source)=>({kind,id,source,fields:entries(values,source)});
const documents={model:true,pack:false};

// Why: This fixture uses ASCII keys and finite quantities, so sorting its keys reproduces the native state hash.
function stateOf(doc) {
  const text=JSON.stringify(doc,(_,v)=>v && typeof v==="object" && !Array.isArray(v)
    ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])) : v);
  return createHash("sha256").update(text).digest("hex");
}

function opening() {
  const doc={schema_version:"1.0.0",project:record("project","project",{},person),records:[]};
  const kinds={create_material:"material",create_section:"section",create_node:"node",connect_pipe_run:"pipe",
    create_support:"support",create_load_case:"case",create_primitive_load:"point_load"};
  const changes=plan.setup.map(({id,operation,arguments:args})=>{
    const {position,target,values}=args;
    if (operation==="set_model_setting") {
      assert.equal(target,doc.project.id);
      Object.assign(doc.project.fields,entries(values,person));
    } else {
      assert.ok(kinds[operation],operation);
      assert.equal(position,doc.records.length);
      doc.records.push(record(kinds[operation],target,structuredClone(values),person));
      if (args.case) fields(doc,args.case).loads.entered.value.push(target);
    }
    return {id,operation,target};
  });
  assert.deepEqual(fields(doc,target).loads,entered(["tip"],person));
  assert.deepEqual(fields(doc,"standby").loads,entered(["base"],person));
  return {doc,history:[{step:1,applied:true,author:"person",request:"fixture",scope:null,documents,changes}]};
}

export function checkWeightReadings(steps) {
  assert.deepEqual(steps.map(s=>s.id),plan.steps.map(s=>s.id),"weight steps");
  for (const [i,{id,read,expect,items,requirements}] of plan.steps.entries()) {
    const step=steps[i];
    assert.equal(step.status,"passed",id);
    assert.equal(step.falsified,"failed",id);
    assert.deepEqual(step.items,items,id);
    assert.deepEqual(step.requirements,requirements,id);
    assert.deepEqual(step.observed,[{label:read,value:expect,expected:expect,falsified:"failed"}],id+" reading");
  }
}

function compare(actions) {
  const {doc,history}=opening();
  const byId=new Map(actions.map((action,index)=>[action.id,index]));
  const action=id=>actions[byId.get(id)];
  let revision=2, count=0;
  function expect(id,expected=doc) {
    const i=byId.get(id+"-model");
    const model=actions[i].tool, log=actions[i+1].tool;
    assert.equal(model.name,"read_model");
    assert.equal(actions[i+1].id,id+"-history");
    assert.equal(log.name,"read_history");
    assert.equal(model.result.revision,revision,id+" revision");
    assert.deepEqual(model.result.document,expected,id+" document");
    assert.equal(model.result.state,stateOf(expected),id+" state");
    assert.deepEqual(log.result,{model:revision,pack:1,steps:history},id+" history");
    if (id.endsWith("-before")) assert.equal(actions[i+2].id,id.replace("-before","-commit"));
    if (/-(commit|undo|redo)$/.test(id)) assert.equal(actions[i-1].id,id);
    count++;
  }
  function commit(id,operation,target) {
    const tool=action(id).tool;
    const personal=id==="person-commit";
    assert.equal(tool?.name,personal ? undefined : operation,id);
    history.push({step:history.length+1,applied:true,author:personal ? "person" : "assistant",
      request:personal ? "window" : "weight-"+id,scope:personal ? null : {session:"window",sequence:tool.key.sequence},
      documents,changes:[{id:personal ? "entry-0" : id,operation,target}]});
    revision++;
  }
  expect("opening");
  Object.assign(fields(doc,member),entries({lining_thickness:q(3,"mm"),lining_density:q(880,"kg/m^3"),
    coating_thickness:q(0.125,"in"),coating_density:q(0.032,"lb/in^3"),entered_weight:q(5,"lb/ft")},assistant));
  commit("layers-entered","set_field",member);
  expect("marked");
  Object.assign(fields(doc,member),entries({bare_basis:"entered",conversion_basis:"mass_per_length",
    conversion_gravity:q(9.75,"m/s^2")},assistant));
  commit("basis-chosen","choose_bare_weight",member);
  expect("basis");
  expect("blank");
  doc.records.push(record("support_choice","locked",{case:target,support:"spring-a",behaviour:"locked"},assistant));
  commit("support-chosen","create_support_choice","locked");
  expect("support");
  assert.equal(action("stale").tool.refusal.reason,"stale");
  expect("unchanged");
  expect("negative");
  expect("duplicate");

  // Why: Only the new action and the case's load list acquire the new source.
  for (const source of [person,assistant]) {
    const actor=source.author;
    expect(actor+"-before");
    const next=structuredClone(doc);
    fields(next,target).loads=entered(["tip","layers"],source);
    next.records.push(record("weight_load","layers",{elements:[member],parts:["pipe","lining","coating"],
      gravity:q(9.63,"m/s^2")},source));
    commit(actor+"-commit","create_primitive_load","layers");
    expect(actor+"-commit",next);
    for (const op of ["undo","redo"]) {
      const id=actor+"-"+op;
      assert.equal(action(id).tool?.name,source===assistant ? op : undefined,id);
      history.at(-1).applied=op==="redo";
      revision++;
      expect(id,op==="undo" ? doc : next);
    }
    if (source===person) {
      // Why: Both actors start from the same model. History retains the inactive personal edit.
      history.at(-1).applied=false;
      revision++;
    }
  }
  return count;
}

export function verifyExistingCaseWeight(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(launch=>launch.file===file);
  assert.equal(launches.length,1,"weight-existing-case launch");
  const [{actions,failures,identity}]=launches;
  assert.deepEqual(failures,[]);
  assert.equal(identity.capabilities.filter(name=>name==="create_primitive_load").length,1,"installed primitive load command");
  const steps=results.steps.filter(step=>step.file===file);
  checkWeightReadings(steps);
  assert.deepEqual(actions.map(a=>a.id),steps.map(s=>s.id));
  const count=compare(actions);
  function reject(id,field,alter) {
    const index=actions.findIndex(a=>a.id===id+"-"+field);
    const changed=structuredClone(actions[index]);
    alter(changed.tool.result);
    assert.throws(()=>compare(actions.with(index,changed)),error=>error instanceof assert.AssertionError &&
      error.message.startsWith(id+(field==="model" ? " document" : " history")),id);
  }
  reject("unchanged","history",h=>{h.steps.push({});});
  reject("negative","model",m=>{fields(m.document,target).loads.entered.value.push("layers");});
  reject("duplicate","model",m=>{fields(m.document,"tip").force_z.entered.value.value=0;});
  reject("person-commit","model",m=>{fields(m.document,"layers").elements=entered(["inlet"],person);});
  reject("person-commit","model",m=>{fields(m.document,"layers").gravity=entered(q(9.75,"m/s^2"),person);});
  reject("person-undo","model",m=>{fields(m.document,"locked").behaviour.entered.source.pending=false;});
  reject("person-redo","history",h=>{h.steps.at(-1).changes[0].target="tip";});
  reject("assistant-commit","model",m=>{fields(m.document,target).loads.entered.source.pending=false;});
  reject("assistant-undo","model",m=>{fields(m.document,"standby").loads.entered.value=[];});
  reject("assistant-redo","model",m=>{fields(m.document,member).coating_density.entered.source.pending=false;});
  return count;
}
