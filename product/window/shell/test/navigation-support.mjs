import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {basename} from "node:path";
import {test} from "node:test";

const support={kind:"support",id:"clamp"};
const selected={kind:"point_load",id:"out-force"};
const basis={ref_type:"load_case",ref_id:"out"};
const kind="support_reaction_component_v2";
const quantity="Support reaction component";
const sign="The support acts on the pipe at the attached node. Positive force follows the named model axis and a positive couple follows the right-hand rule about it.";
const record=(view,id)=>view.document.records.find(r=>r.id===id);

function state(document) {
  const canonical=JSON.stringify(document,(_,v)=>v && typeof v==="object" && !Array.isArray(v)
    ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])) : v);
  return createHash("sha256").update(canonical).digest("hex");
}

// Why: The sorted table position and its rounded text cannot identify the row in the original publication.
function checkRow(mark,solved,identity,si) {
  const {table,page,array}=mark;
  const {solve,current,quantities,...model}=mark.solved;
  assert.equal(solve,identity.solve,"solved job");
  assert.equal(current,false,"earlier view");
  assert.deepEqual(model,solved,"earlier geometry");
  const groups=quantities.filter(q=>q.kind===kind && q.basis?.ref_id==="out");
  assert.equal(groups.length,1);
  assert.deepEqual(groups[0].basis,basis);
  assert.equal(groups[0].count,6);
  for (const group of [groups[0],array]) {
    assert.equal(group.place,"support");
    assert.equal(group.combine,"signed_component");
    assert.equal(group.quantity,quantity);
    assert.equal(group.sign,sign);
  }
  for (const data of [array,page]) {
    assert.deepEqual(data.identity,identity,"published identity");
    assert.equal(data.current,false,"earlier reading");
  }
  assert.equal(array.entries.length,6);
  const matches=array.entries.filter(e=>e.row.entity_ref==="clamp" && e.row.metadata.component==="Fy");
  assert.equal(matches.length,1,"unique clamp Fy");
  const [entry]=matches;
  const {ordinal}=entry;
  assert.ok(Number.isSafeInteger(ordinal) && ordinal>=0);
  assert.equal(table.ordinal,String(ordinal),"table ordinal");
  assert.equal(page.offset,ordinal);
  assert.deepEqual(page.rows,[{ordinal,row:entry.row}],"published row");

  // Why: The only restraint is the anchor. Its Y reaction balances the original force, even after that load changes.
  const force=record(solved,"out-force").fields.force_y.entered.value;
  assert.deepEqual(force,{value:-530,unit:"N"});
  const reaction=-force.value;
  const value=reaction.toFixed(3), shown=value+" N";
  const id="result:support-action:3:out:5:clamp:Fy";
  assert.deepEqual(entry.row,{id,kind,entity_ref:"clamp",basis_ref:basis,unit:"N",value:reaction,
    metadata:{location:"node",component:"Fy",coordinate_system:"global",basis:"recovered_from_assembled_support_law",
      sign_convention:"support-on-pipe; positive global force and right-hand couple about attached node; force and moment norms remain separate"}},
    "signed support component");
  assert.equal(entry.si_value,reaction);
  assert.equal(entry.si_unit,"N");
  assert.equal(entry.shown,shown);
  assert.equal(entry.si_shown,shown);
  assert.equal(table.solve,identity.solve);
  assert.deepEqual(table.details,{Result:id,State:identity.state,"Entered source":reaction+" N"},"table source");
  assert.deepEqual(table.cells,{case:"load_case:out",component:"Fy",entity:"clamp",frame:"global",id,kind,quantity,
    sign_convention:sign,source_value:reaction+" N",station:"node",value,[si?"si_unit":"unit"]:"N"},"table cells");
  return entry;
}

function checkDrawing({link,drawing},source,entry) {
  assert.deepEqual(link.focus,support,"earlier focus");
  assert.deepEqual(link.request,{key:support,source,basis},"requested source");
  assert.deepEqual(link.source,{...source,current:false},"drawing source");
  assert.deepEqual(link.target,entry,"chosen array row");
  assert.deepEqual(link.reading,{ordinal:entry.ordinal,row:entry.row,kind,quantity,value:entry.shown,
    component:"Fy",station:"node",frame:"global"},"linked reading");
  assert.deepEqual(drawing,{solve:source.solve,case:"load_case:out",node:"n0",status:"Earlier revision",
    title:"clamp · Support reaction component · Fy · node · global",entity:"clamp",
    reading:entry.shown,component:entry.shown,value:entry.shown},"displayed support");
}

// Why: Only the installed-window run has the complete product export, including the operation declarations.
function operation(path,kind,field) {
  return checkedName(path,JSON.parse(readFileSync(new URL(path,import.meta.url))),kind,field);
}

function checkedName(path,{name,effect},kind,field) {
  assert.equal(name,basename(path,".json"));
  if (field) {
    assert.equal(effect.action,"modify");
    assert.ok(effect.records[kind].includes(field));
  } else assert.deepEqual(effect,{action:"delete",record:kind});
  return name;
}

if (import.meta.main) test("moving a support requires the named edit and its attachment field",()=>{
  const path="../../../crates/operations/declarations/update_support.json";
  const name=basename(path,".json");
  const effect={action:"modify",records:{support:["node"]}};
  const move=entry=>checkedName(path,entry,"support","node");
  assert.equal(move({name,effect}),name);
  assert.throws(()=>move({name:"other",effect}),assert.AssertionError);
  assert.throws(()=>move({name,effect:{action:"delete",record:"support"}}),assert.AssertionError);
  assert.throws(()=>move({name,effect:{action:"modify",records:{support:["name"]}}}),assert.AssertionError);
});

function check(rows,edits) {
  const mark=id=>rows[id].navigation;
  const solved=mark("solve-both").native.view;
  const job=rows["solve-both"].solve;
  const source={solve:job.job,revision:2,state:job.native.modelState};
  assert.equal(solved.state,state(solved.document));
  assert.equal(solved.state,source.state);
  assert.equal(solved.revision,source.revision);
  assert.deepEqual(solved.document.records.filter(r=>r.kind==="support").map(r=>r.id),["clamp"]);
  assert.equal(record(solved,"clamp").fields.node.entered.value,"n0");

  const open=structuredClone(solved);
  function edited(id,revision,operation,target,author) {
    open.revision=open.geometry.revision=revision;
    open.state=state(open.document);
    const {view,history}=mark(id).native;
    assert.deepEqual(view,open,id+" open model");
    const last=history.steps.at(-1);
    assert.equal(last.author,author,id+" author");
    assert.equal(last.changes.length,1,id+" change count");
    assert.equal(last.changes[0].operation,operation,id+" operation");
    assert.equal(last.changes[0].target,target,id+" target");
    return history;
  }
  record(open,"out-force").fields.force_y.entered.value.value=-80;
  edited("enter-node",3,edits.load,"out-force","person");
  const attachment=open.geometry.connections.find(c=>c.kind==="support" && c.id==="clamp");
  assert.equal(attachment.nodes.node,"n0");
  record(open,"clamp").fields.node.entered.value="n4";
  attachment.nodes.node="n4";
  let history=edited("apply",4,edits.move,"clamp","person");
  let original;
  for (const stage of ["moved","removed"]) {
    if (stage==="removed") {
      open.document.records=open.document.records.filter(r=>r.id!=="clamp");
      open.geometry.connections=open.geometry.connections.filter(c=>c!==attachment);
      history=edited("delete-clamp",5,edits.remove,"clamp","assistant");
    }
    const visits=["sort-","see-","read-signed-","leave-","live-load-"].map(prefix=>prefix+stage);
    if (stage==="moved") visits.push("check-move","load-in-live");
    else visits.push("switch-SI","restored-reaction");
    for (const id of visits) {
      const current=mark(id);
      assert.deepEqual(current.native.view,open,id+" open model");
      assert.deepEqual(current.native.history,history,id+" open history");
      assert.deepEqual(current.link.selected,id==="check-move" ? support : selected,id+" open selection");
      if (id==="leave-"+stage || id==="live-load-"+stage) assert.deepEqual(current.link.focus,selected,id+" restored focus");
      if (id!=="sort-"+stage && id!=="read-signed-"+stage && id!=="restored-reaction") continue;
      const entry=checkRow(current,solved,source,id==="restored-reaction");
      original??=entry;
      assert.deepEqual(entry,original,"same published component");
      if (!id.startsWith("sort-")) checkDrawing(current,source,entry);
    }
  }
}

export function checkFollowedSupport(rows) {
  const edits={
    load:operation("../../../crates/operations/declarations/update_load.json","point_load","force_y"),
    move:operation("../../../crates/operations/declarations/update_support.json","support","node"),
    remove:operation("../../../crates/operations/declarations/delete_support.json","support"),
  };
  check(rows,edits);
  for (const [id,wrong] of [["enter-node",edits.move],["apply",edits.remove],["delete-clamp",edits.move]]) {
    const altered=structuredClone(rows[id]);
    altered.navigation.native.history.steps.at(-1).changes[0].operation=wrong;
    assert.throws(()=>check({...rows,[id]:altered},edits),error=>
      error instanceof assert.AssertionError && error.message.startsWith(id+" operation"));
  }
  // Why: A different solve, ordinal or unrounded value can leave the same 530.000 N on screen.
  for (const id of ["read-signed-moved","read-signed-removed","restored-reaction"]) {
    function reject(reason,change) {
      const altered=structuredClone(rows[id]);
      const mark=altered.navigation;
      change(mark);
      assert.equal(mark.drawing.reading,"530.000 N");
      assert.throws(()=>check({...rows,[id]:altered},edits),error=>
        error instanceof assert.AssertionError && error.message.startsWith(reason),id+" "+reason);
    }
    reject("table ordinal",m=>m.table.ordinal=String(m.link.reading.ordinal+1));
    reject("table cells",m=>m.table.cells.frame="member");
    reject("published identity",m=>m.array.identity.state=m.native.view.state);
    reject("requested source",m=>m.link.request.basis.ref_id="back");
    reject("drawing source",m=>m.link.source.solve+="-other");
    reject("linked reading",m=>m.link.reading.ordinal++);
    reject("linked reading",m=>m.link.reading.row.id+="-other");
    reject("chosen array row",m=>m.link.target.row.metadata.component="Fx");
    reject("chosen array row",m=>m.link.target.row.metadata.sign_convention="pipe-on-support");
    reject("chosen array row",m=>m.link.target.row.value+=.00001);
    reject("signed support component",m=>{
      const held=m.array.entries.find(e=>e.ordinal===m.link.target.ordinal);
      for (const r of [held.row,m.page.rows[0].row,m.link.target.row,m.link.reading.row]) r.value+=.00001;
    });
    reject(id+" open model",m=>record(m.native.view,"out-force").fields.force_y.entered.value.value=-81);
    reject(id+" open selection",m=>m.link.selected.id="clamp");
  }
}
