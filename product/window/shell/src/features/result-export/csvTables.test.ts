import assert from "node:assert/strict";
import { test } from "node:test";
import { page,row,firstView,columns,job,client } from "../results/test/page.js";
import { prepareTable } from "./resultExportAdapter.js";
import { cell, displayed } from "./csvValues.js";

test("the reader chooses the labels, unit and rounding of the displayed row", async () => {
  for (const units of ["stored","si"] as const) {
    const current = [...columns] as [string,string][] | (readonly [string,string])[];
    const labels=current.map(([k,label])=>[k==="unit" && units==="si" ? "si_unit" : k,label] as const);
    const value=row();
    const cells=[...value.cells];
    if (units==="si") {cells[6]="-0.00237505";cells[7]="m";}
    const {session}=await client(()=>page({columns:labels,rows:[{...value,cells}]}));
    const table=await prepareTable(session,job,{...firstView(),units});
    const first=table.rows[0];
    assert.equal(cell(table,first,"quantity"),"Nodal displacement Y");
    assert.equal(displayed(table,first),units==="si"?"-0.00237505 m":"-2.37505 mm");
    assert.equal(cell(table,first,"source_value"),"-2.375046 mm");
    assert.equal(cell(table,first,"unavailable"),"");
    assert.equal(displayed(table,{...first,value:null}),"No numeric value");
    assert.equal(first.value,-2.375046);
  }
});
