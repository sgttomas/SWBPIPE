import assert from "node:assert/strict";
import { test } from "node:test";
import { client,receipt,page } from "../results/test/page.js";
import { saveSelection } from "./nativeResultSave.js";

test("the destination belongs to the native chooser even when the result contains path-like text", async () => {
  const {session,calls}=await client(()=>receipt);
  const table={...page(),path:"invented.csv",csv:"unexpected",bytes:99};
  assert.equal(await saveSelection(session,table),receipt);
  assert.deepEqual(calls,[{name:"save_result_table",args:{solve:"solve-1",revision:2,selection:3}}]);
});
