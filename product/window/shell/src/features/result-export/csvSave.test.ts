import assert from "node:assert/strict";
import { test } from "node:test";
import { client,receipt,page } from "../results/test/page.js";
import { saveCsvTable } from "./csvSave.js";

test("save distinguishes a cancellation, a named refusal and completed writes", async () => {
  for (const rows of [0,1,2,3000]) {
    const {session}=await client(()=>({...receipt,rows,byte_count:1}));
    assert.equal(await saveCsvTable(session,page({total:rows})), "Saved "+rows+(rows===1?" row to ":" rows to ")+"Results.csv");
  }
  const cancelled=await client(()=>null);
  assert.equal(await saveCsvTable(cancelled.session,page()),"Save cancelled");
  const denied=await client(()=>{throw Error("File exists");});
  await assert.rejects(saveCsvTable(denied.session,page()),/File exists/);
});
