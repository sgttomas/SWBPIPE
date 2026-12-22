import {it,assert,choose,input,open,press,project,screen} from "./trial.js";
import {SI_PROJECT_UNITS} from "./projectUnitSelection.js";

it("in with N reports unavailable compositions and never sends them as a unit choice",async()=>{
  const {sent}=await open(project(SI_PROJECT_UNITS));
  choose("Unit preset","si");
  choose("Length unit","in");
  assert.equal(screen.getAllByText(/N\/in .*unavailable/).length,2);
  assert.equal(input("Moment unit").value,"N*m");
  await press("Apply unit preset");
  const changes=sent()[0].arguments.changes;
  assert.equal(changes.length,1);
  assert.deepEqual(changes[0].arguments,{target:"study",values:{display_length:"in"}});
});

it("mm with N shows N/mm while keeping the explicitly chosen moment",async()=>{
  const {sent}=await open(project({}));
  choose("Unit preset","si");
  choose("Length unit","mm");
  assert.equal(screen.getAllByText(/N\/mm/).length,2);
  assert.equal(input("Moment unit").value,"N*m");
  choose("Moment unit","lbf*ft");
  await press("Apply unit preset");
  assert.deepEqual(sent()[0].arguments.changes[2].arguments.values,{display_moment:"lbf*ft"});
});

it("a replaced project never keeps a draft preset or inherited choice",async()=>{
  const {sent,publish}=await open(project(SI_PROJECT_UNITS));
  choose("Unit preset","si");
  choose("Force unit","kN");
  await publish(project({angle:"rad"}),2);
  assert.equal(screen.queryByTestId("project-units-composed"),null);
  assert.equal(input("Unit preset").value,"");
  assert.equal(input("Project force unit").value,"");
  assert.deepEqual(sent(),[]);
});
