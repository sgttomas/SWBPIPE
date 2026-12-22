import {assert,edit,entered,row,test,trial} from "./trial.js";

test("tee modifier source edits preserve the other geometry reference",async()=>{
  const tee = row("tee","T",{modifier_source:entered("A"),geometry_source:entered("B")});
  const t = await trial([tee],tee);
  await edit("Modifier source","Drawing 8");
  assert.deepEqual(t.edits[0].args,{target:"T",record:"tee",values:{modifier_source:"Drawing 8"}});
});
