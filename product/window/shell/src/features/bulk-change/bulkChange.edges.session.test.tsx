import {assert,it,props,row,trial,enter,click,splitPartsModel} from "../geometry-tools/trial.js";
import {BulkChangePanel} from "./BulkChangePanel.js";
import {supportDeleteReferences,buildBulkChangeBatch} from "./bulkChange.js";

it("refuses a normal-reaction source and load targets, sorting load IDs by byte",() => {
  const model = props([...splitPartsModel(),row("support","F",{normal_support:"support:E"}),
    row("imposed_motion","motion-2",{support:"support:E"}),row("imposed_motion","motion-1",{support:"support:E"})]);
  assert.deepEqual(supportDeleteReferences(model.records,"support:E"),["motion-1","motion-2","F"]);
  assert.throws(() => buildBulkChangeBatch(model,[{kind:"support",id:"support:E"}],
    {kind:"support-remove",family:"guide"},new window.FormData()),/refused/);
});
it("a guide replaced by an anchor keeps exactly its own restraints on request",async () => {
  const {calls} = trial(BulkChangePanel);
  enter("Add target","pipe:H");
  enter("Change","support-kind");
  enter("Replace kind","guide");
  enter("With kind","anchor");
  enter("Restraint action","keep");
  await click("Apply bulk change");
  assert.equal(calls[0].changes[0].operation,"update_support");
  assert.deepEqual(calls[0].changes[0].arguments.values,{family:"anchor"});
});
it("refuses a realized bend radius change",() => {
  const model = props([row("bend","elbow",{flexibility_in_plane:{value:1.2,unit:"1"}})]);
  assert.throws(() => buildBulkChangeBatch(model,[{kind:"bend",id:"elbow"}],
    {kind:"bend-radius",value:"25",unit:"mm"},new window.FormData()),/refused/);
});
