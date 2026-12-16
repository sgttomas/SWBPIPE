import assert from "node:assert/strict";
import { test } from "node:test";
import { page,row,columns,firstView,client,job } from "../results/test/page.js";
import { prepareTable } from "./resultExportAdapter.js";

test("column omission, repeated labels and rows with the wrong field count cannot reach export", async () => {
  for (const fields of [
    ...columns.map(([omitted]) => columns.filter(([key]) => key !== omitted)),
    [...columns, columns[0]],
    [...columns, ["si_unit", "Unit"] as const],
    columns.map(([key,label]) => [key === "unit" ? "si_unit" : key, label] as const),
  ]) {
    const changed = page({ columns:fields, rows:[{...row(),cells:fields.map(([,label]) => label)}] });
    const {session}=await client(()=>changed);
    await assert.rejects(prepareTable(session,job,firstView()), /Missing or repeated result columns/);
  }
  for (const changed of [
    page({rows:[{...row(),cells:row().cells.slice(1)}]}),
    page({rows:[{...row(),cells:row().cells.map((v,i)=>i===5?null:v) as string[]}]}),
  ]) {
    const {session}=await client(()=>changed);
    await assert.rejects(prepareTable(session,job,firstView()), /Incomplete result row/);
  }
  for (const fields of [columns, [...columns, ["si_unit", "Unit"] as const]]) {
    const {session} = await client(() => page({columns: fields, total: 0, rows: []}));
    await assert.rejects(prepareTable(session,job,{...firstView(), units:"si"}), /Missing or repeated result columns/);
  }
});
