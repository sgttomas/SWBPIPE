import assert from "node:assert/strict";
import { test } from "node:test";
import { client,identity,page,receipt } from "../results/test/page.js";
import { saveCsvTable } from "./csvSave.js";

test("a receipt for another solve or an incomplete file cannot report success", async () => {
  for (const fields of [{outcome:"failed"},{outcome:""},{rows:0},{rows:2},{file_name:" "},{byte_count:0},{byte_count:-1},
    {byte_count:0.5},{byte_count:"42"},{byte_count:Number.MAX_SAFE_INTEGER+1},
    {identity:{...identity,solve:"other"}},{identity:{...identity,revision:5}},{identity:{...identity,state:"different"}}]) {
    const {session}=await client(()=>({...receipt,...fields}));
    await assert.rejects(saveCsvTable(session,page()),/receipt does not match/);
  }
});
