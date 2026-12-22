import {assert,edit,entered,quantity,row,test,trial} from "./trial.js";

test("point load edits address the load alone and keep the selected force unit",async()=>{
  const load = row("point_load","pull",{node:entered("tip"),force_y:quantity(-4,"kN"),moment_z:quantity(8,"N*m")});
  const t = await trial([load],load);
  await edit("Force Y","-200","lbf");
  assert.equal(t.edits.length,1);
  assert.equal(t.edits[0].name,"load");
  assert.deepEqual(t.edits[0].args,{target:"pull",record:"point_load",values:{force_y:{value:-200,unit:"lbf"}}});
});
