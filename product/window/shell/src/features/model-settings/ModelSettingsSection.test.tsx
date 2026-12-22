import {assert,cell,choose,click,row,screen,test,trial} from "./trial.js";

test("shows the native offer without applying it, sets an explicit tolerance and clears it",async()=>{
  const project = row("project","study",{near_node_distance:{offered:{value:5,unit:"mm"}}});
  const {calls,latest,publish}=await trial(project);
  assert.equal(screen.getByLabelText("Offered default").textContent,"5 mm");
  assert.equal(screen.getByLabelText("study · Near node distance").textContent,"Not entered");
  assert.equal(calls.length,0);
  await click("Use offered tolerance");
  assert.equal(latest()[0].operation,"use_offered_value");
  choose("Node-proximity tolerance","9007199254740993.1");
  choose("Node-proximity tolerance unit","mm");
  await click("Set tolerance");
  assert.match(calls[1],/"value":9007199254740993\.1,"unit":"mm"/);
  await publish(row("project","study",{near_node_distance:cell({value:4,unit:"in"})}));
  await click("Clear tolerance");
  assert.deepEqual(latest()[0].arguments,{target:"study",field:"near_node_distance"});
});

test("identifies gravity and elevation inputs without rotating any points",async()=>{
  const records=[row("weight_load","dead"),row("wind_load","wind",{profile:cell("altitude")}),
    row("wind_load","flat"),row("node","a",{x:cell({value:5,unit:"m"})})];
  const {latest}=await trial(row("project","study"),records);
  assert.equal(screen.getByLabelText("Affected loads").textContent,"dead (gravity), wind (wind elevation)");
  assert.ok(screen.getByText("Up direction missing."));
  for (const axis of ["+X","-X","+Y","-Y","+Z","-Z"]) {
    choose("Signed up axis",axis);
    await click("Set up direction");
    assert.deepEqual(latest().map((change:{arguments:object})=>change.arguments),[{target:"study",values:{up:axis}}]);
  }
});

test("neither candidate wins until explicitly selected with a gravity",async()=>{
  const {calls,latest}=await trial(row("project","study"),[row("pipe","leg",{
    imported_weight:cell({value:12,unit:"kg/m"}),section_weight:cell({value:115,unit:"N/m"}),
  })]);
  choose("Weight pipe","leg");
  assert.match(screen.getByRole("alert").textContent!,/Competing weights/);
  await click("Choose bare weight");
  assert.equal(calls.length,0);
  for (const basis of ["imported","from_section"]) {
    choose("Weight source",basis);
    choose("Conversion gravity","9.81");
    choose("Conversion gravity unit","m/s^2");
    await click("Choose bare weight");
    assert.deepEqual(latest()[0].arguments,{target:"leg",basis,gravity:{value:9.81,unit:"m/s^2"}});
  }
});
