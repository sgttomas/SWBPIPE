import assert from "node:assert/strict";
import {test} from "node:test";
import {verifyRetainedWindow} from "./retained-fields.mjs";

test("a missing or repeated retained-fields launch supplies no evidence",()=>{
  const run={file:"steps/DEL-10-04/retained-fields.json"};
  for (const launches of [[],[run,run],[{file:"steps/DEL-05-04/find-refusal-tool.json"}]]) {
    assert.throws(()=>verifyRetainedWindow({window:"product",launches,steps:[]}),/retained fields launch/);
  }
});
