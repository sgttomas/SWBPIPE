// Run with --live FILE after the product-window check. Its scalar checks cannot
// distinguish an absent property from an extra property set to null.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";

const person = {author:"person",origin:{kind:"entered"},pending:false};
const entered = (value,source=person)=>({value,source});

function keep(document,id,support) {
  const next=structuredClone(document);
  next.records.unshift({kind:"support_choice",id,source:person,fields:{
    case:{entered:entered("case-a")},support:{entered:entered(support)},behaviour:{offered:"as_designed"}
  }});
  return next;
}

function answer(document,index,value,source=person) {
  const next=structuredClone(document);
  next.records[index].fields.behaviour.entered=entered(value,source);
  return next;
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
  const accepted=answer(draft,0,"as_designed",{...person,origin:{kind:"proposed",proposal}});
  const locked=answer(draft,0,"locked");
  const short=keep(locked,"for-short","short");
  const variable=keep(short,"for-variable","variable");
  const constant=keep(variable,"for-constant","constant");
  const group=answer(answer(constant,0,"locked"),1,"left_out");
  const expected={before,reviewed:before,kept:draft,"after-reopen":draft,removed:before,restored:draft,
    "before-accept":draft,accepted,reverted:draft,reaccepted:accepted,"before-direct":draft,locked,
    "kept-short":short,"kept-variable":variable,"kept-constant":constant,"group-model":group};
  assert.deepEqual(readings.map(row=>row.id),Object.keys(expected));
  for (const [id,document] of Object.entries(expected)) {
    assert.deepEqual(models.get(id).document,document,id);
  }
}

test("the expected unanswered choice has no entered property and leaves earlier records in order",()=>{
  const other={id:"sibling",fields:{behaviour:{entered:entered("left_out")}}};
  const before={records:[other]};
  const draft=keep(before,"choice-a","spring-a");
  const locked=answer(draft,0,"locked");
  assert.deepEqual(draft.records[0].fields.behaviour,{offered:"as_designed"});
  assert.deepEqual(draft.records.slice(1),[other]);
  assert.deepEqual(locked.records[0].fields.behaviour,{offered:"as_designed",entered:entered("locked")});
  assert.deepEqual(before.records,[other]);
});

if (process.argv[2]==="--live") {
  test("the actual native model changes only by the reviewed associations and answers",()=>{
    const results=actions(JSON.parse(readFileSync(process.argv[3],"utf8")));
    check(results);
    for (const change of [
      rows=>{rows[0].fields.behaviour.entered=null;},
      rows=>{rows[0].fields.behaviour.entered=entered("as_designed");},
      rows=>{rows.at(-1).fields.behaviour.entered.source.pending=false;}
    ]) {
      const trial=structuredClone(results);
      change(trial.find(row=>row.id==="after-reopen").tool.result.document.records);
      assert.throws(()=>check(trial),/after-reopen/);
    }
  });
}
