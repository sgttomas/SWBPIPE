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

function actions(results,file) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(entry=>entry.file===file);
  assert.equal(launches.length,1);
  assert.deepEqual(launches[0].failures,[]);
  const actions=launches[0].actions;
  const steps=results.steps.filter(step=>step.file===file);
  assert.deepEqual(steps.map(step=>step.id),actions.map(action=>action.id));
  assert.ok(steps.every(step=>step.status==="passed" && step.falsified==="failed"));
  return actions;
}

export function verifyDirectSpringWindow(results) {
  const readings=actions(results,"steps/DEL-10-05/spring-choices.json").filter(row=>row.tool?.name==="read_model");
  assert.deepEqual(readings.map(row=>row.id),["before","no-write","still-draft","chosen","prior-answers","restored"]);
  const [before,untouched,draft,chosen,undone,restored]=readings.map(row=>row.tool.result);
  for (const prior of [untouched,draft,undone]) checkUndo(before,prior);
  const expected=answer(before.document,"test-first","locked");
  expected.records.push({kind:"support_choice",id:"test-second",source:person,fields:{
    case:{entered:entered("test")},support:{entered:entered("spring2")},behaviour:{entered:entered("as_designed")}
  }});
  assert.notEqual(chosen.state,before.state);
  assert.equal(restored.state,chosen.state);
  // Why: A direct answer must not acquire an offer, even when both would say As designed.
  const answers=readings.filter(row=>row.id==="chosen" || row.id==="restored");
  for (const {id,tool} of answers) {
    const checkDirect=document=>assert.deepEqual(document,expected,id);
    checkDirect(tool.result.document);
    const changed=structuredClone(tool.result.document);
    changed.records.at(-1).fields.behaviour.offered="as_designed";
    assert.throws(()=>checkDirect(changed),assert.AssertionError);
  }
  return answers.length;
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
  return readings.length;
}

export function verifyUnansweredWindow(results) {
  const actual=actions(results,"steps/DEL-10-05/keep-unanswered.json");
  const count=check(actual);
  function reject(step,id,change) {
    const trial=structuredClone(actual);
    const document=trial.find(row=>row.id===step).tool.result.document;
    const record=id==="project" ? document.project : document.records.find(row=>row.id===id);
    change(record);
    assert.throws(()=>check(trial),error=>error instanceof assert.AssertionError &&
      error.message.includes(step==="reverted" ? "undone offer" : step),step+" "+id);
  }
  const silent=row=>{row.fields.behaviour.entered=entered("as_designed");};
  const extraNull=row=>{row.fields.behaviour.entered=null;};
  reject("after-reopen","choice-a",extraNull);
  reject("after-reopen","choice-a",silent);
  reject("after-reopen","other",row=>{row.fields.behaviour.entered.source.pending=false;});
  reject("kept-short","for-short",silent);
  reject("kept-short","for-short",extraNull);
  reject("reverted","choice-a",silent);
  reject("reaccepted","choice-a",row=>{row.fields.behaviour.entered.source.origin.proposal="wrong";});
  reject("group-model","project",row=>{row.fields.notes={entered:entered("unexpected")};});
  reject("group-model","tip",row=>{row.fields.x.entered.value.value=17;});
  reject("group-model","for-short",extraNull);
  for (const id of ["for-variable","choice-a","sibling"]) {
    reject("group-model",id,row=>{row.fields.behaviour.entered.source.author="assistant";});
    reject("group-model",id,row=>{row.fields.behaviour.entered.source.origin.kind="proposed";});
    reject("group-model",id,row=>{row.fields.behaviour.entered.source.pending=true;});
  }
  return count;
}

if (import.meta.main) test("undo must restore the same offered-only field, record order and state",()=>{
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

if (import.meta.main && process.argv[2]==="--live") {
  test("the actual native model changes only by the reviewed associations and answers",()=>{
    assert.equal(verifyUnansweredWindow(JSON.parse(readFileSync(process.argv[3],"utf8"))),16);
  });
}
