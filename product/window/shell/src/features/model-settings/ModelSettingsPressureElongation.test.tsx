import {assert,cell,choose,click,row,screen,test,trial} from "./trial.js";

test("pressure elongation requires explicit operating cases and one direct group",async()=>{
  const {calls,latest,publish}=await trial(row("project","study"),[
    row("case","run",{pressure_regions:cell(["line"])}),row("case","standby"),row("case","test"),
  ]);
  assert.equal(screen.queryByLabelText("Pressure elongation"),null);
  await publish(row("project","study",{pressure_treatment:cell("exact_pressure_v3")}));
  assert.ok(screen.getByText(/Not included · run/));
  choose("Pressure elongation","Include");
  await click("Apply pressure elongation");
  assert.equal(calls.length,0);
  await click("run");
  await click("standby");
  await click("Apply pressure elongation");
  assert.equal(calls.length,1);
  for(const [index,target] of ["run","standby"].entries()) {
    assert.deepEqual(latest()[index].arguments,{target,values:{pressure_elongation:true}});
  }
  assert.equal(latest().length,2);
  choose("Pressure elongation","Exclude");
  await click("Apply pressure elongation");
  assert.equal(latest()[0].arguments.values.pressure_elongation,false);
  choose("Pressure elongation","Clear");
  await click("Apply pressure elongation");
  assert.deepEqual(latest()[0].arguments,{target:"run",field:"pressure_elongation"});
});
