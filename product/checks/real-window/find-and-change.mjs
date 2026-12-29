import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";

const fixture=JSON.parse(readFileSync(new URL("../../app/tests/fixtures/block-edits.json",import.meta.url),"utf8"));
const at=(doc,id)=>doc.records.find(row=>row.id===id);
const tag={name:"TAG",text:" 07 A "};
const kept={
  range:["line","leg","gate","stop","limit"],field:"name",find:"07 A",replace:"Surveyed",
};
const quantity={
  range:["push","same","weak","twin"],field:"force_y",find:{value:1,unit:"kN"},replace:{value:1000,unit:"N"},
};

function capture(results,name) {
  const file="steps/DEL-05-04/find-"+name+".json";
  const runs=results.launches.filter(row=>row.file===file);
  assert.equal(runs.length,1,file);
  const [{actions,failures}]=runs;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(row=>row.file===file);
  const plan=JSON.parse(readFileSync(new URL(file,import.meta.url))).steps;
  assert.deepEqual(steps.map(s=>s.id),plan.map(s=>s.id),name+" steps");
  assert.deepEqual(actions.map(a=>a.id),plan.map(s=>s.id),name+" actions");
  const calls=plan.filter(s=>s.call);
  const sent=actions.filter(a=>a.tool);
  assert.deepEqual(sent.map(a=>a.id),calls.map(s=>s.id),name+" calls");
  for(const [i,{id,tool}] of sent.entries()) {
    assert.equal(tool.name,calls[i].call.tool,id);
    assert.deepEqual(tool.input,calls[i].call.arguments,id+" input");
    assert.deepEqual(tool.key,{session:"window",sequence:i+1,request:"find-"+id},id+" identity");
  }
  assert.ok(steps.every(s=>s.status==="passed" && s.falsified==="failed"));
  return {steps,actions};
}

function edited(before,author,field,ids,value) {
  const doc=structuredClone(before);
  const pending=author==="assistant";
  const source={author,origin:{kind:pending ? "entered_by_assistant" : "entered"},pending};
  for(const id of ids) at(doc,id).fields[field]={entered:{value,source}};
  return doc;
}

const layout=[
  ["leg","Straight pipe","start","joint","","2","0","0"],
  ["gate","Valve","joint","end","","1","0","0"],
  ["outlet","Straight pipe","end","far","","3","0","0"],
];
const points=["start","joint","end","far"].map((id,i)=>({id,metres:[[0,2,3,6][i],0,0]}));
const support=(id,node)=>({kind:"support",id,nodes:{node}});
const connections=[
  {kind:"pipe",id:"leg",nodes:{from_node:"start",to_node:"joint"}},
  {kind:"valve",id:"gate",nodes:{from_node:"joint",to_node:"end"}},
  support("stop","joint"),support("limit","end"),
  {kind:"pipe",id:"outlet",nodes:{from_node:"end",to_node:"far"}},
  support("lower","far"),support("short","far"),support("absent","start"),
  ...["push","same","twin","weak","outside"].map(id=>({kind:"point_load",id,nodes:{node:"joint"}})),
];

export function checkFindModel(id,actual,revision,document=fixture) {
  const canonical=JSON.stringify(document,(_,v)=>v && typeof v==="object" && !Array.isArray(v)
    ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])) : v);
  assert.equal(actual.revision,revision,id+" revision");
  assert.deepEqual(actual.document,document,id+" document");
  assert.equal(actual.state,createHash("sha256").update(canonical).digest("hex"),id+" state");
  assert.deepEqual(actual.geometry,{revision,points,ends:[],connections},id+" geometry");
}

function current(doc,run) {
  return run.range.map(id=>{
    const {value,source}=at(doc,id).fields[run.field].entered;
    const text=run===kept ? value : value.value+" "+value.unit;
    return id+" · "+text+(source.pending ? " · Pending" : "");
  }).join("\n");
}

const documents={model:true,pack:false};
function history(run,revision,operation,sequence) {
  const tagged=run===kept;
  const offset=revision-(tagged ? 3 : 2);
  const steps=[];
  if (tagged) {
    const relabel={id:"relabel",operation:"rename_line",arguments:{target:"line",values:{name:"07 A"}}};
    steps.push({step:1,documents,author:"assistant",request:"find-relabel",applied:true,
      scope:{session:"window",sequence:2},changes:[{id:relabel.id,operation:relabel.operation,target:relabel.arguments.target}]});
  }
  const edit=id=>({id,operation,target:run.range[0],values:run});
  if (offset>=1) steps.push({step:steps.length+1,documents,author:"person",request:"window",scope:null,
    applied:offset===1 || offset===3,changes:[edit("entry-0")]});
  if (offset>=5) steps.push({step:steps.length+1,documents,author:"assistant",request:"find-tool-apply",
    scope:{session:"window",sequence},applied:offset!==6,changes:[edit("tool-apply")]});
  return {model:revision,pack:1,steps};
}

function check({steps,actions},run) {
  const tagged=run===kept;
  const reply=id=>actions.find(a=>a.id===id).tool.result;
  const shown=id=>steps.find(s=>s.id===id).observed[0].value;
  const before=tagged ? edited(fixture,"assistant","name",["line"],"07 A") : fixture;
  const written=tagged ? ["line","leg","gate","stop"] : ["push","twin"];
  const panel=edited(before,"person",run.field,written,run.replace);
  const tool=edited(before,"assistant",run.field,written,run.replace);
  const revision=tagged ? 3 : 2;
  const views=[
    ["opened",2,fixture],["opening",revision,before],["previewed",revision,before],
    ["panel",revision+1,panel],["panel-undo",revision+2,before],["panel-redo",revision+3,panel],
    ["panel-restore",revision+4,before],["tool-previewed",revision+4,before],
    ["tool",revision+5,tool],["tool-undo",revision+6,before],["tool-redo",revision+7,tool],
  ];
  const reads=actions.filter(a=>a.tool?.name==="read_model");
  assert.deepEqual(reads.map(a=>a.id),views.map(([id])=>id));
  for(const [id,rev,expected] of views) checkFindModel(id,reply(id),rev,expected);
  const target=run.range[0];
  const request={id:"tool-apply",operation:"find_and_change",arguments:{
    target,run:tagged ? {...run,range:{kept:tag}} : run,
  }};
  assert.deepEqual(actions.find(a=>a.id==="tool-apply").tool.input.arguments,request.arguments);
  const sequence=actions.find(a=>a.id==="tool-apply").tool.key.sequence;
  for (const [id,rev,doc] of views.slice(1)) {
    const name=id+"-history";
    assert.deepEqual(reply(name),history(run,rev,request.operation,sequence),name);
    if (id.endsWith("previewed")) continue;
    assert.equal(shown(name),JSON.stringify(layout),name+" layout");
    if (id==="opening" || id==="panel-restore") continue;
    assert.equal(shown(id+"-values"),current(doc,run),id+" values");
    assert.equal(shown(id),String(rev),id+" revision");
  }
  const operations=tagged ? ["Rename line","Set field","Set field","Rename support"] : ["Update load","Update load"];
  const matches=tagged ? written : ["push","same","twin"];
  assert.equal(shown("range"),run.range.join(" → "));
  assert.equal(shown("matches"),matches.map(id=>"Match · "+id+" · "+(tagged ? "Name · 07 A" :
    "Force Y · "+(id==="same" ? "1000 N" : "1 kN"))).join("\n"));
  assert.equal(shown("operations"),written.map((id,i)=>operations[i]+" · "+id).join("\n"));
  const preview=structuredClone(reply("tool-preview").changes[0]);
  const applied=reply("tool-apply").changes[0];
  for (const change of [preview,...preview.expansion.operations]) {
    assert.equal(change.request,"find-tool-preview");
    change.request="find-tool-apply";
  }
  assert.deepEqual(preview,applied,"preview and applied");
  for (const move of ["undo","redo"]) {
    const id="move-"+move;
    assert.deepEqual(reply(id).movement,{documents,steps:[tagged?3:2],author:"assistant",request:"find-"+id,
      redo:move==="redo",changes:[applied]},id+" movement");
  }
  assert.equal(applied.operation,request.operation);
  assert.deepEqual(applied.expansion.values,run);
  assert.deepEqual(applied.expansion.selection,[
    ...run.range.map(record=>({kind:"record",record})),
    ...matches.map(record=>({kind:"match",record,field:run.field,value:at(before,record).fields[run.field].entered.value})),
  ],"applied selection");
  assert.deepEqual(applied.expansion.operations.map(op=>op.target),written);
  assert.deepEqual(applied.expansion.operations.map(op=>op.operation.replaceAll("_"," ").toLowerCase()),
    operations.map(name=>name.toLowerCase()));
  return reads.length;
}

function refusals({actions,steps},byTool) {
  const reply=id=>actions.find(a=>a.id===id).tool.result;
  const reads=actions.filter(a=>a.tool?.name==="read_model");
  assert.deepEqual(reads.map(a=>a.id),["opened","matching-before","matching-after","absent-before","absent-after"]);
  for (const {id,tool} of reads) checkFindModel(id,tool.result,2);
  for (const prefix of ["matching","absent"]) {
    for (const suffix of ["-history","-after-history"]) {
      const id=prefix+suffix;
      assert.deepEqual(reply(id),{model:2,pack:1,steps:[]},id);
    }
    if (byTool) {
      const tool=actions.find(a=>a.id===prefix+"-denied").tool;
      const matching=prefix==="matching";
      const run={range:["leg"],field:matching ? "kept.TAG" : "kept",find:matching ? tag.text : "absent",replace:"New"};
      const request={id:prefix+"-denied",operation:"find_and_change",arguments:{target:"leg",run}};
      assert.equal(tool.name,request.operation);
      assert.equal(tool.input.id,request.id);
      assert.deepEqual(tool.input.arguments,request.arguments);
      assert.equal(tool.input.expected.model,2);
      const model={revision:2,state:reply(prefix+"-before").state};
      for (const key of ["before","after","visible"]) assert.deepEqual(tool[key],model,prefix+" "+key);
      assert.deepEqual(tool.refusal,{reason:"kept_attribute"},prefix+" reason");
      assert.equal(tool.result,null);
      assert.deepEqual(tool.events,[]);
    } else {
      assert.equal(steps.find(s=>s.id===prefix+"-alert").observed[0].value,"Cannot change a kept attribute");
    }
  }
  return reads.length;
}

export function verifyFindWindow(results) {
  assert.equal(results.window,"product");
  const names=capture(results,"kept");
  const loads=capture(results,"quantity");
  const denied=capture(results,"refusal");
  const rejected=capture(results,"refusal-tool");
  const count=check(names,kept)+check(loads,quantity)+refusals(denied,false)+refusals(rejected,true);
  const failure=message=>error=>error instanceof assert.AssertionError && error.message.split("\n")[0]===message;
  const reject=(run,id,alter,reason=id+" document")=>{
    const trial=structuredClone(run===kept ? names : loads);
    alter(trial.actions.find(a=>a.id===id).tool.result);
    assert.throws(()=>check(trial,run),failure(reason));
  };
  reject(kept,"panel",r=>at(r.document,"leg").kept[0].bytes.shift());
  reject(kept,"tool",r=>at(r.document,"limit").fields.gap.entered.value.value=1);
  reject(kept,"panel-undo",r=>delete at(r.document,"leg").fields.name.entered.source.note);
  reject(kept,"tool-redo",r=>at(r.document,"gate").fields.from_node.entered.value="end");
  reject(kept,"panel-history",r=>r.steps.at(-1).changes[0].values.range={kept:tag},"panel-history");
  reject(quantity,"panel",r=>at(r.document,"same").fields.force_y.entered.source.pending=false);
  reject(quantity,"tool",r=>at(r.document,"outside").fields.force_y.entered.value.unit="N");
  reject(quantity,"tool-preview",r=>r.changes[0].expansion.selection.splice(5,1),"preview and applied");
  reject(kept,"tool-history",r=>r.steps[1].applied=true,"tool-history");
  reject(quantity,"tool-undo",r=>r.geometry.connections[1].nodes.from_node="end","tool-undo geometry");
  reject(quantity,"panel-redo",r=>r.state="0".repeat(64),"panel-redo state");
  reject(quantity,"move-redo",r=>r.movement.steps=[1],"move-redo movement");
  const extra=structuredClone(denied);
  extra.actions.find(a=>a.id==="absent-after-history").tool.result.steps.push({});
  assert.throws(()=>refusals(extra,false),failure("absent-after-history"));
  const wrong=structuredClone(rejected);
  wrong.actions.find(a=>a.id==="matching-denied").tool.refusal.reason="stale";
  assert.throws(()=>refusals(wrong,true),failure("matching reason"));
  const changed=structuredClone(rejected);
  at(changed.actions.find(a=>a.id==="absent-after").tool.result.document,"leg").kept=[];
  assert.throws(()=>refusals(changed,true),failure("absent-after document"));
  return count;
}
