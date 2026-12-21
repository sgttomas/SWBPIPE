import assert from "node:assert/strict";
import { test } from "node:test";
import { client,receipt,page } from "../results/test/page.js";
import { saveCsvTable } from "./csvSave.js";

test("the file is requested by selection and saving does not fetch the rest of the table", async () => {
  const {session,calls}=await client(()=>({...receipt,rows:32001}));
  const table=page({total:32001,offset:32000,selection:256});
  assert.equal(await saveCsvTable(session,table),"Saved 32001 rows to Results.csv");
  assert.deepEqual(calls,[{name:"save_result_table",args:{solve:"solve-1",revision:2,selection:256}}]);
});
