import {assert,click,input,row,test,trial,type} from "./trial.js";

test("an absent wall thickness needs a unit and cannot submit with only a magnitude",async()=>{
  const section = row("section","s");
  const t = await trial([section],section);
  click("Edit Wall thickness");
  assert.equal(input("Wall thickness unit").value,"");
  type("Wall thickness","6");
  click("Apply");
  assert.deepEqual(t.edits,[]);
  assert.equal(input("Wall thickness").value,"6");
});
