import {test, assert, enter, click, row, trial, offers, screen, entered} from "../condition-sets/trial.js";
import weight from "./SelfWeightPlanPanel.js";
import {encode} from "../entry/encoding.js";

test("the planner shows component evidence and warnings and never applies the computed load", async () => {
  const {calls,publish} = trial(weight,[row("pipe","p")],{project:row("project","test",{up:entered("-Y")}),
    offered:offers("generate_self_weight_operation_plan"),read:async (name,args) => {
      assert.equal(name,"generate_self_weight_operation_plan");
      assert.deepEqual(JSON.parse(encode(args)).gravity,{value:9.8,unit:"m/s^2",axis:"global_y"});
      return {status:"ready",plan:{source_model_hash:"invented",source_evidence:[{component:"valve"}],
        changes:[{target_ref:"dead",change_kind:"sample_action"}],
        warnings:[{code:"TEST",severity:"warning",message:"Inspect mass"}]}};
    }});
  enter("Plan case ID","g");
  enter("Plan case label","Invented");
  enter("Plan pipe 1","p");
  enter("Plan gravity","9.8");
  enter("Plan gravity unit","m/s^2");
  enter("Self-weight provenance","Invented");
  screen.getByText("Inspect native pipe weight evidence").click();
  await click("Generate self-weight plan");
  assert.match(screen.getByLabelText("Self-weight source evidence").textContent!,/valve/);
  assert.equal(screen.getByLabelText("Proposed load count").textContent,"1");
  assert.equal(screen.getByLabelText("Evidence pipe 1").textContent,"Not supplied");
  assert.equal(screen.getByLabelText("Proposed pipe 1").textContent,"Not supplied");
  assert.ok(screen.getByText(/Inspect mass/));
  assert.equal(calls.length,0);
  publish([]);
  assert.equal(screen.queryByLabelText("Self-weight source evidence"),null);
});
