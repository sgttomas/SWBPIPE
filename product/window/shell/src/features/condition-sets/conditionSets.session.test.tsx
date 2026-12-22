import {test, assert, click, enter, row, entered, screen, offers, trial} from "./trial.js";
import conditions from "./ConditionSetsSection.js";

test("undo, redo and reopening follow the native view, with no earlier draft", async () => {
  const earlier = [row("condition","hot",{name:entered("Hot run",true)})];
  const revised = [row("condition","hot",{name:entered("Warm run")})];
  const {calls,publish} = trial(conditions,earlier,{offered:offers("update_condition_set")});
  enter("Rename hot","Warm run");
  await click("Rename condition hot");
  assert.deepEqual(calls[0].expected,{model:4});
  assert.equal(screen.getByLabelText("hot · Name").textContent,"Hot run");
  for (const records of [revised, earlier, revised, earlier]) {
    publish(records);
    assert.equal(screen.getByLabelText("hot · Name").textContent,records[0].fields.name.entered?.value);
    assert.equal((screen.getByLabelText("Rename hot") as HTMLInputElement).value,"");
    assert.equal(!!screen.queryByText(/Pending/),records === earlier);
    enter("Rename hot","Discard this draft");
  }
  publish([]);
  assert.equal(screen.queryByLabelText("hot · Name"),null);
  assert.equal(calls.length,1);
});
