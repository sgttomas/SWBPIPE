import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { checkCategorySteps, verifyCategoryHistory } from "./category-history.mjs";

const cases="steps/DEL-10-05/case-categories.json";
const combinations="steps/DEL-10-05/combination-categories.json";

test("a combination launch cannot replace the case category launch",()=>{
  for (const launches of [[],[{file:combinations}],[{file:cases},{file:cases}]]) {
    assert.throws(()=>verifyCategoryHistory({window:"product",launches,steps:[]}),/case-categories.json launch/);
  }
});

for (const [file,ids] of [[cases,["draft-new-reading","water-pick","upset-new-reading"]],
  [combinations,["sum-pick","band-reading","personal-new-reading"]]]) {
  test(file+" needs each category reading on its own field",()=>{
    const plan=JSON.parse(readFileSync(new URL(file,import.meta.url)));
    const steps=plan.steps.map(({id,read,expect})=>({id,status:"passed",falsified:"failed",
      observed:[{label:read,value:expect,expected:expect,falsified:"failed"}]}));
    checkCategorySteps(file,steps);
    for (const id of ids) {
      assert.throws(()=>checkCategorySteps(file,steps.filter(s=>s.id!==id)),/steps/);
      for (const patch of [{value:"operating",expected:"operating"},{label:"Revision"},{falsified:"passed"}]) {
        const wrong=structuredClone(steps);
        Object.assign(wrong.find(s=>s.id===id).observed[0],patch);
        assert.throws(()=>checkCategorySteps(file,wrong),new RegExp(id+" reading"));
      }
    }
  });
}
