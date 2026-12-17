import assert from "node:assert/strict";
import { test } from "node:test";
import { page,row,firstView,client,job } from "../results/test/page.js";
import { prepareTable } from "./resultExportAdapter.js";

test("the opening table requests exactly one bounded slice of the selected solve", async () => {
  const view = firstView();
  assert.deepEqual(view,{offset:0,limit:8,units:"stored",filter:{}});
  const {session,calls}=await client();
  assert.deepEqual(await prepareTable(session,job,view),page({rows:[row()]}));
  assert.deepEqual(calls,[{name:"prepare_result_table",args:{...job, units:"stored", query:{offset:0,limit:8,filter:{}}}}]);
});
