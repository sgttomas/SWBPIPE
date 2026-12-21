import {test} from "node:test";
import assert from "node:assert/strict";
import {client,entry,model} from "./test/model.js";
import {overview} from "./modelDocumentShape.js";

test("missing pressure and offered values stay unentered",async()=>{
  const base=model(1,undefined,[{id:"steel",kind:"material",fields:{}}]);
  const empty={...base,document:{...base.document,project:{fields:{
    up:{offered:"+Y"},shear_model:entry("timoshenko_annulus_energy_v1"),
  }}}};
  const {session,view}=await client(()=>empty);
  const {groups}=await overview(session,view);
  assert.deepEqual(groups[0].readings,[["Model records","1"],["Up axis","Not entered"],
    ["Pressure treatment","Not entered"],["Shear model","Timoshenko annulus energy"]]);
  assert.deepEqual(groups[1].readings.map(row=>row[1]),["Not entered","Not entered","Not entered"]);
});
