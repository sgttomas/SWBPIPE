import {test} from "node:test";
import assert from "node:assert/strict";
import {client,model,section} from "./test/model.js";
import {overview} from "./modelDocumentShape.js";

test("large geometry never becomes a second document in the file panel",async()=>{
  const rows=Array.from({length:4000},(_,i)=>({kind:"node",id:"rack-"+i,fields:{}}));
  const {session,view}=await client(()=>model(1,undefined,[...rows,section]));
  const summary=await overview(session,view);
  assert.equal(summary.groups.length,2);
  assert.deepEqual(summary.groups[0].readings[0],["Model records","4001"]);
  assert.ok(!JSON.stringify(summary).includes("rack-"));
});
