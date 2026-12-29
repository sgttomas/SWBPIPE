import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {createHash} from "node:crypto";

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
function hash(o){
  const s=JSON.stringify(o,(_,x)=>x&&typeof x==="object"&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
  return createHash("sha256").update(s).digest("hex");
}
const guide=node=>({node,family:"guide",restraints:["UY"]});
const pull=(node,n)=>({node,axes:"model",force_y:q(n,"N")});
opening.records.push(row("support","guide-a",guide("a")),row("support","guide-b",guide("b")),
 row("case","external",{category:"Independent",loads:["pull-a","pull-b"],pressure_regions:[]}),
 row("point_load","pull-a",pull("a",-150)),row("point_load","pull-b",pull("b",-300)));
function repeated(joined,source,count=2) {
 const d=structuredClone(opening),r=d.records;
 const loads=r[7].fields.loads.entered;
 loads.source=source;
 for(const [from,to,x,other] of [["b","c",2,"a1"],["c","d",4,"a2"]].slice(0,count)){
  const a=joined?from:other;
  const id=from+to;
  if(!joined)r.push(row("node",a,xyz(x,0,0,"m"),source));
  const part=row("pipe",id,{...pipe(a,to),...carried(0.125,0),...lump(0.5,0)},source);
  part.fields.added_weight.entered.source={...source,note:"Measured rate"};
  part.fields.offset_x.entered.source={...source,note:"Original arm"};
  r.push(row("node",to,{...xyz(x+2,0,0,"m"),name:"Start"},source),part);
  if(!joined)r.push(row("support",id+":guide-a",guide(a),source));
  r.push(row("support",id+":guide-b",guide(to),source));
  if(!joined){r.push(row("point_load",id+":pull-a",pull(a,-150),source));loads.value.push(id+":pull-a");}
  r.push(row("point_load",id+":pull-b",pull(to,-300),source));
  loads.value.push(id+":pull-b");
 }
 return d;
}

const documents={model:true,pack:false};
const stages=[
  ["opening",2,0],["unchanged",2,0],["previewed",2,0],
  ["panel",3,1],["panel-undo",4,0],["panel-redo",5,1],["panel-reset",6,0],
  ["tool-previewed",6,0],["tool",7,2],["tool-undo",8,0],["tool-redo",9,2],
];
const transitions=new Map([["tool-apply",7],["tool-move-undo",8],["tool-move-redo",9]]);
const files=["joined","apart"].map(mode=>{
  const file="steps/DEL-05-04/repeat-"+mode+".json";
  const spec=JSON.parse(readFileSync(new URL(file,import.meta.url)));
  const joined=mode==="joined";
  const models=[opening,repeated(joined,person),repeated(joined,assistant)];
  const states=new Map(stages.map(([,revision,i])=>[revision,{revision,state:hash(models[i])}]));
  const copies=[["bc","c","a1",2000,"mm"],["cd","d","a2",4,"m"]].map(([feed,b,a,x,unit])=>({
    identities:joined?{feed,b}:{feed,b,a},transform:{kind:"translate",translation:{x,y:0,z:0,unit}},
  }));
  const run={range:["feed"],placement:joined?{mode,start:"a",end:"b"}:{mode},copies};
  const request={id:"tool-apply",operation:"repeat_pattern",arguments:{target:"feed",run}};
  return {file,spec,joined,models,states,request};
});

function omissions(node,prefix) {
  const load=n=>({...pull(node,n),case:"external"});
  return [
    {kind:"omitted",record:"guide-a",retained:prefix+"guide-b",omitted_values:guide(node),retained_values:guide(node)},
    {kind:"omitted",record:"pull-a",retained:prefix+"pull-b",omitted_values:load(-150),retained_values:load(-300)},
  ];
}

function receipt({joined,models,request}) {
  const selection=[{kind:"record",record:"feed"}];
  const values=request.arguments.run;
  const common={author:"assistant",request:"repeat-tool-apply",target:"feed",entries:{},affected_loads:[]};
  const rows=[opening.records,repeated(joined,assistant,1).records,models[2].records];
  function difference(from,to) {
    const snapshot=(records,position)=>({position,record:records[position]});
    const kept=[4,7].map(i=>({before:snapshot(from,i),after:snapshot(to,i)}));
    return [...kept,...to.slice(from.length).map((_,i)=>({before:null,after:snapshot(to,from.length+i)}))];
  }
  const operations=values.copies.map(({identities,transform},index)=>{
    const run={mode:"copy",pipes:["feed"],identities:{...identities},transform};
    const target=index?"c":"b";
    const prefix=index?"bc:":"";
    const observations=joined?omissions(target,prefix):[];
    selection.push(...observations);
    if(joined){
      run.join={source:"a",target};
      run.identities.a=target;
    }
    // Why: Later copies use the original attachments even after the first join.
    if(joined||index)run.resolved={repeat:{
      members:["a","b","feed","guide-a","guide-b","pull-a","pull-b"],
      omissions:{observations,excluded:joined?["guide-a","pull-a"]:[],normal:joined?{"guide-a":prefix+"guide-b"}:{},
        withheld:joined?{external:["pull-a"]}:{}},
    }};
    const call={id:request.id+"-"+index,operation:"transform_pipe_run",arguments:{target:"feed",run}};
    return {...common,...call,records:difference(rows[index],rows[index+1])};
  });
  return {...common,id:request.id,operation:request.operation,records:difference(rows[0],rows[2]),
    expansion:{selection,operations,values}};
}

function geometry(doc,revision) {
  const points=[],connections=[];
  for(const row of doc.records){
    if(row.kind==="node")points.push({id:row.id,metres:[row.fields.x.entered.value.value,0,0]});
    if(["pipe","point_load","support"].includes(row.kind)){
      const nodes=Object.fromEntries(Object.entries(row.fields).filter(([k])=>k.endsWith("node")).map(([k,v])=>[k,v.entered.value]));
      connections.push({id:row.id,kind:row.kind,nodes});
    }
  }
  return {points,connections,revision,ends:[]};
}

function history(spec,request,revision,i) {
  const steps=[{step:1,author:"person",applied:true,documents,scope:null,request:"fixture",
    changes:spec.setup.map(({id,operation,arguments:{target}})=>({id,operation,target}))}];
  const change=id=>({id,operation:request.operation,target:"feed",values:request.arguments.run});
  if(revision>=3)steps.push({step:2,author:"person",applied:i===1,request:"window",scope:null,documents,changes:[change("entry-0")]});
  const sequence=spec.steps.filter(s=>s.call).findIndex(s=>s.id==="tool-apply")+1;
  if(revision>=7)steps.push({step:3,author:"assistant",applied:i===2,request:"repeat-tool-apply",
    scope:{session:"window",sequence},documents,changes:[change("tool-apply")]});
  return {steps,model:revision,pack:1};
}

function compare(context,actions,steps) {
  const {spec,joined,models,states,request}=context;
  assert.deepEqual(actions.map(a=>a.id),spec.steps.map(s=>s.id),"repeat actions");
  assert.deepEqual(steps.map(s=>s.id),spec.steps.map(s=>s.id),"repeat steps");
  assert.ok(steps.every(s=>s.status==="passed"&&s.falsified==="failed"));
  const tools=new Map(actions.filter(a=>a.tool).map(a=>[a.id,a.tool]));
  const result=id=>tools.get(id).result;
  const calls=spec.steps.filter(s=>s.call);
  assert.deepEqual([...tools.keys()],calls.map(s=>s.id),"repeat calls");
  for(const [i,{id,call}] of calls.entries()){
    const tool=tools.get(id);
    assert.equal(tool.name,call.tool,id);
    assert.deepEqual(tool.input,call.arguments,id+" input");
    const key={session:"window",sequence:i+1,request:"repeat-"+id};
    for(const phase of ["key","started","ended"])assert.deepEqual(tool[phase],key,id+" "+phase);
    const before=call.arguments.expected.model;
    const after=transitions.get(id)??before;
    assert.deepEqual(tool.before,states.get(before),id+" before");
    assert.deepEqual(tool.after,states.get(after),id+" after");
    assert.deepEqual(tool.visible,states.get(after),id+" visible");
  }
  assert.deepEqual(tools.get("tool-preview").input.arguments,{changes:[request]},"preview request");
  assert.deepEqual(tools.get("tool-apply").input.arguments,request.arguments,"repeat request");
  function shown(id,label,value) {
    assert.deepEqual(steps.find(s=>s.id===id)?.observed,[{label,value,expected:value,falsified:"failed"}],id+" observation");
  }
  const reads=actions.filter(a=>a.tool?.name==="read_model");
  assert.deepEqual(reads.map(a=>a.id),stages.map(([id])=>id),"repeat models");
  for(const [id,rev,i] of stages) {
    const model=result(id);
    assert.deepEqual(model.document,models[i],id+" document");
    assert.equal(model.revision,rev,id+" revision");
    assert.equal(model.state,states.get(rev).state,id+" hash");
    assert.deepEqual(model.geometry,geometry(models[i],rev),id+" geometry");
    assert.deepEqual(result(id+"-history"),history(spec,request,rev,i),id+" history");
    const rows=[["feed","a","b"]];
    if(i)rows.push(["bc",joined?"b":"a1","c"],["cd",joined?"c":"a2","d"]);
    shown(id,"Revision",String(rev));
    shown(id+"-history","Window layout rows",JSON.stringify(rows.map(([pipe,a,b])=>[pipe,"Straight pipe",a,b,"","2","0","0"])));
  }
  shown("conflict","Change refused",joined?"Give distinct, unpadded copy identities for b and c":"Copy identity c is already in use");
  shown("resolved","Resolved operations","Transform pipe run · feed\nTransform pipe run · feed");
  if(joined)for(const [node,prefix] of [["b",""],["c","bc:"]]){
    const support=["Family","guide","Node",node,"Restraints","UY"];
    const load=f=>["Axes","model","Case","external","Force Y",f+" N","Node",node];
    shown("guide-at-"+node,"At the join · guide-a → "+prefix+"guide-b",[...support,...support].join("\n"));
    shown("pull-at-"+node,"At the join · pull-a → "+prefix+"pull-b",[...load(-150),...load(-300)].join("\n"));
  }
  const expected=receipt(context);
  const preview=structuredClone(result("tool-preview").changes);
  for(const c of [preview[0],...preview[0].expansion.operations]){
    assert.equal(c.request,"repeat-tool-preview");
    c.request="repeat-tool-apply";
  }
  assert.deepEqual(preview,[expected],"preview receipt");
  assert.deepEqual(result("tool-apply").changes,[expected],"applied receipt");
  for(const move of ["undo","redo"]){
    const id="tool-move-"+move;
    assert.deepEqual(result(id).movement,{steps:[3],documents,author:"assistant",request:"repeat-"+id,
      redo:move==="redo",changes:[expected]},id+" movement");
  }
  return reads.length;
}

function challenge(context,actions,steps) {
  const failure=message=>e=>e instanceof assert.AssertionError && e.message.split("\n")[0]===message;
  function reject(id,message,alter) {
    const trial=structuredClone(actions);
    alter(trial.find(a=>a.id===id).tool);
    assert.throws(()=>compare(context,trial,steps),failure(message));
  }
  for(const [id,rev] of transitions)for(const phase of ["before","after","visible"]){
    reject(id,id+" "+phase,t=>t[phase].state=context.states.get(phase==="before"?rev:rev-1).state);
  }
  for(const s of steps.filter(row=>row.items.length)){
    assert.throws(()=>compare(context,actions,steps.filter(row=>row!==s)),failure("repeat steps"));
    const wrong=structuredClone(s);
    wrong.observed[0].expected=wrong.observed[0].value="wrong";
    assert.throws(()=>compare(context,actions,steps.map(row=>row===s?wrong:row)),failure(s.id+" observation"));
  }
  for(const [id,,i] of stages){
    reject(id,id+" hash",t=>t.result.state="0".repeat(64));
    reject(id+"-history",id+" history",t=>t.result.steps.at(-1).applied=!t.result.steps.at(-1).applied);
    if(i){
      const other=context.joined?"a1":"b";
      reject(id,id+" geometry",t=>t.result.geometry.connections.find(r=>r.id==="bc").nodes.from_node=other);
      reject(id,id+" document",t=>t.result.document.records.find(r=>r.id==="bc").fields.from_node.entered.value=other);
    }
  }
  reject("unchanged","unchanged document",t=>t.result.document.records.pop());
  reject("panel-redo","panel-redo document",t=>t.result.document.records[7].fields.loads.entered.value.pop());
  reject("tool-redo","tool-redo document",t=>t.result.document.records.at(-1).fields.force_y.entered.source.pending=false);
  reject("tool-preview","preview receipt",t=>t.result.changes[0].expansion.operations.pop());
  reject("tool-apply","applied receipt",t=>t.result.changes[0].expansion.operations.reverse());
  if(context.joined)for(const key of ["omitted_values","retained_values"]){
    reject("tool-preview","preview receipt",t=>t.result.changes[0].expansion.selection[4][key].force_y.value=0);
  }
}

export function verifyRepeatWindow(results) {
  assert.equal(results.window,"product");
  let count=0;
  for(const context of files){
    const launches=results.launches.filter(l=>l.file===context.file);
    assert.equal(launches.length,1,context.file+" launch");
    const [{actions,failures}]=launches;
    assert.deepEqual(failures,[]);
    const steps=results.steps.filter(s=>s.file===context.file);
    count+=compare(context,actions,steps);
    challenge(context,actions,steps);
  }
  return count;
}
