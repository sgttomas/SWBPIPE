import {test, assert, enter, click, row, trial, offers, screen} from "../condition-sets/trial.js";
import weight from "./SelfWeightPlanPanel.js";

test("the self-weight case and explicit empty region selection share a single native step with the load", async () => {
  const {calls} = trial(weight,[row("pipe","pipe:W4-1")],{offered:offers("create_load_case","create_primitive_load")});
  enter("Self-weight action","create");
  enter("Self-weight case ID","load:C1-weight");
  enter("Self-weight case label","Invented self-weight");
  enter("Case category","Static");
  enter("Gravity value","9.81");
  enter("Gravity value unit","m/s^2");
  enter("Weight load id","dead");
  enter("Weight parts","pipe");
  enter("Self-weight pipes","pipe:W4-1");
  await click("Create self-weight case");
  assert.equal(calls.length,0);
  assert.equal((screen.getByLabelText("Pressure regions") as HTMLSelectElement).value,"");
  enter("Initial loads","Start empty");
  enter("Pressure regions","No pressure regions");
  await click("Create self-weight case");
  assert.equal(calls.length,1);
  assert.equal(calls[0].name,"apply_changes");
  assert.deepEqual(calls[0].changes,[
    {id:"entry-0",operation:"create_load_case",arguments:{target:"load:C1-weight",position:1,
      values:{name:"Invented self-weight",category:"Static",loads:[],pressure_regions:[]}}},
    {id:"entry-1",operation:"create_primitive_load",arguments:{target:"dead",record:"weight_load",position:2,
      case:"load:C1-weight",values:{elements:["pipe:W4-1"],parts:["pipe"],gravity:{value:9.81,unit:"m/s^2"}}}}
  ]);
});
