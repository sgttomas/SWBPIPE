import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";

const file="steps/DEL-05-04/rotate-split.json";
const scenario=JSON.parse(readFileSync(new URL(file,import.meta.url)));
const calls=scenario.steps.filter(s=>s.call);
const person={author:"person",origin:{kind:"entered"},pending:false};
const assistant={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
const documents={model:true,pack:false};
const setup=scenario.setup.map(({id,operation,arguments:{target}})=>({id,operation,target}));
const requests={
  rotate:{id:"rotate-tool-apply",operation:"transform_pipe_run",arguments:{target:"run",run:{
    mode:"in_place",pipes:["run","body"],transform:{kind:"rotate",origin:{x:8,y:0,z:0,unit:"m"},
      axis:{x:0,y:0,z:1},angle:{value:90,unit:"deg"}},
  }}},
  split:{id:"split-tool-apply",operation:"split_pipe_run",arguments:{
    target:"run",split:{fraction:0.25,new_node:"join",new_pipe:"tail"},
  }},
};

function row(kind,id,values,source=person) {
  const fields=Object.fromEntries(Object.entries(values).map(([key,value])=>[key,{entered:{value,source}}]));
  return {kind,id,source,fields};
}
const q=(value,unit="m")=>({value,unit});
const node=(id,x,author)=>row("node",id,{x:q(x),y:q(0),z:q(0)},author);
const pipe=(id,from_node,to_node)=>row("pipe",id,{from_node,to_node,section:"S",material:"M",
  local_y_x:q(0,"1"),local_y_y:q(0,"1"),local_y_z:q(1,"1")});
const opening={schema_version:"1.0.0",project:row("project","project",{}),records:[
  row("material","M",{constitutive_basis:"homogeneous_isotropic_E_nu_v1",elastic_modulus:q(200,"GPa"),poisson_ratio:q(0.3,"1")}),
  row("section","S",{outside_diameter:q(200,"mm"),wall_thickness:q(10,"mm"),corrosion_allowance:q(0,"mm")}),
  node("a",8),node("b",12),node("c",14),pipe("run","a","b"),
  row("reducer","body",{from_node:"b",to_node:"c",geometry_source:"Invented span",rigid_body_length:q(2),
    end_a_size:q(200,"mm"),end_b_size:q(8,"in"),stiffness_behaviour_reference:"Rigid",component_weight:q(45,"kg"),
    centre_of_gravity_x:q(-1),centre_of_gravity_y:q(0),centre_of_gravity_z:q(-0.05),
    eccentric_offset_x:q(0),eccentric_offset_y:q(0.125),eccentric_offset_z:q(0)}),
  node("up",6),node("down",16),pipe("feed","up","a"),pipe("drain","c","down"),
]};

function edited(edit,source) {
  const doc=structuredClone(opening);
  function set(id,key,value) {
    doc.records.find(r=>r.id===id).fields[key]={entered:{value,source}};
  }
  if (edit==="rotate") {
    for (const [id,x] of [["b",12],["c",14]]) {
      set(id,"x",q(8));
      set(id,"y",q(x-8));
    }
    // Why: The quarter-turn leaves z fixed. The small cosine terms persist in the stored vectors.
    const c=Math.cos(Math.PI/2);
    set("body","centre_of_gravity_x",q(-c));
    set("body","centre_of_gravity_y",q(-1));
    set("body","eccentric_offset_x",q(-0.125));
    set("body","eccentric_offset_y",q(0.125*c));
  } else {
    // Why: The continuation retains the original pipe inputs, including the source at b.
    const tail=pipe("tail","a","b");
    tail.source=source;
    doc.records.push(node("join",8+(12-8)*0.25,source),tail);
    set("run","to_node","join");
    set("tail","from_node","join");
  }
  return doc;
}

function geometry(revision,edit) {
  const rotate=edit==="rotate", split=edit==="split";
  const points=[["a",8,0],["b",rotate?8:12,rotate?4:0],["c",rotate?8:14,rotate?6:0],["up",6,0],["down",16,0]];
  const members=[["run","a",split?"join":"b"],["body","b","c"],["feed","up","a"],["drain","c","down"]];
  if (split) {
    points.push(["join",9,0]);
    members.push(["tail","join","b"]);
  }
  return {revision,ends:[],points:points.map(([id,x,y])=>({id,metres:[x,y,0]})),
    connections:members.map(([id,from_node,to_node])=>({id,kind:id==="body"?"reducer":"pipe",nodes:{from_node,to_node}}))};
}

function layout({points,connections}) {
  const at=id=>points.find(p=>p.id===id).metres;
  return connections.map(({id,kind,nodes:{from_node:a,to_node:b}})=>{
    const delta=at(b).map((x,i)=>String(x-at(a)[i]));
    return [id,kind==="pipe"?"Straight pipe":"Reducer",a,b,"",...delta];
  });
}

function hash(document) {
  const bytes=JSON.stringify(document,(_,o)=>o && typeof o==="object" && !Array.isArray(o)
    ? Object.fromEntries(Object.keys(o).sort().map(k=>[k,o[k]])) : o);
  return createHash("sha256").update(bytes).digest("hex");
}

function changes(edit,after,change,request) {
  const positions=edit==="rotate"?[5,3,4,6]:[5,11,12];
  const snapshot=(doc,position)=>doc.records[position]?{position,record:doc.records[position]}:null;
  const records=positions.map(i=>({before:snapshot(opening,i),after:snapshot(after,i)}));
  const entries=edit==="rotate"?{}:{to_node:after.records[5].fields.to_node.entered};
  return [{...change,author:"assistant",request,entries,records,affected_loads:[]}];
}

export function checkMovementModel(actual,revision,edit,actor) {
  const document=edit?edited(edit,actor==="tool"?assistant:person):opening;
  assert.deepEqual(actual.document,document,"document at "+revision);
  assert.deepEqual(actual.geometry,geometry(revision,edit),"connections at "+revision);
  assert.equal(actual.state,hash(document),"state at "+revision);
  assert.equal(actual.revision,revision,"revision "+revision);
}

function compare(actions,steps) {
  const ids=scenario.steps.map(row=>row.id);
  assert.deepEqual(actions.map(row=>row.id),ids,"movement actions");
  assert.deepEqual(steps.map(row=>row.id),ids,"movement observations");
  assert.ok(steps.every(s=>s.status==="passed" && s.falsified==="failed"));
  const sent=actions.filter(a=>a.tool);
  assert.deepEqual(sent.map(a=>a.id),calls.map(s=>s.id),"movement calls");
  for (const [i,{id,tool}] of sent.entries()) {
    assert.equal(tool.name,calls[i].call.tool,id);
    assert.deepEqual(tool.input,calls[i].call.arguments,id+" input");
    assert.deepEqual(tool.key,{session:"window",sequence:i+1,request:"run-"+id},id+" identity");
  }
  const reply=id=>actions.find(a=>a.id===id).tool.result;
  const shown=(id,label,value)=>{
    const row=steps.find(s=>s.id===id);
    assert.deepEqual(row.observed,[{label,value,expected:value,falsified:"failed"}],id+" reading");
  };
  const history=[{step:1,author:"person",applied:true,documents,request:"fixture",scope:null,changes:setup}];
  let revision=2;
  function checkPhase(historyId,modelId,edit,actor) {
    assert.deepEqual(reply(historyId),{model:revision,pack:1,steps:history},historyId+" history");
    checkMovementModel(reply(modelId),revision,edit,actor);
    shown(historyId,"Window layout rows",JSON.stringify(layout(geometry(revision,edit))));
    shown(modelId,"Revision",String(revision));
  }
  checkPhase("opening","opening-model");
  for (const edit of ["rotate","split"]) for (const actor of ["panel","tool"]) {
    const tool=actor==="tool", prefix=edit+"-"+actor;
    const input=requests[edit];
    const source=tool?assistant:person;
    const after=edited(edit,source);
    const step=history.length+1;
    const request=tool?"run-"+input.id:"window";
    const scope=tool?{session:"window",sequence:calls.findIndex(s=>s.id===input.id)+1}:null;
    const change={id:tool?input.id:"entry-0",operation:input.operation,target:"run"};
    history.push({step,documents,scope,author:source.author,request,applied:true,changes:[change]});
    if (tool) assert.deepEqual(actions.find(a=>a.id===input.id).tool.input.arguments,input.arguments,input.id);
    for (const [move,phase,active] of [
      ["apply","layout",true],["undo","restored",false],["redo","redone",true],["reset","reset",false],
    ]) {
      revision++;
      history.at(-1).applied=active;
      const key=prefix+"-"+phase;
      const id=prefix+"-"+move;
      shown(id,"Revision",String(revision));
      checkPhase(move==="reset"?key+"-history":key,key+"-model",active?edit:undefined,actor);
      if (move==="apply") {
        const record=after.records[edit==="rotate"?4:11];
        const names={[record.id]:{kind:"node",name:null}};
        assert.deepEqual(reply(prefix+"-node"),{revision,state:hash(after),names,record},prefix+" node");
        shown(prefix+"-node","Revision",String(revision));
      }
      if (tool) {
        const applied=changes(edit,after,change,request);
        const expected=move==="apply"?{step,model:revision,pack:1,changes:applied}:
          {event:"history",model:revision,pack:1,movement:{author:"assistant",request:"run-"+id,
            documents,steps:[step],redo:active,changes:applied}};
        assert.deepEqual(reply(id),expected,id+" receipt");
      }
    }
  }
  return sent.filter(a=>a.tool.name==="read_model").length;
}

export function verifyRotateSplitWindow(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(s=>s.file===file);
  assert.equal(launches.length,1,"rotation and split launch");
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(s=>s.file===file);
  const count=compare(actions,steps);
  const failure=message=>error=>error instanceof assert.AssertionError && error.message.split("\n")[0]===message;
  for (const s of steps.filter(row=>row.items.length)) {
    assert.throws(()=>compare(actions,steps.filter(row=>row!==s)),failure("movement observations"));
    const wrong=structuredClone(s);
    wrong.observed[0].value=wrong.observed[0].expected="wrong";
    assert.throws(()=>compare(actions,steps.map(row=>row===s?wrong:row)),failure(s.id+" reading"));
  }
  function reject(id,reason,alter) {
    const trial=structuredClone(actions);
    alter(trial.find(a=>a.id===id).tool.result);
    assert.throws(()=>compare(trial,steps),failure(reason));
  }
  for (const {id,tool} of actions) {
    if (tool?.name==="read_history") reject(id,id+" history",r=>r.steps.at(-1).applied=!r.steps.at(-1).applied);
    if (tool?.name==="read_model") reject(id,"connections at "+tool.result.revision,r=>r.geometry.connections[2].nodes.to_node="b");
  }
  reject("rotate-tool-redone-model","document at 9",r=>r.document.records[6].fields.eccentric_offset_x.entered.source.pending=false);
  reject("split-tool-layout","split-tool-layout history",r=>r.steps[1].applied=true);
  reject("split-tool-redo","split-tool-redo receipt",r=>r.movement.steps=[4]);
  return count;
}
