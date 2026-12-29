import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {createHash} from "node:crypto";

const file="steps/DEL-05-04/generate.json";
const spec=JSON.parse(readFileSync(new URL(file,import.meta.url)));
const person={author:"person",origin:{kind:"entered"},pending:false};
const assistant={author:"assistant",origin:{kind:"entered_by_assistant"},pending:true};
const q=(value,unit)=>({value,unit});
const xyz=(x,y,z,unit)=>({x:q(x,unit),y:q(y,unit),z:q(z,unit)});
const pipe=(from_node,to_node)=>({from_node,to_node,section:"S",material:"M",
  local_y_x:q(0,"1"),local_y_y:q(0,"1"),local_y_z:q(1,"1")});
const row=(kind,id,values,source=person)=>({kind,id,source,fields:Object.fromEntries(
 Object.entries(values).map(([key,value])=>[key,{entered:{value,source}}]))});
const carried=(x,y)=>({offset_x:q(x,"m"),offset_y:q(y,"m"),offset_z:q(0,"m"),added_weight:q(9,"N/m")});
const lump=(x,y)=>({component_weight:q(45,"kg"),centre_of_gravity_x:q(x,"m"),centre_of_gravity_y:q(y,"m"),centre_of_gravity_z:q(0,"m")});
const supply=row("pipe","feed",{...pipe("a","b"),...carried(0.125,0),...lump(0.5,0)});
supply.fields.added_weight.entered.source={...person,note:"Measured rate"};
supply.fields.offset_x.entered.source={...person,note:"Original arm"};
const opening={schema_version:"1.0.0",project:row("project","project",{}),records:[
  row("material","M",{constitutive_basis:"homogeneous_isotropic_E_nu_v1",elastic_modulus:q(200,"GPa"),poisson_ratio:q(0.3,"1")}),
  row("section","S",{outside_diameter:q(200,"mm"),wall_thickness:q(10,"mm"),corrosion_allowance:q(0,"mm")}),
  row("node","a",xyz(0,0,0,"m")),row("node","b",{...xyz(2,0,0,"m"),name:"Start"}),supply,
]};
// Why: The copied leg turns from +X to +Y. The point weight follows only the first part.
function generated(source){
  const doc=structuredClone(opening);
  for(const [id,x,y,unit] of [["bc",2000,1000,"mm"],["cd",2000,2000,"mm"],["de",3,2,"m"],["ef",4,2,"m"]]){
    const values=pipe(...id);
    if(unit==="mm")Object.assign(values,carried(0,0.125));
    if(id==="bc")Object.assign(values,lump(0,0.5));
    const member=row("pipe",id,values,source);
    if(unit==="mm")member.fields.added_weight.entered.source={...source,note:"Measured rate"};
    doc.records.push(row("node",id[1],xyz(x,y,0,unit),source),member);
  }
  return doc;
}
const models=[opening,generated(person),generated(assistant)];
function hash(o){
  const s=JSON.stringify(o,(_,x)=>x&&typeof x==="object"&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
  return createHash("sha256").update(s).digest("hex");
}
const docs={model:true,pack:false};
const stages=[
  ["opening",2,0],["unchanged",2,0],["previewed",2,0],
  ["panel",3,1],["panel-undo",4,0],["panel-redo",5,1],["panel-reset",6,0],
  ["tool-previewed",6,0],["tool",7,2],["tool-undo",8,0],["tool-redo",9,2],
];
const request={id:"tool-apply",operation:"generate_run",arguments:{target:"b",run:{legs:[
  {copy_from:"feed",geometry:{length:q(2000,"mm"),direction:{x:0,y:2,z:0}},parts:[{node:"c",pipe:"bc"},{node:"d",pipe:"cd"}]},
  {section:"S",material:"M",local_y:{x:0,y:0,z:1},geometry:{to:{x:4,y:2,z:0,unit:"m"}},
    parts:[{node:"e",pipe:"de"},{node:"f",pipe:"ef"}]},
]}}};
const base={step:1,author:"person",applied:true,documents:docs,scope:null,request:"fixture",
 changes:spec.setup.map(({id,operation,arguments:{target}})=>({id,operation,target}))};
const edit=id=>({id,operation:request.operation,target:"b",values:request.arguments.run});
const sequence=spec.steps.filter(s=>s.call).findIndex(s=>s.id==="tool-apply")+1;
const identities=new Map(stages.map(([,revision,index])=>[revision,{revision,state:hash(models[index])}]));
const transitions=new Map([["tool-apply",7],["tool-move-undo",8],["tool-move-redo",9]]);

export function checkGenerateEnvelope(id,tool,before) {
  const after=transitions.get(id)??before;
  assert.deepEqual(tool.before,identities.get(before),id+" before");
  assert.deepEqual(tool.after,identities.get(after),id+" after");
  assert.deepEqual(tool.visible,identities.get(after),id+" visible");
}

function expectedExpansion() {
  const create=spec.setup[2].operation, connect=spec.setup[4].operation;
  const snapshot=i=>({position:i,record:models[2].records[i]});
  const added=i=>({before:null,after:snapshot(i)});
  const retained={before:snapshot(4),after:snapshot(4)};
  const operations=[];
  for (const [i,row] of models[2].records.entries()) {
    if (i<5) continue;
    const copy=i===6 || i===8;
    const id=request.id+"-"+operations.length;
    const target=copy?"feed":row.id;
    const values=Object.fromEntries(Object.entries(row.fields).map(([k,v])=>[k,v.entered.value]));
    const entries=Object.fromEntries(Object.entries(row.fields).map(([k,v])=>[k,v.entered]));
    const source={id,operation:"transform_pipe_run",arguments:{target,run:{
      identities:{feed:row.id},mode:"copy",pipes:["feed"],
      resolved:{leg:{first:i===6,values:{from_node:values.from_node,to_node:values.to_node}}},
      transform:{kind:"translate",translation:{unit:"m",x:0,y:0,z:0}},
    }}};
    const call=copy?source:{id,operation:row.kind==="node"?create:connect,arguments:{target,position:i,values}};
    operations.push({...call,target,author:"assistant",request:"gen-tool-apply",entries:copy?{}:entries,
      affected_loads:[],records:copy?[retained,added(i)]:[added(i)]});
  }
  return {id:request.id,operation:request.operation,target:"b",author:"assistant",request:"gen-tool-apply",
    entries:{},affected_loads:[],records:[added(5),retained,...[6,7,8,9,10,11,12].map(added)],
    expansion:{selection:["b","feed"].map(record=>({kind:"record",record})),values:request.arguments.run,operations}};
}

export function checkGeneratedModel(id,actual) {
  const [,rev,model]=stages.find(([name])=>name===id);
  const doc=models[model];
  assert.deepEqual(actual.document,doc,id+" document");
  assert.equal(actual.revision,rev,id+" revision");
  assert.equal(actual.state,hash(doc),id+" hash");
}

function compare(actions,steps) {
  assert.deepEqual(actions.map(a=>a.id),spec.steps.map(s=>s.id),"generation actions");
  assert.deepEqual(steps.map(s=>s.id),spec.steps.map(s=>s.id),"generation steps");
  assert.ok(steps.every(s=>s.status==="passed" && s.falsified==="failed"));
  const receipt=id=>actions.find(a=>a.id===id).tool;
  const reply=id=>receipt(id).result;
  const shown=(id,label,value)=>assert.deepEqual(steps.find(s=>s.id===id).observed,
    [{label,value,expected:value,falsified:"failed"}],id+" observation");
  const calls=spec.steps.filter(s=>s.call);
  assert.deepEqual(actions.filter(a=>a.tool).map(a=>a.id),calls.map(s=>s.id),"generation calls");
  for(const [i,{id,call}] of calls.entries()) {
    assert.equal(receipt(id).name,call.tool,id);
    assert.deepEqual(receipt(id).input,call.arguments,id+" input");
    const key={session:"window",sequence:i+1,request:"gen-"+id};
    for (const phase of ["key","started","ended"]) assert.deepEqual(receipt(id)[phase],key,id+" "+phase);
    checkGenerateEnvelope(id,receipt(id),call.arguments.expected.model);
  }
  assert.deepEqual(receipt("tool-preview").input.arguments,{changes:[request]},"generation preview");
  assert.deepEqual(receipt("tool-apply").input.arguments,request.arguments,"generation input");
  const reads=actions.filter(a=>a.tool?.name==="read_model");
  assert.deepEqual(reads.map(a=>a.id),stages.map(([id])=>id),"generation models");
  for(const [id,rev,model] of stages){
    const r=reply(id);
    checkGeneratedModel(id,r);
    const points=[["a",0,0],["b",2,0]], members=[["feed","a","b"]];
    if(model){
      points.push(["c",2,1],["d",2,2],["e",3,2],["f",4,2]);
      for(const pipe of ["bc","cd","de","ef"])members.push([pipe,...pipe]);
    }
    assert.deepEqual(r.geometry,{revision:rev,ends:[],points:points.map(([id,x,y])=>({id,metres:[x,y,0]})),
      connections:members.map(([id,from_node,to_node])=>({id,kind:"pipe",nodes:{from_node,to_node}}))},id+" geometry");
    shown(id,"Revision",String(rev));
    const point=id=>points.find(p=>p[0]===id);
    const rows=members.map(([pipe,a,b])=>[pipe,"Straight pipe",a,b,"",
      String(point(b)[1]-point(a)[1]),String(point(b)[2]-point(a)[2]),"0"]);
    shown(id+"-history","Window layout rows",JSON.stringify(rows));
    const history=[base];
    if(rev>=3)history.push({step:2,author:"person",applied:model===1,request:"window",scope:null,documents:docs,changes:[edit("entry-0")]});
    if(rev>=7)history.push({step:3,author:"assistant",applied:model===2,request:"gen-tool-apply",scope:{session:"window",sequence},documents:docs,changes:[edit("tool-apply")]});
    assert.deepEqual(reply(id+"-history"),{steps:history,model:rev,pack:1},id+" history");
  }
  const expected=expectedExpansion();
  const preview=structuredClone(reply("tool-preview").changes);
  for (const change of [preview[0],...preview[0].expansion.operations]) {
    assert.equal(change.request,"gen-tool-preview");
    change.request="gen-tool-apply";
  }
  assert.deepEqual(preview,[expected],"preview receipt");
  assert.deepEqual(reply("tool-apply").changes,[expected],"applied receipt");
  const names=expected.expansion.operations.map(op=>{
    const name=op.operation[0].toUpperCase()+op.operation.slice(1).replaceAll("_"," ");
    return name+" · "+op.target;
  });
  shown("resolved","Resolved operations",names.join("\n"));
  shown("missing","Change refused","Leg 2 needs material");
  for (const move of ["undo","redo"]) {
    const id="tool-move-"+move;
    assert.deepEqual(reply(id).movement,{steps:[3],documents:docs,author:"assistant",request:"gen-"+id,
      redo:move==="redo",changes:[expected]},id+" movement");
  }
  return reads.length;
}

export function verifyGenerateWindow(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(l=>l.file===file);
  assert.equal(launches.length,1,"generate launch");
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(s=>s.file===file);
  const count=compare(actions,steps);
  const failure=message=>e=>e instanceof assert.AssertionError && e.message.split("\n")[0]===message;
  for (const [id,rev] of transitions) {
    for (const phase of ["before","after","visible"]) {
      const trial=structuredClone(actions);
      const tool=trial.find(a=>a.id===id).tool;
      tool[phase].state=identities.get(phase==="before"?rev:rev-1).state;
      assert.throws(()=>compare(trial,steps),failure(id+" "+phase));
    }
  }
  function reject(id,message,alter) {
    const trial=structuredClone(actions);
    alter(trial.find(a=>a.id===id).tool.result);
    assert.throws(()=>compare(trial,steps),failure(message));
  }
  for (const s of steps.filter(row=>row.items.length)) {
    assert.throws(()=>compare(actions,steps.filter(row=>row!==s)),failure("generation steps"));
    const wrong=structuredClone(s);
    wrong.observed[0].expected=wrong.observed[0].value="wrong";
    assert.throws(()=>compare(actions,steps.map(row=>row===s?wrong:row)),failure(s.id+" observation"));
  }
  for(const [id,,model] of stages){
    reject(id,id+" hash",r=>r.state="0".repeat(64));
    reject(id+"-history",id+" history",r=>r.steps.at(-1).applied=!r.steps.at(-1).applied);
    if (model) {
      reject(id,id+" document",r=>r.document.records[8].fields.component_weight=r.document.records[6].fields.component_weight);
      reject(id,id+" geometry",r=>r.geometry.connections[2].nodes.from_node="a");
    }
  }
  reject("unchanged","unchanged document",r=>r.document.records.pop());
  reject("panel","panel document",r=>r.document.records[6].fields.centre_of_gravity_y.entered.value.value=0);
  reject("panel-redo","panel-redo document",r=>r.document.records[8].fields.offset_y.entered.value.value=0.25);
  reject("tool","tool document",r=>delete r.document.records[8].fields.added_weight.entered.source.note);
  reject("tool-redo","tool-redo document",r=>r.document.records[5].fields.x.entered.source.pending=false);
  reject("tool-preview","preview receipt",r=>r.changes[0].expansion.operations.pop());
  reject("tool-apply","applied receipt",r=>r.changes[0].expansion.operations.reverse());
  return count;
}
