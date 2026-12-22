import {it,assert,choose,input,open,press,project,screen} from "./trial.js";
import {PROJECT_UNIT_KEYS, PROJECT_UNIT_PRESETS, PROJECT_UNIT_LABELS} from "./projectUnitSelection.js";

it("starts without a preset and cancels without a commit",async()=>{
  const {sent}=await open(project({}));
  assert.equal(input("Unit preset").value,"");
  assert.equal(screen.queryByTestId("project-units-table"),null);
  choose("Unit preset","si");
  await press("Cancel preset");
  assert.equal(input("Unit preset").value,"");
  assert.deepEqual(sent(),[]);
});

for (const preset of PROJECT_UNIT_PRESETS) {
  it(`shows all seven ${preset.label} symbols before committing only changed choices as one step`,async()=>{
    const {sent}=await open(project({force:preset.units.force}));
    choose("Unit preset",preset.id);
    for(const key of PROJECT_UNIT_KEYS) {
      assert.equal(input(PROJECT_UNIT_LABELS[key]+" unit").value,preset.units[key]);
    }
    assert.deepEqual(sent(),[]);
    await press("Apply unit preset");
    assert.equal(sent().length,1);
    const changes=sent()[0].arguments.changes;
    assert.equal(changes.length,6);
    assert.deepEqual(changes.map((change:{arguments:unknown})=>change.arguments),
      PROJECT_UNIT_KEYS.filter(key=>key!=="force").map(key=>({target:"study",values:{["display_"+key]:preset.units[key]}})));
  });
}

it("offers a Custom choice per key without silently completing missing values",async()=>{
  const {sent}=await open(project({}));
  choose("Unit preset","custom");
  for (const key of PROJECT_UNIT_KEYS) assert.equal(input(PROJECT_UNIT_LABELS[key]+" unit").value,"");
  choose("Length unit","mm");
  await press("Apply unit preset");
  assert.deepEqual(sent(),[]);
  choose("Unit preset","si");
  choose("Length unit","mm");
  assert.equal(input("Unit preset").value,"custom");
  await press("Apply unit preset");
  assert.equal(sent().length,1);
  assert.deepEqual(sent()[0].arguments.changes[0].arguments,{target:"study",values:{display_length:"mm"}});
});

it("refuses a custom symbol of the wrong dimension without applying the other units",async()=>{
  const {sent}=await open(project({length:"in",force:"kN"}),()=>{throw Error("Choose a catalog symbol for force");});
  choose("Unit preset","si");
  choose("Force unit","mm");
  assert.ok(screen.getByText(/mm is not a catalog unit for force/));
  await press("Apply unit preset");
  assert.equal(sent().length,1);
  assert.deepEqual(sent()[0].arguments.changes[1].arguments.values,{display_force:"mm"});
  assert.match(screen.getByRole("alert").textContent!,/catalog symbol for force/);
  assert.equal(input("Unit preset").value,"");
  assert.equal(screen.getByLabelText("study · Display length").textContent,"in");
  assert.equal(screen.getByLabelText("study · Display force").textContent,"kN");
});
