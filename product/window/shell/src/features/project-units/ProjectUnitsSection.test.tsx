import {it,assert,choose,input,open,press,project,screen} from "./trial.js";
import {PROJECT_UNIT_KEYS,SI_PROJECT_UNITS,projectUnitChoices} from "./projectUnitSelection.js";
import {missingProjectUnitKeys, setProjectUnitIntent} from "./projectUnitIntents.js";

it("shows the seven stored choices and offers only the editor's symbols",async()=>{
  const {sent}=await open(project(SI_PROJECT_UNITS));
  for (const key of PROJECT_UNIT_KEYS) {
    const field=input(`Project ${key} unit`);
    assert.equal(field.value,"");
    assert.deepEqual(Array.from(field.options).slice(1).map(o=>o.value),projectUnitChoices(key));
    assert.equal(screen.getByLabelText("study · Display "+key).textContent,SI_PROJECT_UNITS[key]);
  }
  assert.deepEqual(sent(),[]);
});

it("commits only the key chosen, keeping the stored symbol visible until the native view changes",async()=>{
  const row=project(SI_PROJECT_UNITS);
  const {sent,publish}=await open(row);
  choose("Project force unit","kN");
  assert.deepEqual(sent(),[]);
  await press("Set force unit");
  assert.equal(sent().length,1);
  assert.equal(sent()[0].expected.model,1);
  assert.deepEqual(sent()[0].arguments.changes,[{id:"entry-0",operation:"set_project_unit",
    arguments:{target:"study",values:{display_force:"kN"}}}]);
  assert.equal(screen.getByLabelText("study · Display force").textContent,"N");
  await publish(project({force:"kN"}),2);
  assert.equal(screen.getByLabelText("study · Display force").textContent,"kN");
  assert.equal(input("Project force unit").value,"");
});

it("offers missing length with no assumption and never sends positions",async()=>{
  const row=project({force:"N"});
  const {sent}=await open(row);
  assert.equal(missingProjectUnitKeys(row).length,6);
  assert.ok(screen.getByText(/No project length unit/));
  await press("Set length unit");
  assert.deepEqual(sent(),[]);
  choose("Project length unit","ft");
  await press("Set length unit");
  assert.deepEqual(sent()[0].arguments.changes[0].arguments,{target:"study",values:{display_length:"ft"}});
});

it("shows a legacy C as stored, with a note that a new choice is a catalog symbol",async()=>{
  const row=project({temperature:"C"});
  await open(row);
  assert.equal(screen.getByLabelText("study · Display temperature").textContent,"C");
  assert.ok(screen.getByText(/Stored as C/));
  assert.throws(()=>setProjectUnitIntent(row,"temperature","C"),/catalog/);
  assert.throws(()=>setProjectUnitIntent(row,"length","degC"),/catalog/);
});

it("shows the refusal, retaining the mark, origin and the original value",async()=>{
  const row=project({force:"N"});
  const marked={...row,fields:{display_force:{entered:{value:"N",
    source:{pending:true,origin:{kind:"library",version:"v7"},author:"assistant"}}}}};
  const {sent}=await open(marked,()=>{throw Error("Invalid unit change");});
  choose("Project force unit","lbf");
  await press("Set force unit");
  assert.equal(sent().length,1);
  assert.equal(input("Project force unit").value,"");
  assert.match(screen.getByRole("alert").textContent!,/Invalid unit change/);
  assert.equal(screen.getByLabelText("study · Display force").textContent,"N");
  assert.ok(screen.getByText(/Pending/));
  assert.ok(screen.getByText(/Library.*assistant.*v7/));
});
