import assert from "node:assert/strict";

const file = "steps/DEL-05-04/renumber.json";
const range = ["a", "b", "c"];
const run = {range, first:"10", step:"10"};
const numbers = ["10", "20", "30"];
const request = {id:"tool-apply",operation:"renumber_nodes",arguments:{target:"a",run}};
const calls = range.map((target,i)=>({
  id:request.id+"-"+i,operation:"rename_node",arguments:{target,values:{number:numbers[i]}},
}));
const record = (document,id) => document.records.find(row=>row.id===id);

function numbered(opening, author) {
  const document = structuredClone(opening);
  const pending = author === "assistant";
  const source = {author, pending, origin:{kind:pending ? "entered_by_assistant" : "entered"}};
  for (const [index,id] of range.entries()) {
    record(document,id).fields.number = {entered:{value:numbers[index],source}};
  }
  return document;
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
  const opening = reply("opening");
  const nodes = opening.document.records.filter(row=>row.kind==="node");
  assert.deepEqual(nodes.map(n=>[n.id,n.fields.number.entered.value]),
    [["c","40"],["a","20"],["spare","30"],["b","10"]]);
  assert.equal(record(opening.document,"a").fields.number.entered.source.note,"Previous drawing");
  for (const id of ["a","b"]) {
    const y=record(opening.document,id).fields.y.entered;
    assert.equal(y.value.value,0);
    assert.equal(y.source.note,"Survey "+id);
  }
  assert.equal(record(opening.document,"b").fields.name.entered.value,"Junction");
  for (const id of ["ab","bc"]) {
    const fields=record(opening.document,id).fields;
    assert.deepEqual([fields.from_node.entered.value,fields.to_node.entered.value],[...id]);
  }
  const panel=numbered(opening.document,"person");
  const tool=numbered(opening.document,"assistant");
  const views=[
    ["opening",2,opening.document],["previewed",2,opening.document],
    ["panel",3,panel],["panel-undo",4,opening.document],["panel-redo",5,panel],
    ["panel-restore",6,opening.document],["tool-previewed",6,opening.document],
    ["tool",7,tool],["tool-undo",8,opening.document],["tool-redo",9,tool],
  ];
  const reads=actions.filter(item=>item.tool?.name==="read_model");
  assert.deepEqual(reads.map(item=>item.id),views.map(([id])=>id));
  for (const [id,revision,expected] of views) {
    const actual=reply(id);
    assert.equal(actual.revision,revision,id);
    assert.deepEqual(actual.document,expected,id);
    const original=expected===panel ? "panel" : expected===tool ? "tool" : "opening";
    assert.equal(actual.state,reply(original).state,id);
  }
  for (const [actor,index] of [["panel",1],["tool",2]]) {
    const author=actor==="panel" ? "person" : "assistant";
    for (const suffix of ["","-undo","-redo"]) {
      const id=actor+suffix+"-history";
      const {steps}=reply(id);
      assert.equal(steps.length,index+1,id);
      const step=steps[index];
      assert.equal(step.author,author,id);
      assert.equal(step.request,index===1 ? "window" : "number-tool-apply",id);
      assert.equal(step.step,index+1,id);
      assert.equal(step.applied,suffix!=="-undo",id);
      assert.deepEqual(step.changes.map(({operation,target,values})=>({operation,target,values})),
        [{operation:request.operation,target:request.arguments.target,values:run}],id);
    }
    for (const [i,node] of [...range,"spare"].entries()) {
      shown((index===1 ? "" : "tool-")+"updated-"+node,"Node "+node,numbers[i] ?? "30");
    }
  }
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
  // Why: A neighbouring block edit must not supply a missing observation for this one.
  for (const id of ["order","operations","collision"]) {
    const altered=structuredClone(steps);
    altered.find(step=>step.id===id).observed[0].value="wrong";
    assert.throws(()=>compare(launches,altered),assert.AssertionError);
  }
  function reject(id,change) {
    const trial=structuredClone(launches);
    change(trial[0].actions.find(action=>action.id===id).tool.result);
    assert.throws(()=>compare(trial,steps),assert.AssertionError);
  }
  reject("tool-preview",r=>r.changes[0].expansion.operations.reverse());
  reject("tool-apply",r=>r.changes[0].expansion.selection.at(-1).nodes.pop());
  reject("panel-history",r=>r.steps[1].changes[0].values.range.reverse());
  reject("panel",r=>record(r.document,"spare").fields.number.entered.value="40");
  reject("panel-undo",r=>delete record(r.document,"a").fields.number.entered.source.note);
  reject("tool",r=>record(r.document,"c").fields.number.entered.source.pending=false);
  reject("tool-redo",r=>record(r.document,"bc").fields.from_node.entered.value="a");
  return count;
}
