import assert from "node:assert/strict";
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
  assert.deepEqual(steps.map(s=>s.id),actions.map(a=>a.id));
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
  const states=new Map();
  for(const [id,rev,expected] of views) {
    const actual=reply(id);
    assert.equal(actual.revision,rev,id);
    assert.deepEqual(actual.document,expected,id);
    if (states.has(expected)) assert.equal(actual.state,states.get(expected),id);
    else states.set(expected,actual.state);
  }
  const target=run.range[0];
  const request={id:"tool-apply",operation:"find_and_change",arguments:{
    target,run:tagged ? {...run,range:{kept:tag}} : run,
  }};
  assert.deepEqual(actions.find(a=>a.id==="tool-apply").tool.input.arguments,request.arguments);
  const history=id=>reply(id+"-history").steps;
  assert.deepEqual(history("previewed"),history("opening"));
  assert.deepEqual(history("tool-previewed"),history("panel-restore"));
  for(const actor of ["panel","tool"]) {
    const base=history(actor==="panel" ? "opening" : "panel-restore");
    const all=history(actor);
    assert.deepEqual(all.slice(0,-1),base);
    const step=all.at(-1);
    assert.equal(step.step,base.length+1);
    assert.equal(step.author,actor==="panel" ? "person" : "assistant");
    assert.equal(step.request,actor==="panel" ? "window" : "find-tool-apply");
    assert.equal(step.applied,true);
    assert.deepEqual(step.changes.map(({operation,target,values})=>({operation,target,values})),
      [{operation:request.operation,target,values:run}]);
    assert.deepEqual(history(actor+"-undo"),[...base,{...step,applied:false}]);
    assert.deepEqual(history(actor+"-redo"),all);
  }
  assert.deepEqual(history("panel-restore"),history("panel-undo"));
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
  assert.deepEqual(preview,applied);
  assert.equal(applied.operation,request.operation);
  assert.deepEqual(applied.expansion.values,run);
  assert.deepEqual(applied.expansion.selection,[
    ...run.range.map(record=>({kind:"record",record})),
    ...matches.map(record=>({kind:"match",record,field:run.field,value:at(before,record).fields[run.field].entered.value})),
  ]);
  assert.deepEqual(applied.expansion.operations.map(op=>op.target),written);
  assert.deepEqual(applied.expansion.operations.map(op=>op.operation.replaceAll("_"," ").toLowerCase()),
    operations.map(name=>name.toLowerCase()));
  return reads.length;
}

function refusals({actions,steps}) {
  const reply=id=>actions.find(a=>a.id===id).tool.result;
  for (const prefix of ["matching","absent"]) {
    const before=reply(prefix+"-before");
    assert.deepEqual(before.document,fixture);
    assert.deepEqual(reply(prefix+"-after"),before);
    assert.deepEqual(reply(prefix+"-after-history"),reply(prefix+"-history"));
    assert.equal(steps.find(s=>s.id===prefix+"-alert").observed[0].value,"Cannot change a kept attribute");
  }
  return 4;
}

export function verifyFindWindow(results) {
  assert.equal(results.window,"product");
  const names=capture(results,"kept");
  const loads=capture(results,"quantity");
  const denied=capture(results,"refusal");
  const count=check(names,kept)+check(loads,quantity)+refusals(denied);
  const reject=(run,id,alter)=>{
    const trial=structuredClone(run===kept ? names : loads);
    alter(trial.actions.find(a=>a.id===id).tool.result);
    assert.throws(()=>check(trial,run),assert.AssertionError);
  };
  reject(kept,"panel",r=>at(r.document,"leg").kept[0].bytes.shift());
  reject(kept,"tool",r=>at(r.document,"limit").fields.gap.entered.value.value=1);
  reject(kept,"panel-undo",r=>delete at(r.document,"leg").fields.name.entered.source.note);
  reject(kept,"tool-redo",r=>at(r.document,"gate").fields.from_node.entered.value="end");
  reject(kept,"panel-history",r=>r.steps.at(-1).changes[0].values.range={kept:tag});
  reject(quantity,"panel",r=>at(r.document,"same").fields.force_y.entered.source.pending=false);
  reject(quantity,"tool",r=>at(r.document,"outside").fields.force_y.entered.value.unit="N");
  reject(quantity,"tool-preview",r=>r.changes[0].expansion.selection.splice(5,1));
  const extra=structuredClone(denied);
  extra.actions.find(a=>a.id==="absent-after-history").tool.result.steps.push({});
  assert.throws(()=>refusals(extra),assert.AssertionError);
  return count;
}
