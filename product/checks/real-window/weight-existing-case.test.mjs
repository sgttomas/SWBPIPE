import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {checkWeightReadings,verifyExistingCaseWeight} from "./weight-existing-case.mjs";

const file="steps/DEL-10-05/weight-existing-case.json";
const plan=JSON.parse(readFileSync(new URL(file,import.meta.url)));

test("weight evidence requires its own launch and exactly one installed primitive load command",()=>{
  const result={window:"product",launches:[],steps:[]};
  assert.throws(()=>verifyExistingCaseWeight(result),/weight-existing-case launch/);
  for (const capabilities of [[],["create_primitive_load","create_primitive_load"]]) {
    const launch={file,failures:[],identity:{capabilities}};
    assert.throws(()=>verifyExistingCaseWeight({...result,launches:[launch]}),/installed primitive load command/);
  }
});

test("the original basis, conversion, applied gravity, signed up and pending marks are independent readings",()=>{
  const steps=plan.steps.map(({id,read,expect,requirements,items})=>({id,requirements,items,status:"passed",falsified:"failed",
    observed:[{label:read,value:expect,expected:expect,falsified:"failed"}]}));
  checkWeightReadings(steps);
  for (const [id,wrong] of [["up","+Y"],["gravity-direction","-Y"],["stored-0","imported"],["stored-4","9.63 m/s^2"],
    ["personal-gravity","9.75 m/s^2"],["marked-load-gravity-source","Entered · person"],
    ["stored-9","Entered · assistant"],["ready-member","inlet"],["ready-case","standby"]]) {
    const copy=structuredClone(steps);
    const reading=copy.find(step=>step.id===id).observed[0];
    reading.value=reading.expected=wrong;
    assert.throws(()=>checkWeightReadings(copy),new RegExp(id+" reading"));
  }
  assert.throws(()=>checkWeightReadings(steps.filter(s=>s.id!=="person-before-model")),/weight steps/);
});
