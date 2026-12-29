import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {createHash} from "node:crypto";

const file="steps/DEL-05-04/component-copy.json";
const scenario=JSON.parse(readFileSync(new URL(file,import.meta.url)));
const person={author:"person",origin:{kind:"entered"},pending:false};
const assistant={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
const q=(value,unit)=>({value,unit});
function record(kind,id,source,values) {
  const fields=Object.fromEntries(Object.entries(values).map(([key,value])=>[key,{entered:{value,source}}]));
  return {id,kind,source,fields};
}
function point(id,x,source) {
  return record("node",id,source,{x:q(x,"m"),y:q(0,"mm"),z:q(0,"in")});
}
function reducer(id,from_node,to_node,cgX,source) {
  return record("reducer",id,source,{from_node,to_node,geometry_source:"Invented span",
    rigid_body_length:q(2,"m"),end_a_size:q(200,"mm"),end_b_size:q(8,"in"),
    stiffness_behaviour_reference:"Rigid",component_weight:q(45,"kg"),
    centre_of_gravity_x:q(cgX,"m"),centre_of_gravity_y:q(0,"m"),centre_of_gravity_z:q(-0.05,"m"),
    eccentric_offset_x:q(0,"m"),eccentric_offset_y:q(0.125,"m"),eccentric_offset_z:q(0,"m")});
}
const original=[point("a",0,person),point("b",2,person),point("spare",2,person),reducer("body","a","b",-1,person)];
function model(author) {
  const records=[...original];
  // Why: Reflection about x=1 maps a to b by explicit identity and b to a distinct endpoint at x=0.
  if (author) records.push(point("new-end",0,author),reducer("copy","b","new-end",1,author));
  return {schema_version:"1.0.0",project:record("project","project",person,{}),records};
}
function hash(doc) {
  const canonical=JSON.stringify(doc,(_,o)=>o && typeof o==="object" && !Array.isArray(o)
    ? Object.fromEntries(Object.keys(o).sort().map(k=>[k,o[k]])) : o);
  return createHash("sha256").update(canonical).digest("hex");
}
const originalModel=model(), panel=model(person), engine=model(assistant);
const states={2:originalModel,3:panel,4:originalModel,5:panel,6:originalModel,7:engine,8:originalModel,9:engine};
const hashes=new Map([originalModel,panel,engine].map(doc=>[doc,hash(doc)]));
assert.equal(new Set(hashes.values()).size,3,"distinct mirror states");
const identity=revision=>({revision,state:hashes.get(states[revision])});
function geometry(revision) {
  const points=[{id:"a",metres:[0,0,0]},{id:"b",metres:[2,0,0]},{id:"spare",metres:[2,0,0]}];
  const connections=[{kind:"reducer",id:"body",nodes:{from_node:"a",to_node:"b"}}];
  if (states[revision]!==originalModel) {
    points.push({id:"new-end",metres:[0,0,0]});
    connections.push({kind:"reducer",id:"copy",nodes:{from_node:"b",to_node:"new-end"}});
  }
  return {revision,points,connections,ends:[]};
}
const toolRequest={id:"engine-apply",operation:"transform_pipe_run",arguments:{target:"body",run:{
  mode:"copy",pipes:["body"],transform:{kind:"mirror",origin:{x:1,y:0,z:0,unit:"m"},normal:{x:1,y:0,z:0}},
  identities:{a:"b",b:"new-end",body:"copy"},join:{source:"a",target:"b"}
}}};
const documents={model:true,pack:false};
const change={id:toolRequest.id,operation:toolRequest.operation,target:"body"};
const setupChanges=scenario.setup.map(({id,operation,arguments:{target}})=>({id,operation,target}));
function history(rev,sequence) {
  const steps=[{step:1,author:"person",applied:true,scope:null,request:"fixture",documents,changes:setupChanges}];
  if (rev>=3) steps.push({step:2,author:"person",applied:rev===3||rev===5,scope:null,request:"window",documents,
    changes:[{...change,id:"entry-0"}]});
  if (rev>=7) steps.push({step:3,author:"assistant",applied:rev!==8,scope:{session:"window",sequence},
    request:"copy-engine-apply",documents,changes:[change]});
  return {model:rev,pack:1,steps};
}
const snapshot=(position,doc)=>({position,record:doc.records[position]});
const records=[3,4,5].map(position=>({before:position===3 ? snapshot(3,originalModel) : null,after:snapshot(position,engine)}));
const changes=[{...change,entries:{},affected_loads:[],request:"copy-engine-apply",author:"assistant",records}];
function mutation(rev) {
  if (rev===7) return {model:7,pack:1,step:3,changes};
  const redo=rev===9;
  return {event:"history",model:rev,pack:1,movement:{
    author:"assistant",request:redo?"copy-engine-redo":"copy-engine-undo",steps:[3],redo,documents,changes}};
}
const modelReads={"before":2,"panel-count":3,"after-panel-undo":4,"panel-restored-count":5,
  "before-engine":6,"engine-count":7,"after-engine-undo":8,"redo-count":9};
const historyReads={"before-history":2,"panel-history":3,"panel-undone":4,"panel-restored-history":5,
  "before-engine-history":6,"engine-history":7,"engine-undone":8,"engine-restored":9};
const copies={panel:3,"panel-restored":5,engine:7,redo:9};
const writes={"engine-apply":7,"engine-undo":8,"engine-redo":9};
const layouts=[["body","Reducer","a","b","","2","0","0"],["copy","Reducer","b","new-end","","-2","0","0"]];
const observations={
  "panel-count-layout":3,"after-panel-undo-layout":4,"panel-restored-count-layout":5,
  "engine-count-layout":7,"after-engine-undo-layout":8,"redo-count-layout":9,
};
export function checkMirrorModel(id,r) {
  const rev=modelReads[id];
  assert.deepEqual(r.document,states[rev],id+" document");
  assert.deepEqual(r.geometry,geometry(rev),id+" geometry");
  assert.deepEqual({state:r.state,revision:r.revision},identity(rev),id+" state");
}

function compare(launches,steps) {
  assert.equal(launches.length,1,"joined mirror launch");
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[],"failed launch");
  const ids=scenario.steps.map(row=>row.id);
  assert.deepEqual(actions.map(row=>row.id),ids,"ordered actions");
  assert.deepEqual(steps.map(row=>row.id),ids,"ordered observations");
  const calls=scenario.steps.filter(row=>row.call);
  const sequence=calls.findIndex(s=>s.id===toolRequest.id)+1;
  const receipt=id=>actions.find(row=>row.id===id).tool;
  assert.deepEqual(actions.filter(row=>row.tool).map(row=>row.id),calls.map(s=>s.id),"ordered calls");
  for (const [i,s] of calls.entries()) {
    const t=receipt(s.id);
    assert.equal(t.name,s.call.tool,s.id+" operation");
    assert.deepEqual(t.input,s.call.arguments,s.id+" input");
    const key={session:"window",sequence:i+1,request:"copy-"+s.id};
    for (const k of ["key","started","ended"]) assert.deepEqual(t[k],key,s.id+" "+k);
    const before=s.call.arguments.expected.model;
    const rev=writes[s.id] ?? before;
    assert.deepEqual(t.before,identity(before),s.id+" before");
    assert.deepEqual(t.after,identity(rev),s.id+" after");
    assert.deepEqual(t.visible,identity(rev),s.id+" visible");
  }
  assert.deepEqual(receipt("engine-apply").input.arguments,toolRequest.arguments,"mirror input");
  const reads=actions.filter(a=>a.tool?.name==="read_model");
  assert.deepEqual(reads.map(a=>a.id),Object.keys(modelReads),"mirror reads");
  for (const {id,tool} of reads) checkMirrorModel(id,tool.result);
  for(const [id,rev] of Object.entries(historyReads)) assert.deepEqual(receipt(id).result,history(rev,sequence),id+" history");
  for(const [id,rev] of Object.entries(writes)) assert.deepEqual(receipt(id).result,mutation(rev),id+" receipt");
  const endpoint={"new-end":{kind:"node",name:null}};
  const member={...endpoint,b:{kind:"node",name:null},copy:{kind:"reducer",name:null}};
  for(const [prefix,rev] of Object.entries(copies)) {
    for(const [suffix,position,names] of [["body",5,member],["end",4,endpoint]]) {
      const id=prefix+"-"+suffix;
      assert.deepEqual(receipt(id).result,{...identity(rev),names,record:states[rev].records[position]},id+" record");
    }
  }
  for(const [i,step] of steps.entries()) {
    const {id,status,falsified,observed}=step;
    assert.equal(status,"passed",id+" passed");
    assert.equal(falsified,"failed",id+" falsified");
    const rev=observations[id];
    const label=rev?"Window layout rows":scenario.steps[i].read;
    const value=rev?JSON.stringify(layouts.slice(0,states[rev]===originalModel?1:2)):String(historyReads[id] ?? scenario.steps[i].expect);
    assert.deepEqual(observed,[{label,value,expected:value,falsified:"failed"}],id+" observation");
  }
  return reads.length;
}

export function verifyJoinedMirrorWindow(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(row=>row.file===file);
  const steps=results.steps.filter(row=>row.file===file);
  const count=compare(launches,steps);
  const failure=reason=>error=>error instanceof assert.AssertionError && error.message.split("\n")[0]===reason;
  for (const step of steps.filter(row=>row.items.some(item=>item.item==="SOW-032"))) {
    assert.throws(()=>compare(launches,steps.filter(row=>row!==step)),failure("ordered observations"));
    const altered=structuredClone(step);
    altered.observed[0].value=altered.observed[0].expected="wrong";
    assert.throws(()=>compare(launches,steps.map(row=>row===step?altered:row)),failure(step.id+" observation"));
  }
  function reject(id,property,edit) {
    const altered=structuredClone(launches);
    edit(altered[0].actions.find(a=>a.id===id).tool.result);
    assert.throws(()=>compare(altered,steps),failure(id+" "+property));
  }
  for (const id of Object.keys(modelReads)) {
    reject(id,"document",r=>r.document.records[2].fields.x.entered.value.value=99);
    reject(id,"geometry",r=>r.geometry.connections[0].nodes.to_node="spare");
    reject(id,"state",r=>r.state="0".repeat(64));
  }
  for (const [id,rev] of Object.entries(historyReads)) {
    reject(id,"history",r=>r.steps.at(-1).applied=!r.steps.at(-1).applied);
    if (rev>=7) reject(id,"history",r=>r.steps[1].applied=true);
  }
  reject("panel-count","document",r=>r.document.records[5].fields.from_node.entered.value="spare");
  reject("panel-restored-count","document",r=>r.document.records[5].fields.to_node.entered.value="a");
  reject("engine-count","document",r=>r.document.records[5].fields.centre_of_gravity_x.entered.value.value=-1);
  reject("redo-count","document",r=>r.document.records[5].fields.eccentric_offset_y.entered.source.pending=false);
  reject("engine-apply","receipt",r=>r.changes[0].records.pop());
  for (const id of ["engine-undo","engine-redo"]) reject(id,"receipt",r=>r.movement.steps=[2]);
  return count;
}
