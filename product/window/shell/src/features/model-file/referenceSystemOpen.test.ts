import {test} from "node:test";
import assert from "node:assert/strict";
import {client,model,section,material,entry} from "./test/model.js";
import {overview} from "./modelDocumentShape.js";

test("all materials and sections retain their identities and given units across case changes",async()=>{
  const other={...section,id:"S2",fields:{...section.fields,wall_thickness:entry({value:0.375,unit:"in"})}};
  const {session,view}=await client(()=>model(1,undefined,[section,material,{kind:"case",id:"A"},other]));
  const summary=await overview(session,view);
  assert.deepEqual(summary.groups.map(g=>g.title),["Model","Section · S1","Material · M9","Section · S2"]);
  assert.equal(summary.groups[3].readings[1][1],"0.375 in");
});
