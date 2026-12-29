import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";

const file="steps/DEL-05-04/translated-copy.json";
const plan=JSON.parse(readFileSync(new URL(file,import.meta.url)));
const person={author:"person",origin:{kind:"entered"},pending:false};
const assistant={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
const documents={model:true,pack:false};
const q=(value,unit="m")=>({value,unit});
function record(kind,id,values,source=person) {
  const fields=Object.fromEntries(Object.entries(values).map(([key,value])=>[key,{entered:{value,source}}]));
  return {id,kind,source,fields};
}
const node=(id,x,y,source)=>record("node",id,{x:q(x),y:q(y),z:q(0)},source);
function run(source) {
  const [id,pipe,a,b,c,guide,load]=source
    ? ["other","next","left","mid","right","other:stop","other:pull"]
    : ["body","run","a","b","c","stop","pull"];
  const body=record("reducer",id,{from_node:a,to_node:b,geometry_source:"Invented span",
    rigid_body_length:q(2),end_a_size:q(200,"mm"),end_b_size:q(8,"in"),
    stiffness_behaviour_reference:"Rigid",component_weight:q(45,"kg"),
    centre_of_gravity_x:q(-1),centre_of_gravity_y:q(0),centre_of_gravity_z:q(-0.05),
    eccentric_offset_x:q(0),eccentric_offset_y:q(0.125),eccentric_offset_z:q(0)},source);
  body.fields.eccentric_offset_y.entered.source={...body.source,note:"Survey offset"};
  return [body,
    record("pipe",pipe,{from_node:b,to_node:c,material:"M",section:"S",
      local_y_x:q(0,"1"),local_y_y:q(0,"1"),local_y_z:q(1,"1")},source),
    record("support",guide,{node:b,family:"guide",restraints:["UY"]},source),
    record("point_load",load,{node:b,axes:"model",force_z:q(-240,"N")},source)];
}

// Why: Moving both members by 1000 mm gives one common node, distinct from the spare at the same position.
function model(source) {
  const [body,pipe,guide,load]=run();
  const external=record("case","external",{category:"Independent",loads:["pull"],pressure_regions:[]});
  const records=[
    record("material","M",{constitutive_basis:"homogeneous_isotropic_E_nu_v1",elastic_modulus:q(200,"GPa"),poisson_ratio:q(0.3,"1")}),
    record("section","S",{outside_diameter:q(200,"mm"),wall_thickness:q(10,"mm"),corrosion_allowance:q(0,"mm")}),
    node("a",0,0),node("b",2,0),node("c",4,0),node("spare",2,1),body,pipe,guide,external,load,
  ];
  if(source){
    external.fields.loads.entered={source,value:["pull","other:pull"]};
    records.push(node("left",0,1,source),node("mid",2,1,source),node("right",4,1,source),...run(source));
  }
  return {schema_version:"1.0.0",project:record("project","project",{}),records};
}
const original=model(), panel=model(person), tool=model(assistant);
const states=[original,panel,original,panel,original,tool,original,tool];
const stages=["opening","panel","panel-undo","panel-redo","reset","tool","tool-undo","tool-redo"];
function hash(doc) {
  const canonical=JSON.stringify(doc,(_,o)=>o && typeof o==="object" && !Array.isArray(o)
    ? Object.fromEntries(Object.keys(o).sort().map(k=>[k,o[k]])) : o);
  return createHash("sha256").update(canonical).digest("hex");
}
const hashes=states.map(hash);
const view=revision=>({revision,state:hashes[revision-2]});
function geometry(revision) {
  const points=[["a",0,0],["b",2,0],["c",4,0],["spare",2,1]];
  const links=(body,pipe,a,b,c,stop,pull)=>[
    {id:body,kind:"reducer",nodes:{from_node:a,to_node:b}},{id:pipe,kind:"pipe",nodes:{from_node:b,to_node:c}},
    {id:stop,kind:"support",nodes:{node:b}},{id:pull,kind:"point_load",nodes:{node:b}},
  ];
  const connections=links("body","run","a","b","c","stop","pull");
  if(states[revision-2]!==original){
    points.push(["left",0,1],["mid",2,1],["right",4,1]);
    connections.push(...links("other","next","left","mid","right","other:stop","other:pull"));
  }
  return {revision,ends:[],connections,points:points.map(([id,x,y])=>({id,metres:[x,y,0]}))};
}
const request={id:"tool-apply",operation:"transform_pipe_run",arguments:{target:"body",run:{
  mode:"copy",pipes:["body","run"],identities:{a:"left",b:"mid",c:"right",body:"other",run:"next"},
  transform:{kind:"translate",translation:{x:0,y:1000,z:0,unit:"mm"}},
}}};
const change={id:request.id,operation:request.operation,target:"body"};
const setup=plan.setup.map(({id,operation,arguments:{target}})=>({id,operation,target}));
function history(rev) {
  const steps=[{step:1,author:"person",request:"fixture",scope:null,applied:true,documents,changes:setup}];
  if(rev>=3)steps.push({step:2,author:"person",request:"window",scope:null,applied:states[rev-2]===panel,documents,
    changes:[{...change,id:"entry-0"}]});
  if(rev>=7)steps.push({step:3,author:"assistant",request:"translated-tool-apply",scope:{session:"window",sequence:11},
    applied:states[rev-2]===tool,documents,changes:[change]});
  return {steps,model:rev,pack:1};
}
const snapshot=(position,doc)=>({position,record:doc.records[position]});
const records=[6,9,11,12,13,14,15,16,17].map(i=>({before:i<11?snapshot(i,original):null,after:snapshot(i,tool)}));
const changes=[{...change,request:"translated-tool-apply",author:"assistant",entries:{},affected_loads:[],records}];
const writes={"tool-apply":7,"tool-move-undo":8,"tool-move-redo":9};
function receipt(id,rev) {
  if(rev===7)return {model:7,pack:1,step:3,changes};
  return {event:"history",model:rev,pack:1,movement:{request:"translated-"+id,author:"assistant",steps:[3],
    documents,changes,redo:rev===9}};
}
const layouts=[["body","Reducer","a","b","","2","0","0"],["run","Straight pipe","b","c","","2","0","0"],
  ["other","Reducer","left","mid","","2","0","0"],["next","Straight pipe","mid","right","","2","0","0"]];
function checkTranslatedModel(rev,result) {
  assert.deepEqual(result.document,states[rev-2],"copy document "+rev);
  assert.deepEqual(result.geometry,geometry(rev),"copy geometry "+rev);
  assert.deepEqual({revision:result.revision,state:result.state},view(rev),"copy state "+rev);
}

function compare(actions,steps) {
  const ids=plan.steps.map(s=>s.id);
  assert.deepEqual(actions.map(a=>a.id),ids,"translated actions");
  assert.deepEqual(steps.map(s=>s.id),ids,"translated steps");
  for(const [i,{id,items,requirements}] of plan.steps.entries()){
    const step=steps[i];
    assert.deepEqual([step.piece,step.items,step.requirements],["DEL-05-04",items,requirements],id+" attribution");
  }
  const calls=plan.steps.filter(s=>s.call);
  const sent=actions.filter(a=>a.tool);
  assert.deepEqual(sent.map(a=>a.id),calls.map(s=>s.id),"translated calls");
  const tools=new Map(sent.map(a=>[a.id,a.tool]));
  const shown=(id,label,value)=>{
    const step=steps.find(s=>s.id===id);
    assert.deepEqual(step.observed,[{label,value,expected:value,falsified:"failed"}],id+" observation");
  };
  assert.ok(steps.every(s=>s.status==="passed" && s.falsified==="failed"));
  for(const [i,{id,call}] of calls.entries()){
    const t=tools.get(id);
    assert.equal(t.name,call.tool,id);
    assert.deepEqual(t.input,call.arguments,id+" input");
    const key={session:"window",sequence:i+1,request:"translated-"+id};
    for(const phase of ["key","started","ended"])assert.deepEqual(t[phase],key,id+" "+phase);
    const before=call.arguments.expected.model;
    const after=writes[id]??before;
    assert.deepEqual(t.before,view(before),id+" before");
    assert.deepEqual(t.after,view(after),id+" after");
    assert.deepEqual(t.visible,view(after),id+" visible");
  }
  const reads=sent.filter(a=>a.tool.name==="read_model");
  assert.deepEqual(reads.map(a=>a.id),stages,"translated models");
  assert.deepEqual(sent.filter(a=>a.tool.name==="read_history").map(a=>a.id),stages.map(id=>id+"-history"),"translated histories");
  for(const [i,id] of stages.entries()){
    const rev=i+2;
    checkTranslatedModel(rev,tools.get(id).result);
    assert.deepEqual(tools.get(id+"-history").result,history(rev),id+" history");
    shown(id,"Revision",String(rev));
    shown(id+"-history","Window layout rows",JSON.stringify(layouts.slice(0,states[i]===original?2:4)));
  }
  assert.deepEqual(tools.get(request.id).input.arguments,request.arguments,"translated request");
  for(const [id,rev] of Object.entries(writes)){
    assert.deepEqual(tools.get(id).result,receipt(id,rev),id+" receipt");
    shown(id,"Revision",String(rev));
  }
  return reads.length;
}

export function verifyTranslatedCopyWindow(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(l=>l.file===file);
  assert.equal(launches.length,1,"translated copy launch");
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(s=>s.file===file);
  const count=compare(actions,steps);
  const failure=reason=>error=>error instanceof assert.AssertionError && error.message.split("\n")[0]===reason;
  function reject(id,reason,edit) {
    const trial=structuredClone(actions);
    edit(trial.find(a=>a.id===id).tool);
    assert.throws(()=>compare(trial,steps),failure(reason));
  }
  for(const step of steps.filter(s=>s.items.length)){
    assert.throws(()=>compare(actions,steps.filter(s=>s!==step)),failure("translated steps"));
    const altered=structuredClone(step);
    altered.observed[0].value=altered.observed[0].expected="wrong";
    assert.throws(()=>compare(actions,steps.map(s=>s===step?altered:s)),failure(step.id+" observation"));
    const unclaimed={...step,items:[]};
    assert.throws(()=>compare(actions,steps.map(s=>s===step?unclaimed:s)),failure(step.id+" attribution"));
  }
  for(const [i,id] of stages.entries()){
    const rev=i+2;
    reject(id+"-history",id+" history",t=>t.result.steps.at(-1).applied=!t.result.steps.at(-1).applied);
    reject(id,"copy state "+rev,t=>t.result.state="0".repeat(64));
    if(states[i]===original){
      reject(id,"copy document "+rev,t=>t.result.document.records[9].fields.loads.entered.value.push("other:pull"));
      continue;
    }
    // Why: Coincidence must not substitute the spare for the copied joint or either of its attachments.
    for(const [index,key] of [[14,"to_node"],[15,"from_node"],[16,"node"],[17,"node"]]){
      reject(id,"copy document "+rev,t=>t.result.document.records[index].fields[key].entered.value="spare");
    }
    reject(id,"copy geometry "+rev,t=>t.result.geometry.connections[4].nodes.to_node="spare");
    reject(id,"copy document "+rev,t=>delete t.result.document.records[14].fields.eccentric_offset_y.entered.source.note);
    reject(id,"copy document "+rev,t=>t.result.document.records[17].fields.force_z.entered.value.value=240);
  }
  for(const [id,rev] of Object.entries(writes)){
    for(const phase of ["before","after","visible"]){
      reject(id,id+" "+phase,t=>t[phase].state=view(phase==="before"?rev:rev-1).state);
    }
    reject(id,id+" receipt",t=>{
      if(rev===7)t.result.changes[0].records.pop();
      else t.result.movement.steps=[2];
    });
  }
  return count;
}
