// Why: The scalar window checks cannot rule out an extra entered property set to null.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";

const person = {author:"person",origin:{kind:"entered"},pending:false};
const entered = (value,source=person)=>({value,source});

function keep(document,id,support) {
  const next=structuredClone(document);
  next.records.push({kind:"support_choice",id,source:person,fields:{
    case:{entered:entered("case-a")},support:{entered:entered(support)},behaviour:{offered:"as_designed"}
  }});
  return next;
}

function answer(document,id,value,source=person) {
  const next=structuredClone(document);
  next.records.find(row=>row.id===id).fields.behaviour.entered=entered(value,source);
  return next;
}

function checkUndo(prior,undone) {
  assert.deepEqual(undone.document,prior.document,"undone offer");
  assert.equal(undone.state,prior.state,"undone state");
}

function actions(results) {
  assert.equal(results.window,"product");
  const file="steps/DEL-10-05/keep-unanswered.json";
  const launches=results.launches.filter(entry=>entry.file===file);
  assert.equal(launches.length,1);
  assert.deepEqual(launches[0].failures,[]);
  return launches[0].actions;
}

function check(actions) {
  const readings=actions.filter(action=>action.tool?.name==="read_model");
  const models=new Map(readings.map(({id,tool})=>[id,tool.result]));
  const before=models.get("before").document;
  const draft=keep(before,"choice-a","spring-a");
  const prior=models.get("before-accept").state;
  assert.match(prior,/^[a-f0-9]{64}$/);
  const proposal=prior+":choice-a.behaviour";
  const accepted=answer(draft,"choice-a","as_designed",{...person,origin:{kind:"proposed",proposal}});
  const locked=answer(draft,"choice-a","locked");
  const short=keep(locked,"for-short","short");
  const variable=keep(short,"for-variable","variable");
  const constant=keep(variable,"for-constant","constant");
  const group=answer(answer(constant,"for-constant","locked"),"for-variable","left_out");
  const expected={before,reviewed:before,kept:draft,"after-reopen":draft,removed:before,restored:draft,
    "before-accept":draft,accepted,reverted:draft,reaccepted:accepted,"before-direct":draft,locked,
    "kept-short":short,"kept-variable":variable,"kept-constant":constant,"group-model":group};
  assert.deepEqual(readings.map(row=>row.id),Object.keys(expected));
  checkUndo(models.get("before-accept"),models.get("reverted"));
  for (const [id,document] of Object.entries(expected)) {
    assert.deepEqual(models.get(id).document,document,id);
  }
}

test("undo must restore the same offered-only field, record order and state",()=>{
  const other={id:"sibling",fields:{behaviour:{entered:entered("left_out")}}};
  const before={records:[other]};
  const draft=keep(before,"choice-a","spring-a");
  const prior={document:draft,state:"held"};
  assert.deepEqual(draft.records[1].fields.behaviour,{offered:"as_designed"});
  assert.deepEqual(draft.records.slice(0,1),[other]);
  assert.deepEqual(before.records,[other]);
  checkUndo(prior,structuredClone(prior));
  for (const change of [
    reading=>{reading.document.records.reverse();},
    reading=>{reading.document.records[1].fields.behaviour.entered=null;},
    reading=>{reading.document=answer(draft,"choice-a","as_designed");},
    reading=>{reading.state="other";}
  ]) {
    const changed=structuredClone(prior);
    change(changed);
    assert.throws(()=>checkUndo(prior,changed),/undone/);
  }
});

if (process.argv[2]==="--live") {
  test("the actual native model changes only by the reviewed associations and answers",()=>{
    const results=actions(JSON.parse(readFileSync(process.argv[3],"utf8")));
    check(results);
    for (const change of [
      rows=>{rows.at(-1).fields.behaviour.entered=null;},
      rows=>{rows.at(-1).fields.behaviour.entered=entered("as_designed");},
      rows=>{rows.find(row=>row.id==="other").fields.behaviour.entered.source.pending=false;}
    ]) {
      const trial=structuredClone(results);
      change(trial.find(row=>row.id==="after-reopen").tool.result.document.records);
      assert.throws(()=>check(trial),/after-reopen/);
    }
  });
}
