import {test, assert, enter, click, row, trial, offers, screen} from "../condition-sets/trial.js";
import weight from "./SelfWeightPlanPanel.js";

test("an existing case diagnostic returns verbatim without applying a load", async () => {
  const {calls} = trial(weight,[row("case","old"),row("pipe","p")],{offered:offers("generate_self_weight_operation_plan"),
    read:async () => ({status:"blocked",diagnostics:[{code:"EXISTING",message:"Case already exists",remediation:"Choose another id"}]})});
  screen.getByText("Inspect native pipe weight evidence").click();
  enter("Plan case ID","old");
  enter("Plan case label","Invented");
  enter("Plan pipe 1","p");
  enter("Plan gravity","9.8");
  enter("Plan gravity unit","m/s^2");
  enter("Self-weight provenance","Invented");
  await click("Generate self-weight plan");
  assert.match(screen.getByRole("alert").textContent!,/EXISTING: Case already exists Choose another id/);
  assert.equal(calls.length,0);
});
