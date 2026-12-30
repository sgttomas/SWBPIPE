import { act, assert, example, press, read, screen } from "../model-file/test/window.js";
import { cleanup, fireEvent } from "@testing-library/react";
import { mount, original, pendingReply, result, states, warnings } from "./fixture.js";
import { view } from "../../test/session.js";

const kink = "CURVED_BEND_TANGENT_DISCONTINUITY";
const empty = "No warnings were recorded outside the cases and combinations.";

example("only the inspected solve names its own warnings, independently of pages and units", async () => {
  const {sent}=await mount(undefined,result,args=>warnings(args,[kink,"RULE_CHECK_INPUTS_MISSING","BEND_USER_MODIFIER_INPUT_MISSING","OTHER_WARNING"]));
  await read("Project history");
  assert.equal(sent.length,1);
  press("Inspect solve 1.1");
  await screen.findByText(kink);
  screen.getByText("A bend does not meet the adjoining pipe in line.");
  screen.getByText("Case weight · Solved with warning · Check inputs");
  screen.getByText("The inputs for bend stress factors are incomplete.");
  screen.getByText("BEND_USER_MODIFIER_INPUT_MISSING");
  screen.getByText("The solve did not have the inputs for a rule check.");
  screen.getByText("RULE_CHECK_INPUTS_MISSING");
  screen.getByText("OTHER_WARNING");
  await read("Recorded rows");
  press("Next");
  assert.equal(await read("Result ID"),"reading-8");
  fireEvent.change(screen.getByLabelText("Recorded units"),{target:{value:"si"}});
  assert.equal(await read("Recorded value"),"-0.000493647 m");
  screen.getByText(kink);
  assert.deepEqual(sent.filter(call=>call.name==="read_project_warnings"),[
    {name:"read_project_warnings",args:{solve:"job-1",state:"model-A",revision:1},revision:1},
  ]);
  press("Back to history");
  assert.equal(screen.queryAllByText(kink).length,0);
});

example("a zero-row solve can have warnings alongside a refusal", async () => {
  const run={...states[0].solves[1],rows:0};
  await mount(()=>({revision:1,states:[{...states[0],solves:[run]}]}),result,args=>warnings(args,[kink]));
  await read("Project history");
  press("Inspect solve 1.1");
  await screen.findByText(kink);
  screen.getByText("No result rows recorded.");
  screen.getByText(/Operand unavailable/);
});

example("a refused warning read can be retried without losing the result or implying all clear",async()=>{
  let failed=true;
  const {sent}=await mount(undefined,result,args=>{
    if(failed)throw Error("Not enough memory");
    return warnings(args,[]);
  });
  await read("Project history");
  press("Inspect solve 1.1");
  assert.match((await screen.findByRole("alert")).textContent!,/Not enough memory/);
  assert.equal(screen.queryAllByText(empty).length,0);
  await read("Recorded rows");
  fireEvent.click(screen.getAllByRole("button",{pressed:false})[0]);
  failed=false;
  press("Retry warnings");
  await screen.findByText(empty);
  screen.getByText("Case weight · Solved with warning · Check inputs");
  assert.equal(await read("Result ID"),"reading-1");
  assert.deepEqual(sent.at(-1),sent[1]);
  assert.equal(sent.filter(call=>call.name==="read_project_page").length,1);
});

example("misbound, current or malformed answers never become an empty or unrelated warning list",async()=>{
  for(const bad of [{identity:null},{identity:{...original,state:3}},{identity:{...original,solve:"other"}},{identity:{...original,state:"other"}},
    {identity:{...original,revision:2}},{project_revision:2},{current:true},
    ...[null,{},[" "],[kink,kink],[kink,1]].map(warnings_of_no_case=>({warnings_of_no_case}))]){
    await mount(undefined,result,args=>({...warnings(args,[kink]),...bad}));
    await read("Project history");
    press("Inspect solve 1.1");
    await screen.findByRole("alert");
    assert.equal(screen.queryAllByText(empty).length,0);
    assert.equal(screen.queryAllByText(kink).length,0);
    assert.equal(await read("Result ID"),"reading-0");
    cleanup();
  }
});

example("late warnings and errors cannot follow a new selection or replacement project",async()=>{
  for(const fail of [false,true]){
    const pending=pendingReply();
    let revision=1;
    const {emit,again}=await mount(()=>({revision,states}),args=>result(args,revision),
      args=>args.solve===original.solve?pending.promise:warnings(args,[],revision));
    await read("Project history");
    press("Inspect solve 1.1");
    screen.getByText("Reading warnings for this solve…");
    assert.equal(screen.queryAllByText(empty).length,0);
    press("Back to history");
    press("Inspect solve 1.2");
    await screen.findByText(empty);
    await act(async()=>fail?pending.reject(Error("obsolete")):pending.resolve(warnings(original,[kink])));
    assert.equal(screen.queryAllByRole("alert").length,0);
    assert.equal(screen.queryAllByText(kink).length,0);
    press("Back to history");
    if(!fail){
      press("Inspect solve 1.1");
      await screen.findByText(kink);
      revision=2;
      emit({event:"view",view:view(2),opened_at:2});
      again();
      await read("Project history");
      assert.equal(screen.queryAllByText(kink).length,0);
    }
    cleanup();
  }
});
