import {assert,enter,field,loadDraft,loadModel,test,trial} from "./trial.js";

test("no magnitude, target, unit or test choice crosses a revision, even with the same IDs",()=>{
  const {publish}=trial(loadModel());
  loadDraft();
  enter("Target node","n");
  enter("Magnitude","700");
  publish(loadModel());
  for (const key of ["Target node","Magnitude","Load kind","Magnitude unit","Load case"]) assert.equal(field(key).value,"");
  enter("Load task","Edit case");
  enter("Existing case","A");
  enter("Hydrostatic test","Yes");
  publish();
  enter("Load task","Edit case");
  enter("Existing case","A");
  assert.equal(field("Hydrostatic test").value,"");
});
