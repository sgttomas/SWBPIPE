import {assert,click,entered,input,row,test,trial} from "./trial.js";

test("restraints cannot silently choose a support family",async()=>{
  const support = row("support","s",{restraints:entered(["UX","UY","UZ","RX","RY","RZ"])});
  const t = await trial([support],support);
  click("Edit Family");
  assert.equal(input("Family").value,"");
  click("Cancel");
  assert.deepEqual(t.edits,[]);
});
