import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const file = "steps/DEL-05-04/renumber.json";
const {setup}=JSON.parse(readFileSync(new URL(file,import.meta.url)));
const range = ["a", "b", "c"];
const run = {range, first:"10", step:"10"};
const numbers = ["10", "20", "30"];
const request = {id:"tool-apply",operation:"renumber_nodes",arguments:{target:"a",run}};
const calls = range.map((target,i)=>({
  id:request.id+"-"+i,operation:"rename_node",arguments:{target,values:{number:numbers[i]}},
}));
const record = (document,id) => document.records.find(row=>row.id===id);

const person={author:"person",origin:{kind:"entered"},pending:false};
const sparse={range:["c","a"],first:"0",step:"0"};

// Why: The input supplies every quantity, source note and reference independently of read_model.
function startingModel() {
  const project={kind:"project",id:"project",fields:{},source:person};
  const document={project,schema_version:"1.0.0",records:[]};
  const kinds=["material","section","node","node","node","node","pipe","pipe"];
  for (const {arguments:{target,position,values,field,note}} of setup) {
    if (position!==undefined) {
      assert.equal(position,document.records.length);
      document.records.push({kind:kinds[position],id:target,fields:{},source:person});
    }
    const {fields}=record(document,target);
    for (const [key,value] of Object.entries(values ?? {})) fields[key]={entered:{value,source:person}};
    if (note!==undefined) fields[field].entered.source={...person,note};
  }
  return document;
}

function numbered(before, author, nodes=range, labels=numbers) {
  const document = structuredClone(before);
  const pending = author === "assistant";
  const source = {author, pending, origin:{kind:pending ? "entered_by_assistant" : "entered"}};
  for (const [index,id] of nodes.entries()) {
    record(document,id).fields.number = {entered:{value:labels[index],source}};
  }
  return document;
}

// Why: This fixture has only ASCII keys and finite, JSON-exact decimal spellings.
function state(document) {
  const canonical=JSON.stringify(document,(_,v)=>v && typeof v==="object" && !Array.isArray(v)
    ? Object.fromEntries(Object.keys(v).sort().map(key=>[key,v[key]])) : v);
  return createHash("sha256").update(canonical).digest("hex");
}
const opening=startingModel();
const panel=numbered(opening,"person");
const tool=numbered(opening,"assistant");
const partial=numbered(tool,"person",sparse.range,["0","0"]);
const views=[
  ["opening",2,opening],["previewed",2,opening],
  ["panel",3,panel],["panel-undo",4,opening],["panel-redo",5,panel],
  ["panel-restore",6,opening],["tool-previewed",6,opening],
  ["tool",7,tool],["tool-undo",8,opening],["tool-redo",9,tool],
  ["range-previewed",9,tool],["range",10,partial],["range-undo",11,tool],["range-redo",12,partial],
];
const hashes=new Map([opening,panel,tool,partial].map(document=>[document,state(document)]));
assert.equal(new Set(hashes.values()).size,4,"distinct renumber states");

export function checkModel(id,actual) {
  const [,revision,expected]=views.find(([key])=>key===id);
  assert.equal(actual.revision,revision,id+" revision");
  assert.deepEqual(actual.document,expected,id+" document");
  assert.equal(actual.state,hashes.get(expected),id+" state");
}

export function checkHistory(id,actual,sequence) {
  const [,revision]=views.find(([key])=>key+"-history"===id);
  const documents={model:true,pack:false};
  const fixture=setup.map(({id,operation,arguments:{target}})=>({id,operation,target}));
  const steps=[{step:1,applied:true,author:"person",request:"fixture",documents,scope:null,changes:fixture}];
  function edit(step,applied,assistant,values) {
    const changes=[{id:assistant ? request.id : "entry-0",operation:request.operation,target:values.range[0],values}];
    steps.push({step,applied,author:assistant ? "assistant" : "person",request:assistant ? "number-tool-apply" : "window",
      scope:assistant ? {session:"window",sequence} : null,documents,changes});
  }
  edit(2,revision===3 || revision===5,false,run);
  if (revision>=7) edit(3,revision!==8,true,run);
  if (revision>=10) edit(4,revision!==11,false,sparse);
  assert.deepEqual(actual,{model:revision,pack:1,steps},id);
}

function compare(launches, steps) {
  assert.equal(launches.length,1,"renumber launch");
  const [{actions, failures}] = launches;
  assert.deepEqual(failures,[]);
  assert.deepEqual(steps.map(step=>step.id),actions.map(action=>action.id));
  assert.ok(steps.every(step=>step.status==="passed" && step.falsified==="failed"));
  function shown(id,label,value) {
    const step=steps.find(item=>item.id===id);
    assert.deepEqual(step?.observed.map(o=>[o.label,o.value]),[[label,value]],id);
  }
  const reply = id=>actions.find(action=>action.id===id).tool.result;
  const reads=actions.filter(item=>item.tool?.name==="read_model");
  assert.deepEqual(reads.map(item=>item.id),views.map(([id])=>id));
  for (const {id} of reads) checkModel(id,reply(id));
  const sequence=actions.find(action=>action.id===request.id).tool.key.sequence;
  assert.ok(Number.isSafeInteger(sequence) && sequence>0);
  for (const [id,,document] of views) {
    if (id==="opening" || id.endsWith("previewed")) continue;
    checkHistory(id+"-history",reply(id+"-history"),sequence);
    if (id==="panel-restore") continue;
    const prefix=id==="panel" ? "updated" : id==="tool" ? "tool-updated" : id;
    const number=node=>record(document,node).fields.number.entered.value;
    for (const node of [...range,"spare"]) shown(prefix+"-"+node,"Node "+node,number(node));
    shown(id+"-history","Window layout rows",JSON.stringify(["bc","ab"].map(pipe=>
      [pipe,"Straight pipe",...pipe,number(pipe[1]),"2","0","0"])));
  }
  shown("range-order","Numbering order","c → a");
  shown("range-operations","Resolved operations","Rename node · c\nRename node · a");
  shown("range-collision","Shared node numbers","Shared number · 0 · c, a");
  shown("order","Numbering order",range.join(" → "));
  shown("operations","Resolved operations",range.map(id=>"Rename node · "+id).join("\n"));
  shown("collision","Shared node numbers","Shared number · 30 · c, spare");
  for (const id of ["tool-preview","tool-apply"]) {
    const {changes}=reply(id);
    assert.equal(changes.length,1,id);
    const {expansion}=changes[0];
    assert.deepEqual(expansion.values,run,id);
    assert.deepEqual(expansion.selection,[
      ...range.map(record=>({kind:"record",record})),
      {kind:"shared_number",number:"30",nodes:["c","spare"]},
    ],id);
    assert.equal(changes[0].operation,request.operation,id);
    assert.equal(changes[0].id,request.id,id);
    assert.equal(changes[0].target,request.arguments.target,id);
    assert.deepEqual(expansion.operations.map(op=>op.target),range,id);
    assert.deepEqual(expansion.operations.map(op=>({id:op.id,operation:op.operation,arguments:op.arguments})),calls,id);
  }
  const preview=structuredClone(reply("tool-preview").changes[0]);
  const applied=reply("tool-apply").changes[0];
  // Why: The preview and the write are different requests for the same edit.
  for (const change of [preview,...preview.expansion.operations]) {
    assert.equal(change.request,"number-tool-preview");
    change.request="number-tool-apply";
  }
  assert.deepEqual(preview,applied,"checked and applied changes");
  return reads.length;
}

export function verifyRenumberWindow(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(row=>row.file===file);
  const steps=results.steps.filter(row=>row.file===file);
  const count=compare(launches,steps);
  const failure=reason=>error=>error instanceof assert.AssertionError && error.message.split("\n")[0]===reason;

  for (const id of ["order","operations","collision"]) {
    const altered=structuredClone(steps);
    altered.find(step=>step.id===id).observed[0].value="wrong";
    assert.throws(()=>compare(launches,altered),failure(id));
  }
  function reject(id,change,reason=id+" document") {
    const trial=structuredClone(launches);
    change(trial[0].actions.find(action=>action.id===id).tool.result);
    assert.throws(()=>compare(trial,steps),failure(reason));
  }
  reject("tool-preview",r=>r.changes[0].expansion.operations.reverse(),"tool-preview");
  reject("tool-apply",r=>r.changes[0].expansion.selection.at(-1).nodes.pop(),"tool-apply");
  reject("panel-history",r=>r.steps[1].changes[0].values.range.reverse(),"panel-history");
  reject("panel",r=>record(r.document,"spare").fields.number.entered.value="40");
  reject("panel-undo",r=>delete record(r.document,"a").fields.number.entered.source.note);
  reject("tool",r=>record(r.document,"c").fields.number.entered.source.pending=false);
  reject("tool-redo",r=>record(r.document,"bc").fields.from_node.entered.value="a");
  reject("panel",r=>r.state=hashes.get(opening),"panel state");
  reject("tool",r=>r.state=hashes.get(panel),"tool state");
  reject("opening",r=>record(r.document,"c").fields.x.entered.value.value=999);
  reject("range-undo",r=>record(r.document,"c").fields.number.entered.source.pending=false);
  for (const id of ["panel-restore-history","tool-history","tool-undo-history","tool-redo-history"]) {
    reject(id,r=>r.steps[1].applied=true,id);
  }
  return count;
}
