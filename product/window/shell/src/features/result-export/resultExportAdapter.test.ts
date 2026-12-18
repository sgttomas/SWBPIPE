import assert from "node:assert/strict";
import { test } from "node:test";
import { client,job,firstView,page,row } from "../results/test/page.js";
import { prepareTable } from "./resultExportAdapter.js";

test("native selection receives the whole filter and the locate request before paging", async () => {
  const filter={family:"force",case:"load_case:W",text:"α",entities:["node A"],kinds:["force"]};
  const sort={column:"value",direction:"descending" as const};
  const query={offset:8,limit:3,locate:17,sort,filter};
  const returned=page({offset:8,total:10,located:8,rows:[row(17),row(9)],
    columns:page().columns.map(([key,label])=>[key==="unit"?"si_unit":key,label])});
  const {session,calls}=await client(()=>returned);
  assert.equal(await prepareTable(session,job,{...firstView(),...query,units:"si"}),returned);
  assert.deepEqual(calls,[{name:"prepare_result_table",args:{...job,units:"si",query}}]);
});
