import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { checkOperatingSteps, verifyOperatingConditions } from "./operating-conditions.mjs";

const {steps}=JSON.parse(readFileSync(new URL("./steps/DEL-10-05/operating-conditions.json",import.meta.url)));

test("the operating case comparison requires its own complete product launch",()=>{
  const file="steps/DEL-10-05/operating-conditions.json";
  for (const launches of [[],[{file:"steps/DEL-10-05/imposed-motion.json"}],[{file},{file}]]) {
    assert.throws(()=>verifyOperatingConditions({window:"product",launches,steps:[]}),/operating-conditions launch/);
  }
});

test("condition and mixed load entries require the right reading on the named input",()=>{
  const actual=steps.map(({id,read,expect})=>({id,status:"passed",falsified:"failed",
    observed:[{label:read,value:expect,expected:expect,falsified:"failed"}]}));
  checkOperatingSteps(actual);
  for (const id of ["hot-outlet-temperature-unit","cold-outlet-pressure-unit","draw-case","torque-target",
    "draw-value","draw-unit","torque-value","torque-unit"]) {
    for (const change of [{label:"Revision"},{value:"0",expected:"0"},{falsified:"passed"}]) {
      const altered=structuredClone(actual);
      Object.assign(altered.find(s=>s.id===id).observed[0],change);
      assert.throws(()=>checkOperatingSteps(altered),new RegExp(id+" reading"));
    }
  }
  assert.throws(()=>checkOperatingSteps(actual.filter(s=>s.id!=="draw-before-model")),/operating-conditions steps/);
});
