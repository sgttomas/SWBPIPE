import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {report,registers} from "./report.mjs";
import {verifyRepeatWindow} from "./repeat.mjs";

const read=name=>JSON.parse(readFileSync(new URL(name,import.meta.url)));
const options={...registers(),prd:readFileSync(new URL("../../../docs/PRD.md",import.meta.url),"utf8"),
  coverage:read("./coverage.json").items};
function samples(name){
  const file="steps/DEL-05-04/"+name+".json";
  return read(file).steps.filter(s=>s.items.length).map(s=>{
    const label=s.read.list?"Window "+s.read.list:s.read;
    const value=s.read.list?JSON.stringify(s.expect):s.expect;
    return {...s,file,piece:"DEL-05-04",status:"passed",falsified:"failed",
      observed:[{label,value,expected:value,falsified:"failed"}]};
  });
}
const generate=samples("generate");
const joined=samples("repeat-joined");
const apart=samples("repeat-apart");
const all=[...generate,...joined,...apart];

function gaps(steps,item="SOW-028") {
  const window="purpose-built";
  const result=report({...options,window,results:{window,steps}});
  assert.deepEqual(result.coverageProblems,[]);
  const missing=result.unproved.find(r=>r.id==="REQ-092").missing;
  return missing.find(g=>g.item===item)?.missingParts??[];
}

test("both placements require their own panel, Engine and join readings beside Generate",()=>{
  assert.deepEqual(gaps(all),[]);
  for(const [mode,rows] of [["apart",apart],["joined",joined]]){
    assert.deepEqual(gaps(all.filter(s=>!rows.includes(s))),["repeat "+mode+" by panel","repeat "+mode+" by tool"]);
    for(const sample of rows.filter(s=>s.items.some(e=>e.item==="SOW-028"))){
      const rest=all.filter(s=>s!==sample);
      const bad=structuredClone(sample);
      bad.observed[0].value="wrong";
      const part=sample.items.find(e=>e.item==="SOW-028").part;
      assert.deepEqual(gaps(rest),[part]);
      assert.deepEqual(gaps([...rest,bad]),[part]);
    }
  }
  assert.ok(gaps([...joined,...apart]).includes("generate by panel"));
  assert.throws(()=>verifyRepeatWindow({window:"product",launches:[],steps:all}),/joined.json launch/);
});

test("undo, redo and connections are separate observations for each actor",()=>{
  const outstanding=gaps(all,"SOW-032");
  assert.ok(outstanding.includes("undo copy by panel"));
  for(const actor of ["panel","tool"])for(const phase of ["undo","redo","connections after"]){
    const part=phase+" repeat by "+actor;
    assert.ok(!outstanding.includes(part));
    for(const rows of [joined,apart]){
      const steps=[...generate,...rows];
      const claims=rows.filter(s=>s.items.some(e=>e.part===part));
      assert.equal(claims.length,phase==="connections after"?1:2);
      assert.ok(!gaps(steps,"SOW-032").includes(part));
      for(const sample of claims)assert.ok(gaps(steps.filter(s=>s!==sample),"SOW-032").includes(part));
    }
  }
});
