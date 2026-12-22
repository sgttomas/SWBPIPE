import {assert,click,edit,row,test,trial} from "./trial.js";

test("project unit symbols keep their case and use the display operation",async()=>{
  const t = await trial([row("node","n")]);
  click("Project");
  await edit("Display force","kN");
  assert.equal(t.edits[0].name,"units");
  assert.deepEqual(t.edits[0].args,{target:"study",values:{display_force:"kN"}});
});
