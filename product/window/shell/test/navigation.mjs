import assert from "node:assert/strict";
import {test} from "node:test";
import {copyFileSync,readdirSync,readFileSync} from "node:fs";
import {basename,join} from "node:path";
import {distant,inventory,junction,pairs,places,results} from "./navigation-cases.mjs";

const edits=[
  ["bend","elbow0","flexibility_in_plane",1.45,"1"],["valve","gate1","component_weight",48,"kg"],
  ["material","M","elastic_modulus",202,"GPa"],["section","S","wall_thickness",9,"mm"],
  ["support","fix1","name","Back anchor"],["point-load","thrust0","force_y",-160,"N"],
];

function checkEdit(rows, [tag,id,field,value,unit]) {
  const frames=["original","edit","undo","redo","again-undo"].map(s=>rows[tag+"-"+s].navigation.native);
  const before=frames[0].view.document;
  const after=structuredClone(before);
  after.records.find(r=>r.id===id).fields[field]={entered:{
    value:unit ? {value,unit} : value, source:{author:"person",pending:false,origin:{kind:"entered"}},
  }};
  for (const [i,{view,history}] of frames.entries()) {
    const changed=i%2===1;
    assert.equal(view.revision,frames[0].view.revision+i,tag);
    assert.deepEqual(view.document,changed?after:before,tag);
    assert.equal(history.model,view.revision,tag);
    if (!i) continue;
    assert.deepEqual(history.steps.slice(0,-1),frames[0].history.steps,tag);
    const last=history.steps.at(-1);
    assert.equal(last.author,"person");
    assert.equal(last.applied,changed);
    assert.deepEqual(last.changes.map(c=>c.target),[id]);
    if(i>=3) assert.deepEqual(history.steps,frames[i-2].history.steps);
  }
}

function checkPlace(mark,target) {
  if (target.before) return assert.deepEqual(mark.before,[false,false],"target already on screen");
  const {kind,id,line}=target;
  const key=({point_load:"load",bend:"component",valve:"component"})[kind] ?? kind;
  assert.deepEqual(mark.input,[kind,id]);
  assert.deepEqual(mark.keys,[[key,id]]);
  assert.deepEqual(mark.layout,[[line,true]]);
  if (target.browser) assert.deepEqual(mark.browser,[[kind,id,true]]);
  assert.deepEqual(mark.labels.map(pair=>pair[0]),["Select "+kind+" "+id+" in drawing"]);
  const [highlight,restored,other]=mark.delta;
  assert.ok(highlight>0 && restored===0 && other===0,
    `${kind} ${id} changed pixels at selection ${highlight}, after restore ${restored}, at unselected item ${other}`);
}

function checkRetained(rows,model,editable) {
  for (const {tool,navigation:mark,id} of Object.values(rows)) {
    if (!mark?.attribute) continue;
    const record=tool.result.record;
    const original=model.records.find(item=>item.id===record.id);
    assert.deepEqual(mark.selected,[[record.kind,record.id]],id+" selected record");
    assert.deepEqual(mark.nativeRecord,record,id+" window and tool record");
    assert.deepEqual(record.kept,original.kept);
    assert.deepEqual(record.source,original.source);
    const [attr]=original.kept;
    const [which,value,readOnly]=mark.attribute;
    assert.equal(which,attr.id);
    assert.equal(mark.fileSource,attr.file+" · "+attr.source_record,id+" displayed origin");
    assert.deepEqual([...Buffer.from(value)],attr.bytes);
    assert.equal(readOnly,true);
    if (id.startsWith("read-")) {
      assert.deepEqual(record,original);
      assert.deepEqual(mark.attempts,[[false,value],[false,value]],id+" protected input");
      const refusal="Unknown or repeated edit to "+record.kind+".kept";
      const mismatch="Arguments do not match update_"+record.kind;
      if (record.kind==="line") assert.equal(mark.refusal,mismatch);
      else if (record.kind==="support") assert.ok([refusal,mismatch].includes(mark.refusal));
      else assert.equal(mark.refusal,refusal);
    }
    const shown=new Map(mark.fields);
    assert.equal(mark.fields.length,shown.size,id+" repeated field");
    for (const field of [...Object.keys(original.fields),...editable(record.kind)]) {
      assert.ok(shown.has(field),id+" missing field "+field);
    }
    for (const [field,text] of shown) {
      const value=record.fields[field]?.entered?.value;
      const expected=value===undefined?"Not entered":Array.isArray(value)?value.join(", "):String(value);
      assert.equal(text,expected,record.id+"."+field);
    }
    if (record.id==="gate") {
      const source=record.fields.name.entered.source;
      assert.equal(mark.pending.length,source.pending?2:0,id);
      if(source.origin.kind==="proposed") assert.match(mark.credit,/Proposed · assistant · Review tag/);
    }
  }
  for (const id of ["read-gate","read-leg","read-stop","read-l5","unchanged-gate","unchanged-leg",
    "unchanged-stop","unchanged-l5","confirmed","pending","renamed","restored","by-tool","after-tool-undo"]) {
    assert.ok(rows[id].navigation.attribute,id);
  }
  assert.deepEqual(rows.edit.navigation.editable,[[true,"Typed"],[true,"Pasted"]]);
  const end=rows["cancel-note"].navigation;
  assert.deepEqual(end.deletion,["assistant","assistant",false,true]);
  assert.deepEqual(end.stale,["stale",true]);
  const [revision,view,marks]=end.confirm;
  assert.equal(revision,view.revision);
  assert.deepEqual(view.document,model);
  assert.equal(marks.length,2);
  assert.deepEqual(end.prior,model);
  assert.deepEqual(end.removed,{...model,records:model.records.filter(r=>r.id!=="stop")});
  assert.deepEqual(end.restored,model);
}

function redo(steps) {
  let shift=0;
  return steps.flatMap(step=>{
    if (step.read!=="Revision") return [step];
    const at=Number(step.expect)+shift;
    const action={...step,expect:String(at)};
    if (!step.id.endsWith("-undo")) return [action];
    shift+=2;
    const prefix=step.id.slice(0,-4);
    return [action,{id:prefix+"redo",click:"Redo",read:"Revision",expect:String(at+1)},
      {id:prefix+"again-undo",click:"Undo",read:"Revision",expect:String(at+2)}];
  });
}

export async function checkNavigation(work, run, runner, schema) {
  const {choices}=await import("../../../checks/real-window/choices.mjs");
  const plans=runner.discover(join(work,"product/checks/real-window/steps")).filter(item=>item.piece==="DEL-10-04");
  const scenario=name=>plans.find(plan=>plan.file.endsWith("/"+name+".json"));
  let count=0;
  async function observe({steps,setup,supplied},targets={}) {
    const probes=Object.fromEntries(Object.entries(targets).map(([step,{point,controls,before}])=>
      [step,{point,controls,before}]));
    const {report,pid}=await run("navigation",setup,steps,home=>choices(home,work,steps),
      {inspection:"navigation",targets:probes,supplied});
    for (const [i,step] of steps.entries()) {
      const result=runner.judgeRead(step,report.steps[i],pid,[]);
      assert.ok(result.passed && result.falsified==="failed",step.id+" "+result.reason);
    }
    const rows=Object.fromEntries(report.steps.map(s=>[s.id,s]));
    for (const [id,target] of Object.entries(targets)) checkPlace(rows[id].navigation,target);
    count+=steps.length;
    return rows;
  }
  const shared=await observe(scenario("shared-selection"),junction());
  const first=shared["layout-pipe"].navigation;
  for (const fault of [{layout:[]},{browser:[["bend","bend1",true]]},{delta:[0,0,0]},{delta:[10,0,10]}]) {
    assert.throws(()=>checkPlace({...first,...fault},junction()["layout-pipe"]),assert.AssertionError);
  }
  const records=scenario("records-by-kind");
  const rows=await observe({...records,steps:redo(records.steps)},places());
  for (const edit of edits) checkEdit(rows,edit);
  assert.throws(()=>checkEdit(rows,["bend","elbow0","flexibility_in_plane",2,"1"]),assert.AssertionError);

  const all=inventory(work,schema,rows.model.navigation.native.view.document.project);
  const listed=await observe(all);
  for (const [id,expected] of Object.entries(all.expected)) {
    const actual=listed[id].navigation.inventory.sort();
    const wanted=expected.map(r=>[r.kind,r.id]).sort();
    assert.deepEqual(actual,wanted,id);
    assert.notDeepEqual(actual,[...wanted,["line","absent"]]);
  }
  const far=distant(work,rows.model.navigation.native.view.document);
  const distantRows=await observe(far,far.targets);
  const bend=distantRows["far-elbow0"].navigation;
  assert.throws(()=>checkPlace({...bend,delta:[bend.delta[0],0,1]},far.targets["far-elbow0"]),/unselected item 1/);
  assert.throws(()=>checkPlace(distantRows["far-gate1"].navigation,{...far.targets["far-gate1"],line:"gate0"}),assert.AssertionError);

  const file="retained-fields.json";
  copyFileSync(join(work,"product/app/tests/fixtures",file),join(work,file));
  const plan=scenario("retained-fields");
  const retained=await observe(plan);
  const line=plan.steps.find(step=>step.id==="read-l5");
  assert.equal(runner.judgeRead({...line,expect:line.expect.slice(1)},retained[line.id],null,[]).passed,false);
  const original=JSON.parse(readFileSync(join(work,file)));
  // Why: Reading only fields the inspector rendered would miss an omitted, unentered property.
  const declarations=join(work,"product/crates/operations/declarations");
  const path=join(work,"product/crates/operations/declarations/assign_section.json");
  const assignment=JSON.parse(readFileSync(path));
  assert.equal(assignment.name,basename(path,".json"));
  assert.deepEqual(assignment.effect,{action:assignment.name});
  assert.deepEqual(Object.keys(assignment.example).sort(),["section","target"]);
  const pipe=schema.records.pipe;
  const fields=Object.assign({},...pipe.groups.map(group=>schema.groups[group]),pipe.fields);
  assert.deepEqual(schema.types[fields.section],{form:"reference",of:["section"]});
  const effects=readdirSync(declarations).filter(path=>path.endsWith(".json"))
    .map(path=>JSON.parse(readFileSync(join(declarations,path))).effect);
  const editable=kind=>effects.flatMap(edit=>{
    if (edit.action==="modify") return edit.records[kind] ?? [];
    if (edit.action==="enter" && edit.record===kind) return edit.fields;
    return edit.action===assignment.effect.action && kind==="pipe" ? ["section"] : [];
  });
  checkRetained(retained,original,editable);
  for (const name of ["material","section"]) {
    const missing=structuredClone(retained);
    const leg=missing["read-leg"].navigation;
    leg.fields=leg.fields.filter(([field])=>field!==name);
    assert.throws(()=>checkRetained(missing,original,editable),new RegExp("missing field "+name));
  }
  const swapped=structuredClone(retained);
  swapped["read-leg"].navigation.fileSource=swapped["read-gate"].navigation.fileSource;
  assert.throws(()=>checkRetained(swapped,original,editable),/read-leg displayed origin/);
  original.records.find(row=>row.id==="leg").kept[0].bytes[0]^=1;
  assert.throws(()=>checkRetained(retained,original,editable),assert.AssertionError);

  const linked=await observe(scenario("follow-a-reading"),results());
  assert.match(linked["force-at-end"].navigation.labels[0][1],/End j958\.000 N$/);
  assert.throws(()=>checkPlace(linked["force-at-end"].navigation,{...results()["force-at-end"],kind:"node",id:"n5"}),assert.AssertionError);
  for (const id of ["read-signed-moved","read-signed-removed"]) {
    const mark=linked[id].navigation;
    assert.equal(mark.revision,2);
    assert.match(mark.labels[0][1],/clamp · node n0Fy 530\.000 N$/);
  }
  assert.deepEqual(linked["another-case"].navigation.cases,["Select load case out"]);
  assert.deepEqual(linked["load-from-case"].navigation.cases,["Select out-force in out"]);
  assert.deepEqual(linked["load-at-drawing"].navigation.cases,["Select back-moment in back"]);
  assert.deepEqual(linked["leave-load-in-drawing"].navigation.cases,[]);
  const pair=pairs();
  await observe(pair,pair.targets);
  console.log("Checked the browser inventory, retained fields, native history and shared locations in the installed window");
  return count;
}

if (import.meta.main) test("a repeated undo advances the revision of later edits", () => {
  const revision=(id,expect)=>({id,read:"Revision",expect});
  const steps=[revision("valve-undo","3"),revision("load-edit","4"),revision("load-undo","5")];
  assert.deepEqual(redo(steps).map(({id,expect})=>[id,expect]),[
    ["valve-undo","3"],["valve-redo","4"],["valve-again-undo","5"],
    ["load-edit","6"],["load-undo","7"],["load-redo","8"],["load-again-undo","9"],
  ]);
  assert.deepEqual(steps.map(step=>step.expect),["3","4","5"]);
});
