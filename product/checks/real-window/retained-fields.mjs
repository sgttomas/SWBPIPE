import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {createHash} from "node:crypto";
import {basename} from "node:path";

const file="steps/DEL-10-04/retained-fields.json";
const declaration=new URL("../../crates/operations/declarations/find_and_change.json",import.meta.url);
const replacement=JSON.parse(readFileSync(declaration,"utf8"));
assert.equal(replacement.name,basename(declaration.pathname,".json"));
assert.deepEqual(replacement.effect,{action:"expand",fields:["range","field","find","replace"]});
const fixture=JSON.parse(readFileSync(new URL("../../app/tests/fixtures/retained-fields.json",import.meta.url)));
const records=fixture.records.filter(row=>row.kept?.length);

function state(document) {
  const canonical=JSON.stringify(document,(_,v)=>v && typeof v==="object" && !Array.isArray(v)
    ? Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])) : v);
  return createHash("sha256").update(canonical).digest("hex");
}

function reading(step,action,record,model) {
  const {id}=step;
  const [attribute]=record.kept;
  assert.equal(step.observed.length,1,id);
  const [shown]=step.observed;
  assert.equal(shown.label,attribute.key,id+" label");
  assert.deepEqual([...Buffer.from(shown.value,"utf8")],attribute.bytes,id+" displayed bytes");
  const {tool}=action;
  assert.equal(tool.name,"read_record",id);
  assert.deepEqual(tool.input.arguments,{record:record.id,revision:model.revision},id+" target");
  assert.deepEqual(tool.result.record,record,id+" scripted record");
  assert.deepEqual(tool.before,model,id+" before");
  assert.deepEqual(tool.after,model,id+" after");
  assert.equal(tool.result.state,model.state,id+" state");
  assert.equal(tool.result.revision,model.revision,id+" revision");
}

function check(steps,actions) {
  const model={revision:2,state:state(fixture)};
  for (const record of records) {
    const key=record.id.toLowerCase();
    const [attr]=record.kept;
    const id="refuse-"+key;
    const {tool}=actions.get(id);
    const field="kept."+attr.key;
    const find=Buffer.from(attr.bytes).toString("utf8");
    assert.equal(tool.name,replacement.name,id);
    assert.deepEqual(tool.input.arguments,{target:record.id,run:{range:[record.id],field,find,replace:"Changed"}},id+" request");
    assert.deepEqual(tool.input.expected,{model:2},id);
    assert.deepEqual(tool.refusal,{reason:"kept_attribute"},id+" refusal");
    assert.equal(tool.result,null,id);
    assert.deepEqual(tool.events,[],id);
    for (const part of ["before","after","visible"]) assert.deepEqual(tool[part],model,id+" "+part);
    assert.equal(steps.get(id).observed[0].value,find,id+" display");
    for (const name of ["read-"+key,"unchanged-"+key]) {
      reading(steps.get(name),actions.get(name),record,model);
    }
  }

  // Why: Both actors must be able to edit the same valve while its file bytes and the other records stay intact.
  for (const [id,revision] of [["confirmed",3],["pending",4],["renamed",5],["restored",6],["by-tool",7],["after-tool-undo",8]]) {
    const document=structuredClone(fixture);
    const valve=document.records.find(r=>r.id==="gate");
    if (id==="confirmed") {
      const change=actions.get(id).tool.result.record.fields.name.entered.source.confirmation.change;
      assert.ok(typeof change==="string" && change.length);
      Object.assign(valve.fields.name.entered.source,{pending:false,confirmation:{by:"person",change}});
    }
    if (id==="renamed" || id==="by-tool") {
      const assistant=id==="by-tool";
      valve.fields.name.entered={value:assistant?"Return":"Drain",source:{
        author:assistant?"assistant":"person",pending:assistant,origin:{kind:assistant?"entered_by_assistant":"entered"},
      }};
    }
    reading(steps.get(id),actions.get(id),valve,{revision,state:state(document)});
  }
}

export function verifyRetainedWindow(results) {
  assert.equal(results.window,"product");
  const runs=results.launches.filter(run=>run.file===file);
  assert.equal(runs.length,1,"retained fields launch");
  const [{actions,failures}]=runs;
  assert.deepEqual(failures,[]);
  const rows=results.steps.filter(row=>row.file===file);
  assert.ok(rows.every(row=>row.status==="passed" && row.falsified==="failed"));
  const ids=JSON.parse(readFileSync(new URL(file,import.meta.url))).steps.map(step=>step.id);
  assert.deepEqual(rows.map(s=>s.id),ids);
  assert.deepEqual(actions.map(a=>a.id),ids);
  const steps=new Map(rows.map(s=>[s.id,s]));
  const calls=new Map(actions.map(a=>[a.id,a]));
  check(steps,calls);

  const altered=structuredClone(steps);
  const display=altered.get("read-l5").observed[0];
  display.value=display.value.slice(1);
  assert.throws(()=>check(altered,calls),/read-l5 displayed bytes/);
  const replaced=structuredClone(calls);
  replaced.get("unchanged-stop").tool.result.record.kept[0].bytes[0]^=1;
  assert.throws(()=>check(steps,replaced),/unchanged-stop scripted record/);
  const missing=structuredClone(calls);
  missing.get("read-leg").tool.result.record.fields.material={entered:{value:"StEeL S2"}};
  assert.throws(()=>check(steps,missing),/read-leg scripted record/);
  const misattributed=structuredClone(calls);
  misattributed.get("by-tool").tool.result.record.fields.name.entered.source.author="person";
  assert.throws(()=>check(steps,misattributed),/by-tool scripted record/);
  const stale=structuredClone(calls);
  stale.get("refuse-gate").tool.refusal.reason="stale";
  assert.throws(()=>check(steps,stale),/refuse-gate refusal/);
  const wrong=structuredClone(calls);
  wrong.get("refuse-leg").tool.name="read_record";
  assert.throws(()=>check(steps,wrong),/refuse-leg/);
}
