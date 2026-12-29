import {test, assert, click, enter, row, entered, screen, offers, trial} from "./trial.js";
import conditions from "./ConditionSetsSection.js";
import wind from "../wind-exposure/WindExposureForm.js";

test("the pipe condition field assigns and clears an operating condition by identity", async () => {
  const records = [row("condition","hot",{name:entered("Hot run")}), row("pipe","p")];
  const {calls,publish} = trial(conditions,records,{offered:offers("assign_condition_set")});
  assert.equal((screen.getByLabelText("Assigned pipe") as HTMLSelectElement).value,"");
  enter("Assignment id","hot-p");
  enter("Assigned pipe","p");
  enter("Condition set","hot");
  enter("Temperature","180");
  enter("Temperature unit","degC");
  await click("Assign condition set");
  assert.deepEqual(calls[0].changes,[{id:"entry-0",operation:"assign_condition_set",arguments:{
    target:"hot-p",position:2,values:{condition:"hot",element:"p",temperature:{value:180,unit:"degC"}}
  }}]);
  publish([...records,row("operating_values","hot-p",{
    condition:entered("hot"),element:entered("p"),temperature:entered({value:180,unit:"degC"},true)
  })]);
  assert.equal(screen.getByLabelText("hot-p · Temperature").textContent,"180 degC");
  assert.ok(screen.getByText(/Pending/));
  assert.match(screen.getByRole("note").textContent!,/In use by p/);
  await click("Clear assignment hot-p");
  assert.deepEqual(calls[1].changes[0].arguments,{target:"hot-p"});
  assert.deepEqual(calls[1].expected,{model:5});
});

test("wind exposure commits a new span with the load and refuses overlapping intervals", async () => {
  const {calls} = trial(wind,[row("pipe","p"),row("wind_load","gust")],
    {offered:offers("create_wind_span","update_load")});
  enter("Wind load","gust");
  await click("Add exposure span");
  enter("Span 1 id","s");
  enter("Span 1 member","p");
  enter("Span 1 start fraction (1)","0.25");
  enter("Span 1 end fraction (1)","0.75");
  enter("Whole exposed members","p");
  await click("Apply wind exposure");
  assert.match(screen.getByRole("alert").textContent!,/whole or partial/);
  enter("Whole exposed members","");
  await click("Add exposure span");
  enter("Span 2 id","t");
  enter("Span 2 member","p");
  enter("Span 2 start fraction (1)","0.5");
  enter("Span 2 end fraction (1)","1");
  await click("Apply wind exposure");
  assert.match(screen.getByRole("alert").textContent!,/overlap/);
  assert.equal(calls.length,0);
  await click("Remove span 2");
  await click("Apply wind exposure");
  assert.equal(calls.length,1);
  assert.deepEqual(calls[0].changes.map(item => item.operation),["create_wind_span","update_load"]);
  assert.deepEqual(calls[0].changes[0].arguments,{target:"s",position:2,values:{
    element:"p",start_fraction:{value:0.25,unit:"1"},end_fraction:{value:0.75,unit:"1"}}});
  assert.deepEqual(calls[0].changes[1].arguments,{record:"wind_load",target:"gust",values:{spans:["s"]}});
});
