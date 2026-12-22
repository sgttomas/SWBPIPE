import {assert,edit,entered,row,test,trial} from "./trial.js";

test("the support modifier gets the exact family key without inventing hardware",async()=>{
  const support = row("support","S",{family:entered("guide")});
  const t = await trial([support],support);
  await edit("Family","line_stop");
  assert.equal(t.edits[0].name,"support");
  assert.deepEqual(t.edits[0].args,{target:"S",record:"support",values:{family:"line_stop"}});
});
