import assert from "node:assert/strict";
import {test} from "node:test";
import {assistantRecord,entered,field} from "./layout-fields.mjs";

function same(actual,expected,at) {
  assert.equal(actual.records.length,expected.records.length,at+" record count");
  for (const [index,row] of expected.records.entries()) {
    const seen=actual.records[index];
    assert.equal(seen.id,row.id,at+" record "+index);
    for (const key of new Set([...Object.keys(row.fields),...Object.keys(seen.fields)])) {
      assert.deepEqual(seen.fields[key],row.fields[key],at+" "+row.id+"."+key);
    }
  }
  assert.deepEqual(actual,expected,at+" document");
}

function matches(actual,state,at) {
  assert.equal(actual.revision,state.revision,at+" model revision");
  same(actual.document,state.document,at);
  assert.deepEqual(actual.history,state.history,at+" history");
}

function checkEdit(state,next,observed,added,step,operations,key) {
  const author=step.call ? "assistant" : "person";
  const request=step.call?.arguments.request ?? "window";
  const start=state.document.records.length;
  const entries=[];
  for (const [i,row] of added.entries()) {
    const action=observed[i];
    assert.equal(action?.event,"change",step.id);
    assert.equal(action.model,state.revision+1,step.id);
    assert.equal(action.pack,state.history.pack);
    const id=step.call?.arguments.id ?? row.id;
    const operation=operations.get(row.kind);
    assert.ok(operation,row.kind);
    const item={id,operation,target:row.id};
    entries.push(item);
    const values=Object.fromEntries(Object.entries(row.fields).map(([k,v])=>[k,v.entered]));
    assert.deepEqual(action.change,{...item,author,request,entries:values,affected_loads:[],
      records:[{before:null,after:{record:row,position:start+i}}]},step.id+" change for "+row.id);
  }
  const before=state.history.steps;
  const appended=next.history.steps.at(-1);
  assert.equal(appended.step,before.length+1,step.id);
  if (step.call) {
    assert.equal(key.session,"window");
    assert.equal(key.request,request);
    assert.ok(Number.isSafeInteger(key.sequence) && key.sequence>0);
    assert.deepEqual(appended.scope,{session:key.session,sequence:key.sequence});
  } else assert.equal(appended.scope,null);
  const receipt={step:appended.step,author,request,changes:entries,documents:{model:true,pack:false},
    scope:appended.scope,applied:true};
  const expected={
    document:{...state.document,records:[...state.document.records,...added]},revision:state.revision+1,
    history:{...state.history,model:state.revision+1,steps:[...before,receipt]},
  };
  matches(next,expected,step.id);
  return {state:expected,earlier:state.document,changes:observed.map(event=>event.change)};
}

function history(state,next,edit,event,redo,at) {
  const steps=state.history.steps.slice();
  const last=steps.at(-1);
  assert.equal(last.applied,!redo,at);
  steps[steps.length-1]={...last,applied:redo};
  assert.equal(event.event,"history",at);
  assert.equal(event.model,state.revision+1,at);
  assert.equal(event.pack,state.history.pack,at);
  assert.deepEqual(event.movement,{steps:[last.step],author:"person",request:"window",redo,
    documents:{model:true,pack:false},changes:edit.changes},at);
  const result={revision:state.revision+1,document:redo?edit.state.document:edit.earlier,
    history:{...state.history,model:state.revision+1,steps}};
  matches(next,result,at);
  return result;
}

export function checkRecords(steps,report,operations,files) {
  let state=report.initial, edit, draft;
  let events=0, edits=0, undos=0, redos=0;
  assert.equal(state.history.model,state.revision);
  assert.equal(report.steps.length,steps.length);
  for (const [index,step] of steps.entries()) {
    const outcome=report.steps[index], next=outcome.after;
    assert.equal(outcome.id,step.id);
    if (step.click==="Add row" || step.click==="Add support") {
      assert.equal(draft,undefined,step.id);
      draft={support:step.click==="Add support",typed:{}};
    }
    if (step.enter || step.select) {
      const {label,text}=step.enter ?? step.select;
      assert.equal(step.read,label);
      assert.equal(step.expect,text);
      if (draft) draft.typed[label]=text;
    }
    if (!(step.click || step.call)) continue;
    if (step.call || step.click==="Enter row" || step.click==="Place support") {
      let added;
      if (step.call) {
        assert.equal(step.call.arguments.expected.model,state.revision);
        added=[assistantRecord(step)];
      } else {
        assert.equal(draft.support,step.click==="Place support");
        matches(outcome.before,state,step.id+" before submission");
        added=entered(draft.typed,outcome.form,state.document.records,draft.support);
        draft=undefined;
        edits++;
      }
      edit=checkEdit(state,next,report.changes.slice(events,events+added.length),added,step,operations,outcome.tool?.key);
      events+=added.length;
      state=edit.state;
    } else if (step.click==="Undo" || step.click==="Redo") {
      const redo=step.click==="Redo";
      state=history(state,next,edit,report.changes[events++],redo,step.id);
      if (redo) redos++; else undos++;
    } else if (step.choose?.fixture || step.choose?.reopen) {
      const name=step.choose.fixture ?? step.choose.reopen;
      const document=files.get(name);
      assert.ok(document,name);
      draft=undefined;
      edit=undefined;
      state={revision:state.revision+1,document,history:{model:state.revision+1,pack:state.history.pack,steps:[]}};
      matches(next,state,step.id);
    } else {
      if (step.click==="Cancel") draft=undefined;
      matches(next,state,step.id);
      if (step.choose?.save) files.set(step.choose.save,structuredClone(state.document));
    }
  }
  assert.equal(events,report.changes.length,"All change events must be accounted for");
  assert.equal(draft,undefined,"Unfinished layout row");
  assert.equal(undos,redos,"Each undo must be followed by a redo");
  return {document:state.document,edits,undos,redos};
}

export function checkRun(records) {
  const rows=new Map(records.map(row=>[row.id,row]));
  const kinds=["pipe","bend","tee","reducer","rigid","valve","flange","expansion_joint","valve","pipe",
    "flange","pipe","pipe","pipe"];
  const offered=["100","110","130","135","912","145","150","155","160","165","170","175","180","185"];
  const locations=[[3,4,12],[6,8,24],[9,12,36],[12,16,48],[15,20,60],[18,24,72],[21,28,84],[24,32,96],
    [27,36,108],[3,20,28],[-1,32,31],[127,0,0],[0,381,0],[0,0,127]];
  const nodes=records.filter(r=>r.kind==="node");
  assert.equal(nodes.length,16);
  assert.equal(field(rows.get("origin"),"number"),"120");
  for (const [index,kind] of kinds.entries()) {
    const id=index+1;
    const member=rows.get("r"+id), node=rows.get("n"+id);
    assert.equal(member.kind,kind,member.id);
    assert.equal(field(member,"from_node"),id===1 || id>=12 ? "origin" : id===10 ? "n2" : "n"+index);
    assert.equal(field(member,"to_node"),node.id);
    assert.equal(field(node,"number"),offered[index]);
    assert.deepEqual(["x","y","z"].map(k=>field(node,k)),locations[index].map(value=>({unit:"m",value})),node.id);
  }
  assert.equal(new Set(nodes.map(n=>JSON.stringify(["x","y","z"].map(k=>field(n,k).value)))).size,nodes.length);
  assert.equal(field(rows.get("r8"),"replaces_span"),"spool");
  for (const [key,value] of [["material","M"],["insulation_thickness",{value:7,unit:"mm"}],["exposed_to_wind",false]]) {
    for (const [id,from] of [["r8","r7"],["r9","r8"]]) {
      const row=rows.get(id);
      assert.deepEqual(field(row,key),value,id+"."+key);
      assert.deepEqual(row.fields[key].entered.source.origin,{kind:"carried",record:from,field:key});
    }
  }
  for (const i of [6,7,9,11]) {
    const member=rows.get("r"+i);
    assert.equal(field(member,"use_pipe_section"),i<9);
    assert.equal(field(member,"section"),i<9 ? "S" : undefined);
  }
  const supports=records.filter(row=>row.kind==="support");
  assert.equal(supports.length,10);
  const types=["anchor","guide","line_stop","rest","gap","friction","linear_spring","variable_spring_hanger",
    "constant_effort_support","snubber"];
  for (const [index,family] of types.entries()) {
    assert.deepEqual(supports.filter(r=>field(r,"node")==="n"+(index+1)).map(r=>field(r,"family")),[family]);
  }
}

if (import.meta.main) test("an unshown value on an existing record fails by identity and field",()=>{
  const before={records:[{id:"M",fields:{}}]};
  const after=structuredClone(before);
  after.records[0].fields.name={entered:{value:"New"}};
  assert.throws(()=>same(after,before,"entry"),/entry M\.name/);
});
