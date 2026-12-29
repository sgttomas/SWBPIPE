import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";

const file="steps/DEL-10-05/imposed-motion.json";
const person={author:"person",origin:{kind:"entered"},pending:false};
const entry=value=>({entered:{value,source:person}});
const loads=[
  ["anchor-move","fixed","movement_x",-12.5,"mm"],
  ["anchor-turn","fixed","rotation_z",0.75,"deg"],
  ["guide-move","guide","movement_y",0.125,"in"],
  ["guide-turn","guide","rotation_x",-0.003,"rad"],
  ["pull","c","force_z",-31.25,"lbf"],
  ["twist","c","moment_y",2.875,"kN*m"]
];
const record=(document,id)=>document.records.find(row=>row.id===id);

function beforeSubmit(id) {
  if (id==="guide-turn") return ["guide-turn-reassigned"];
  if (id==="pull") return ["no-case","pull-reassigned"];
  return [];
}

function check(reads) {
  const ids=["before","no-target","no-magnitude",...loads.flatMap(([id])=>
    [...beforeSubmit(id),id+"-committed",id+"-undone",id+"-redone"])];
  assert.deepEqual(Object.keys(reads),ids);
  const before=reads.before.document;
  for (const [id,family] of [["fixed","anchor"],["guide","guide"]]) {
    const support=record(before,id);
    assert.equal(support.kind,"support");
    assert.equal(support.fields.family.entered.value,family);
  }
  assert.deepEqual(before.records.filter(row=>row.kind==="case").map(row=>row.id),["standby","spare"]);
  assert.deepEqual(record(before,"spare").fields.loads,entry([]));
  assert.deepEqual(record(before,"standby").fields.loads,entry(["reserve"]));
  assert.equal(record(before,"reserve").kind,"point_load");
  assert.equal(before.records.find(row=>row.kind==="support").id,"rest");
  assert.equal(before.records.find(row=>row.kind==="node").id,"a");
  assert.equal(record(before,"c").kind,"node");

  function expect(id,revision,document,state) {
    const model=reads[id];
    assert.equal(model.revision,revision,id+" revision");
    assert.equal(model.state,state,id+" state");
    assert.deepEqual(model.document,document,id+" document");
  }
  let prior=reads.before;
  assert.equal(prior.revision,2);
  assert.match(prior.state,/^[a-f0-9]{64}$/);
  for (const id of ["no-target","no-magnitude"]) expect(id,2,before,prior.state);
  for (const [id,target,key,value,unit] of loads) {
    for (const step of beforeSubmit(id)) expect(step,prior.revision,prior.document,prior.state);
    const next=structuredClone(prior.document);
    assert.equal(record(next,id),undefined,id);
    record(next,"spare").fields.loads.entered.value.push(id);
    const point=target==="c";
    next.records.push({id,kind:point ? "point_load" : "imposed_motion",source:person,fields:{
      [point ? "node" : "support"]:entry(target),axes:entry("model"),[key]:entry({value,unit})
    }});
    const committed=reads[id+"-committed"];
    assert.match(committed.state,/^[a-f0-9]{64}$/,id+"-committed");
    assert.notEqual(committed.state,prior.state,id+"-committed");
    expect(id+"-committed",prior.revision+1,next,committed.state);
    expect(id+"-undone",prior.revision+2,prior.document,prior.state);
    expect(id+"-redone",prior.revision+3,next,committed.state);
    prior=reads[id+"-redone"];
  }
}

export function verifyImposedMotionWindow(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(entry=>entry.file===file);
  assert.equal(launches.length,1);
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(step=>step.file===file);
  assert.deepEqual(steps.map(step=>step.id),actions.map(action=>action.id));
  assert.ok(steps.every(step=>step.status==="passed" && step.falsified==="failed"));
  const models=actions.filter(action=>action.tool?.name==="read_model");
  const reads=Object.fromEntries(models.map(({id,tool})=>[id,tool.result]));
  assert.equal(Object.keys(reads).length,models.length);
  check(reads);

  function reject(id,change) {
    const trial=structuredClone(reads[id]);
    change(trial,trial.document.records.at(-1));
    assert.throws(()=>check({...reads,[id]:trial}),error=>
      error instanceof assert.AssertionError && error.message.includes(id),id);
  }
  reject("no-target",model=>{model.revision++;});
  reject("no-magnitude",model=>{model.document.records.pop();});
  reject("anchor-move-committed",(_,row)=>{row.fields.support=entry("guide");});
  reject("anchor-move-committed",(_,row)=>{row.fields.movement_x.entered.value.value=12.5;});
  reject("anchor-turn-committed",model=>{record(model.document,"standby").fields.notes={entered:null};});
  reject("anchor-turn-committed",(_,row)=>{row.kind="point_load";});
  reject("anchor-turn-committed",(_,row)=>{row.fields.rotation_z.entered.value.unit="rad";});
  reject("guide-move-committed",(_,row)=>{row.fields.axes=entry("local");});
  reject("guide-move-committed",(_,row)=>{row.fields.movement_z=entry({value:0,unit:"in"});});
  reject("guide-turn-committed",(_,row)=>{
    row.fields.rotation_y=row.fields.rotation_x;
    delete row.fields.rotation_x;
  });
  reject("guide-turn-committed",model=>{record(model.document,"standby").fields.loads=entry([]);});
  reject("guide-turn-undone",model=>{model.state=reads["guide-turn-committed"].state;});
  reject("guide-turn-undone",model=>{record(model.document,"spare").fields.loads.entered.value.push("guide-turn");});
  reject("guide-turn-redone",(_,row)=>{row.fields.rotation_x.entered.source={...person,pending:true};});
  reject("guide-turn-redone",(_,row)=>{row.fields.notes={entered:null};});
  reject("guide-turn-reassigned",model=>{model.revision++;});
  reject("no-case",model=>{record(model.document,"standby").fields.loads.entered.value.push("pull");});
  reject("pull-reassigned",model=>{record(model.document,"spare").fields.loads.entered.value.push("pull");});
  reject("pull-committed",(_,row)=>{row.fields.node=entry("a");});
  reject("pull-redone",(_,row)=>{row.fields.force_z.entered.value.unit="N";});
  reject("twist-committed",(_,row)=>{
    row.fields.force_y=row.fields.moment_y;
    delete row.fields.moment_y;
  });
  reject("twist-redone",model=>{record(model.document,"reserve").fields.force_y=entry({value:0,unit:"N"});});
  return models.length;
}

if (import.meta.main) test("four motions, a force and a moment affect only the selected case through undo and redo",()=>{
  const actions=[];
  const document={records:[
    {kind:"node",id:"a"},{kind:"node",id:"c"},{kind:"support",id:"rest"},
    {kind:"support",id:"fixed",fields:{family:entry("anchor")}},
    {kind:"support",id:"guide",fields:{family:entry("guide")}},
    {kind:"case",id:"standby",fields:{loads:entry(["reserve"])}},
    {kind:"case",id:"spare",fields:{loads:entry([])}},
    {kind:"point_load",id:"reserve",fields:{}}
  ]};
  function read(id,revision,count) {
    const result={revision,state:String(count).repeat(64),document:structuredClone(document)};
    actions.push({id,tool:{name:"read_model",result}});
  }
  for (const id of ["before","no-target","no-magnitude"]) read(id,2,0);
  const members=record(document,"spare").fields.loads.entered.value;
  for (const [i,[id,target,field,value,unit]] of loads.entries()) {
    for (const step of beforeSubmit(id)) read(step,2+3*i,i);
    const point=field.startsWith("force_") || field.startsWith("moment_");
    const fields={axes:entry("model"),[point ? "node" : "support"]:entry(target),[field]:entry({value,unit})};
    const load={id,kind:point ? "point_load" : "imposed_motion",source:person,fields};
    members.push(id);
    document.records.push(load);
    read(id+"-committed",3+3*i,i+1);
    members.pop();
    document.records.pop();
    read(id+"-undone",4+3*i,i);
    members.push(id);
    document.records.push(load);
    read(id+"-redone",5+3*i,i+1);
  }
  const steps=actions.map(({id})=>({file,id,status:"passed",falsified:"failed"}));
  const results={window:"product",launches:[{file,actions,failures:[]}],steps};
  assert.equal(verifyImposedMotionWindow(results),24);
});

if (import.meta.main && process.argv[2]==="--live") {
  test("native window preserves the complete model outside each entered load and its case membership",()=>{
    assert.equal(verifyImposedMotionWindow(JSON.parse(readFileSync(process.argv[3],"utf8"))),24);
  });
}
