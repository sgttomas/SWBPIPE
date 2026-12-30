import assert from "node:assert/strict";
import { test } from "node:test";
import { page,row,columns,firstView,client,job } from "../results/test/page.js";
import { prepareTable } from "./resultExportAdapter.js";

test("column omission, repeated labels and rows with the wrong field count cannot reach export", async () => {
  for (const fields of [
    ...columns.map(([omitted]) => columns.filter(([key]) => key !== omitted)),
    [...columns, columns[0]],
    [...columns, columns[11]],
    [...columns, ["other", "Sign convention"] as const],
    columns.map(([key,label]) => [key, key === "sign_convention" ? "Wrong" : label] as const),
    [...columns, ["si_unit", "Unit"] as const],
    columns.map(([key,label]) => [key === "unit" ? "si_unit" : key, label] as const),
  ]) {
    const changed = page({ columns:fields, rows:[{...row(),cells:fields.map(([,label]) => label)}] });
    const {session}=await client(()=>changed);
    await assert.rejects(prepareTable(session,job,firstView()), /Missing or repeated result columns/);
  }
  for (const changed of [
    page({rows:[{...row(),cells:row().cells.slice(1)}]}),
    page({rows:[{...row(),cells:row().cells.slice(0,11)}]}),
    page({rows:[{...row(),cells:[...row().cells,row().sign]}]}),
    page({rows:[{...row(),cells:[...row().cells.slice(0,11),"Different sign"]}]}),
    page({rows:[{...row(),sign:""}]}),
    page({rows:[{...row(),sign:undefined as unknown as string}]}),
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

test("a sign must be present in both the selected reading and the exported row", async () => {
  const old = page({columns:columns.slice(0,11),rows:[{...row(),cells:row().cells.slice(0,11)}]});
  const {session} = await client(()=>old);
  await assert.rejects(prepareTable(session,job,firstView()), /Missing or repeated result columns/);
  const sign = "+X along pipe axis.";
  const quoted = page({rows:[{...row(),sign,cells:[...row().cells.slice(0,11),"'" + sign]}]});
  const accepted = await client(()=>quoted);
  assert.equal((await prepareTable(accepted.session,job,firstView())).rows[0].sign,sign);
});
