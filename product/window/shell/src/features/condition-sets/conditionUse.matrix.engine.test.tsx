import {test, assert, click, enter, row, entered, screen, offers, trial} from "./trial.js";
import conditions from "./ConditionSetsSection.js";
import {choices, marks, conditionUseIntent} from "./conditionSetIntents.js";

test("each operating choice is independent and either mark can explicitly be false", () => {
  for (const field of [...choices,...marks]) {
    for (const input of field.startsWith("use_") ? ["Yes","No"] : ["hot","cold"]) {
      const data = new FormData();
      data.set(field,input);
      assert.deepEqual(conditionUseIntent("case",data).arguments,{
        target:"case",values:{[field]:field.startsWith("use_") ? input === "Yes" : input}
      });
    }
  }
  assert.throws(() => conditionUseIntent("case",new FormData()),/Choose/);
});

test("stored case choices remain visible and clear is a separate explicit edit", async () => {
  const {calls} = trial(conditions,[
    row("case","run",{pressure_condition:entered("hot",true),use_added_weight:entered(false)}),
    row("condition","hot")], {offered:offers("set_load_case_condition_use","clear_load_case_condition_use")});
  enter("Condition case","run");
  assert.equal(screen.getByLabelText("run · Pressure condition").textContent,"hot");
  assert.equal(screen.getByLabelText("run · Use added weight").textContent,"No");
  enter("Temperature condition key","hot");
  await click("Apply condition use");
  assert.deepEqual(calls[0].changes[0].arguments,{target:"run",values:{temperature_condition:"hot"}});
  await click("Clear condition use");
  assert.deepEqual(calls[1].changes[0],{id:"entry-0",operation:"clear_load_case_condition_use",arguments:{target:"run"}});
});
