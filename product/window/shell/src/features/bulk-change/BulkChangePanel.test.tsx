import {assert,it,trial,enter,click,screen,input,props,splitPartsModel,row} from "../geometry-tools/trial.js";
import {BulkChangePanel} from "./BulkChangePanel.js";

it("shows affected counts and before/after values and applies one group",async () => {
  const {calls} = trial(BulkChangePanel);
  enter("Add target","pipe:S");
  enter("Add target","pipe:H");
  enter("Change","material");
  enter("Material","alloy");
  assert.match(screen.getByTestId("bulk-change-count").textContent!,/2 entities affected/);
  assert.match(screen.getByTestId("bulk-change-affected").textContent!,/pipe:SMalloy/);
  await click("Apply bulk change");
  assert.equal(calls.length,1);
  assert.equal(calls[0].name,"apply_changes");
  assert.deepEqual(calls[0].changes.map(item => item.arguments.target),["pipe:S","pipe:H"]);
});
it("starts with no restraints ticked and writes no inferred restraint",async () => {
  const {calls} = trial(BulkChangePanel);
  enter("Add target","support:E");
  enter("Change","support-kind");
  enter("Replace kind","guide");
  enter("With kind","anchor");
  for (const axis of ["UX","UY","UZ","RX","RY","RZ"]) assert.equal(input(axis).checked,false);
  await click("Apply bulk change");
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Tick the restraints/);
});
it("refuses the entire group if a support carries data replacement could discard",async () => {
  const {calls} = trial(BulkChangePanel,props([...splitPartsModel(),row("support","other-guide",{
    family:"guide",spring_stiffness:{value:300,unit:"N/m"},
  })]));
  enter("Add target","support:E");
  enter("Add target","other-guide");
  enter("Change","support-kind");
  enter("Replace kind","guide");
  enter("With kind","anchor");
  enter("Restraint action","keep");
  await click("Apply bulk change");
  assert.equal(calls.length,0);
  assert.match(screen.getByTestId("bulk-change-refused").textContent!,/spring_stiffness/);
});

it("identifies a realized bend and blocks a partial radius edit on the other bends",async () => {
  const bends = [row("bend","first",{radius:{value:12,unit:"in"}}),
    row("bend","second",{radius:{value:1,unit:"ft"}}),
    row("bend","fixed",{flexibility_in_plane:{value:1.4,unit:"1"}})];
  const {calls} = trial(BulkChangePanel,props(bends));
  for (const bend of bends) enter("Add target",bend.id);
  enter("Change","bend-radius");
  enter("Bend radius value","304.8");
  enter("Bend radius unit","mm");
  await click("Apply bulk change");
  assert.equal(calls.length,0);
  assert.match(screen.getByLabelText("Refused · fixed").textContent!,/realized bend/);
  await click("Remove fixed from selection");
  await click("Apply bulk change");
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].changes.map(change => change.arguments),["first","second"].map(target => ({
    target,record:"bend",values:{radius:{value:304.8,unit:"mm"}},
  })));
});

it("calls the pressure of a condition set gauge",() => {
  trial(BulkChangePanel);
  enter("Change","condition-set");
  assert.ok(screen.getByLabelText("Gauge pressure"));
  assert.ok(screen.getByLabelText("Gauge pressure unit"));
  assert.equal(screen.queryByLabelText("Pressure"),null);
});
