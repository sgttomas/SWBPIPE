import {test, assert, act, row, enter, screen, offers, trial} from "./trial.js";
import conditions from "./ConditionSetsSection.js";

test("the read-only preview preserves diagnostics and generated values with units", async () => {
  trial(conditions,[row("case","run")],{offered:offers("preview_conditions"),
    read: async name => {
      assert.equal(name,"preview_conditions");
      return {revision:4,resolution:{resolved:true,diagnostics:[{
        severity:"warning",code:"TEST",message:"Check temperature",remediation:"Review this pipe.",affected_refs:["pipe"]
      }],cases:[{case_id:"run",wind_exposed_pipe_refs:["pipe"],generated_primitive_loads:[{
        id:"a",target:{pipe:"pipe"},magnitude:{value:-0.5,unit:"N/m"},category:"weight",dimension:"force per length",direction:"global_y"
      }]}]}};
    }});
  enter("Condition case","run");
  assert.ok(await screen.findByText("Review this pipe."));
  assert.ok(screen.getByText("warning: TEST"));
  assert.ok(screen.getByText("-0.5 N/m"));
  assert.ok(screen.getByText("global_y"));
});

test("a reply that arrives after a revision change cannot replace a newer refusal", async () => {
  let resolve!: (value: unknown) => void;
  const first = new Promise<unknown>(finish => {resolve = finish;});
  const cases = [row("case","run")];
  let reads = 0;
  const {publish} = trial(conditions,cases,{offered:offers("preview_conditions"),
    read: async () => {
      if (++reads === 1) return first;
      throw Error("Only current refusal");
    }});
  enter("Condition case","run");
  publish(cases);
  enter("Condition case","run");
  await screen.findByText(/Only current refusal/);
  await act(async () => {resolve({revision:4,resolution:{refusal:"Old outcome",cases:[], diagnostics:[]}});});
  assert.ok(screen.getByText(/Only current refusal/));
  assert.equal(screen.queryByText(/Old outcome/),null);
});
