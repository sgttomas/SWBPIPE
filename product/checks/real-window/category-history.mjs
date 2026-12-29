import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const cases = "steps/DEL-10-05/case-categories.json";
const combinations = "steps/DEL-10-05/combination-categories.json";
const person = {author:"person",origin:{kind:"entered"},pending:false};
const entered = value => ({entered:{value,source:person}});
const fields = (doc,id) => doc.records.find(row=>row.id===id).fields;
const categories = ["sustained","operating","expansion","occasional","test"];

function row(kind,id,values) {
  const fields=Object.fromEntries(Object.entries(values).map(([key,value])=>[key,entered(value)]));
  return {kind,id,source:person,fields};
}

function term(combination,operand,value) {
  return {combination,operand,factor:{value,unit:"1"}};
}

// Why: Even the opening model must be checked independently of the first native reading.
function opening(file) {
  const doc={schema_version:"1.0.0",project:row("project","project",{}),records:[]};
  const changes=[];
  function add(operation,kind,id,values) {
    doc.records.push(row(kind,id,values));
    changes.push({id,operation,target:id});
  }
  if (file===cases) {
    const zero={value:0,unit:"m"};
    add("create_node","node","tip",{x:zero,y:zero,z:zero});
    for (const id of ["loaded","travel","wind","water"]) {
      add("create_load_case","case",id,{loads:id==="loaded" ? ["pull"] : [],pressure_regions:[]});
    }
    add("create_primitive_load","point_load","pull",{node:"tip",axes:"model",force_y:{value:1,unit:"kN"}});
  } else {
    for (const id of ["first","second"]) add("create_load_case","case",id,{loads:[],pressure_regions:[]});
    for (const [id,method] of [["sum","algebraic"],["unsigned","absolute"],["roots","srss"],["difference","algebraic"]]) {
      add("create_combination","combination",id,{method});
      add("create_combination_term","term",id+"-term",term(id,"second",-0.7));
    }
    add("create_envelope","envelope","band",{operands:["first","sum"]});
  }
  return {doc,changes};
}

// Why: IF-02 hashes the canonical document. Both fixtures use only nonnumeric ASCII keys.
function stateOf(doc) {
  const text=JSON.stringify(doc,(_,value)=>value && typeof value==="object" && !Array.isArray(value)
    ? Object.fromEntries(Object.keys(value).sort().map(key=>[key,value[key]])) : value);
  return createHash("sha256").update(text).digest("hex");
}

function check(file,reads) {
  const {doc,changes}=opening(file);
  const documents={model:true,pack:false};
  const history=[{step:1,applied:true,author:"person",request:"fixture",scope:null,documents,changes}];
  let index=0;
  function expect(id,expected) {
    const revision=2+index;
    const reading=reads[index++];
    assert.equal(reading?.id,id);
    assert.equal(reading.model.revision,revision,id+" revision");
    assert.deepEqual(reading.model.document,expected,id+" document");
    assert.equal(reading.model.state,stateOf(expected),id+" state");
    assert.deepEqual(reading.history,{model:revision,pack:1,steps:history},id+" history");
  }
  function edit(id,operations,apply) {
    const prior=structuredClone(doc);
    apply();
    const changes=operations.map(([operation,target],i)=>({id:"entry-"+i,operation,target}));
    const step={step:history.length+1,applied:true,author:"person",request:"window",scope:null,documents,changes};
    history.push(step);
    expect(id+"-commit",doc);
    step.applied=false;
    expect(id+"-undo",prior);
    step.applied=true;
    expect(id+"-redo",doc);
  }
  expect("before",doc);
  if (file===cases) {
    edit("draft-new",[["create_load_case","draft"]],()=>{
      doc.records.push(row("case","draft",{loads:[],pressure_regions:[]}));
    });
  }
  const targets=file===cases ? ["draft","loaded","travel","wind","water"] : ["sum","unsigned","roots","difference","band"];
  for (const [i,target] of targets.entries()) {
    edit(target,[["set_field",target]],()=>{fields(doc,target).category=entered(categories[i]);});
  }
  if (file===cases) {
    edit("upset-new",[["create_load_case","upset"]],()=>{
      doc.records.push(row("case","upset",{category:"operating-upset",loads:[],pressure_regions:[]}));
    });
  } else {
    edit("personal-new",[["create_combination","personal"],["create_combination_term","personal:term:1"]],()=>{
      doc.records.push(row("combination","personal",{method:"algebraic",category:"Seismic OBE"}),
        row("term","personal:term:1",term("personal","second",1.5)));
    });
  }
  assert.equal(index,reads.length);
}

export function checkCategorySteps(file,steps) {
  assert.ok(file===cases || file===combinations);
  const plan=JSON.parse(readFileSync(new URL(file,import.meta.url)));
  assert.deepEqual(steps.map(s=>s.id),plan.steps.map(s=>s.id),file+" steps");
  for (const [i,{id,read,expect}] of plan.steps.entries()) {
    const step=steps[i];
    assert.equal(step.status,"passed",id);
    assert.equal(step.falsified,"failed",id);
    assert.deepEqual(step.observed,[{label:read,value:expect,expected:expect,falsified:"failed"}],id+" reading");
  }
}

function compare(results,file) {
  const launches=results.launches.filter(l=>l.file===file);
  assert.equal(launches.length,1,file+" launch");
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(s=>s.file===file);
  checkCategorySteps(file,steps);
  assert.deepEqual(actions.map(a=>a.id),steps.map(s=>s.id));
  const reads=[];
  for (const [i,action] of actions.entries()) {
    if (action.tool?.name!=="read_model") continue;
    const initial=action.id==="before";
    const id=initial ? "before" : actions[i-1].id;
    if (!initial) assert.equal(action.id,id+"-model");
    const log=actions[i+1];
    assert.equal(log?.id,initial ? "initial-history" : id+"-history");
    assert.equal(log.tool.name,"read_history");
    reads.push({id,model:action.tool.result,history:log.tool.result});
  }
  check(file,reads);

  // Why: A collateral write can have a valid state hash and leave every targeted field correct.
  function reject(id,part,mutate) {
    const index=reads.findIndex(r=>r.id===id);
    const copy=structuredClone(reads[index]);
    mutate(copy.model.document,copy.history);
    copy.model.state=stateOf(copy.model.document);
    assert.throws(()=>check(file,reads.with(index,copy)),error=>error instanceof assert.AssertionError &&
      error.message.startsWith(id+" "+part));
  }
  if (file===cases) {
    for (const phase of ["commit","undo","redo"]) {
      reject("water-"+phase,"document",doc=>fields(doc,"travel").loads.entered.value.push("pull"));
    }
    reject("water-commit","document",doc=>{fields(doc,"water").category=entered("operating");});
    reject("water-commit","history",(_,log)=>{log.steps.at(-1).changes[0].target="travel";});
    reject("draft-new-redo","document",doc=>{fields(doc,"draft").category=entered("operating");});
  } else {
    reject("band-commit","document",doc=>{fields(doc,"second").category=entered("test");});
    reject("personal-new-redo","history",(_,log)=>{log.steps.at(-1).changes.pop();});
    reject("personal-new-undo","history",(_,log)=>{log.pack++;});
  }
  return reads.length;
}

export function verifyCategoryHistory(results) {
  assert.equal(results.window,"product");
  return compare(results,cases)+compare(results,combinations);
}
