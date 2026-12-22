import {test, assert, enter, click, row, trial, offers, screen, entered} from "../condition-sets/trial.js";
import weight from "./SelfWeightPlanPanel.js";

test("refresh replaces only explicitly changed inputs without regenerating case or manual loads", async () => {
  const {calls} = trial(weight,[row("weight_load","dead",{
    elements:entered(["p"]),parts:entered(["pipe","contents"]),gravity:entered({value:9.81,unit:"m/s^2"},true)
  }),row("point_load","manual")],{offered:offers("update_load")});
  enter("Self-weight action","refresh");
  enter("Existing weight load","dead");
  assert.equal(screen.getByLabelText("dead · Gravity").textContent,"9.81 m/s^2");
  assert.ok(screen.getByText(/Pending/));
  await click("Update self-weight");
  assert.equal(calls.length,0);
  enter("Gravity value","10");
  enter("Gravity value unit","m/s^2");
  await click("Update self-weight");
  assert.deepEqual(calls[0].changes,[{id:"entry-0",operation:"update_load",arguments:{
    record:"weight_load",target:"dead",values:{gravity:{value:10,unit:"m/s^2"}}
  }}]);
});
