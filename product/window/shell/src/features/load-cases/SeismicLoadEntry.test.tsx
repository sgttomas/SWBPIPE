import {catalogue} from "../entry/catalogue.js";
import {assert,cases,cell,click,enter,field,row,screen,submit,test,trial} from "./trial.js";

const records=[row("pipe","run"),row("valve","gate"),row("node","end"),...cases("idle","working")];
const task="New seismic load";
const status="Seismic solve availability";
const options=(label:string)=>Array.from((screen.getByLabelText(label) as HTMLSelectElement).options,o=>o.value);
function draft() {
  enter("Load task",task);
  enter("Load case","working");
  enter("Load ID","inertia");
  enter("Member 1","gate");
  enter("Axes","model");
}
function quantity(label:string,value:string,unit="m/s^2") {
  enter(label,value);
  enter(label+" unit",unit);
}

test("the seismic task needs the installed seismic alternative",()=>{
  const offered=new Map(catalogue);
  offered.set("create_primitive_load",{...offered.get("create_primitive_load")!,
    operation:{action:"create",record:{default:"point_load",alternatives:["weight_load"]}}});
  trial(records,{offered});
  assert.ok(!options("Load task").includes(task));
});

test("the element list includes components, excludes nonmembers and selects nothing for the person",()=>{
  const kinds=["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint",
    "rigid","olet","instrument","cap","unclassified"];
  trial([...kinds.map(kind=>row(kind,"item-"+kind)),row("support","fixed"),row("line","group"),...cases("work")],
    {selected:{kind:"pipe",id:"item-pipe"}});
  enter("Load task",task);
  assert.deepEqual(options("Member 1"),["",...kinds.map(kind=>"item-"+kind)]);
  for (const key of ["Load ID","Load case","Member 1","Axes","Seismic input"]) assert.equal(field(key).value,"");
  assert.deepEqual(options("Axes"),["","model"]);
  assert.equal(field(status).getAttribute("aria-labelledby"),screen.getByText(status).id);
  assert.match(field(status).textContent!,/prevents solving/);
});

test("partial components, missing axes and repeated members cannot apply an action",async()=>{
  const {sent}=trial(records);
  draft();
  enter("Seismic input","Acceleration");
  enter("Acceleration X","0");
  await submit("Add seismic load");
  enter("Acceleration X unit","m/s^2");
  enter("Acceleration Y unit","m/s^2");
  await submit("Add seismic load");
  enter("Acceleration Y unit","");
  enter("Axes","");
  await submit("Add seismic load");
  enter("Axes","model");
  click("Add member");
  await submit("Add seismic load");
  enter("Member 2","gate");
  await submit("Add seismic load");
  assert.match(screen.getByRole("alert").textContent!,/each member only once/);
  assert.equal(sent.length,0);
  click("Remove last member");
  await submit("Add seismic load");
  assert.deepEqual(sent[0].changes[0].arguments.values,{
    elements:["gate"],axes:"model",acceleration_x:{value:0,unit:"m/s^2"}
  });
});

for (const gravity of [false,true]) test("switching to "+(gravity?"multiples":"acceleration")+" discards abandoned values and units",async()=>{
  const {sent}=trial(records);
  draft();
  click("Add member");
  enter("Member 2","run");
  enter("Seismic input",gravity?"Acceleration":"Gravity multiples");
  if (gravity) quantity("Acceleration Y","12");
  else {
    quantity("g multiple Y","0.9","1");
    quantity("Gravity","10");
  }
  enter("Seismic input",gravity?"Gravity multiples":"Acceleration");
  const prefix=gravity?"g multiple ":"Acceleration ";
  const unit=gravity?"1":"m/s^2";
  for (const axis of ["X","Y","Z"]) {
    assert.equal(field(prefix+axis).value,"");
    assert.deepEqual(options(prefix+axis+" unit"),["",unit]);
    assert.equal(field(prefix+axis+" unit").value,"");
  }
  quantity(prefix+"X","-0.25",unit);
  quantity(prefix+"Z","0",unit);
  if (gravity) {
    assert.equal(field("Gravity").value,"");
    assert.deepEqual(options("Gravity unit"),["","m/s^2"]);
    await submit("Add seismic load");
    enter("Gravity","9.807");
    await submit("Add seismic load");
    enter("Gravity unit","m/s^2");
  } else assert.equal(screen.queryByLabelText("Gravity"),null);
  assert.equal(sent.length,0);
  await submit("Add seismic load");
  assert.equal(sent.length,1);
  assert.equal(sent[0].name,"apply_changes");
  assert.deepEqual(sent[0].expected,{model:4});
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"create_primitive_load",arguments:{
    case:"working",target:"inertia",position:records.length,record:"seismic_load",
    values:{axes:"model",elements:["gate","run"],...(gravity
      ? {g_x:{value:-0.25,unit},g_z:{value:0,unit},gravity:{value:9.807,unit:"m/s^2"}}
      : {acceleration_x:{value:-0.25,unit},acceleration_z:{value:0,unit}})}
  }}]);
});

test("a reopened seismic load keeps earlier results separate and shows omissions until removal",()=>{
  const {publish}=trial([...records,row("seismic_load","quake",{acceleration_z:cell({value:0,unit:"m/s^2"})})]);
  assert.match(field(status).textContent!,/Solve is unavailable.*Earlier results/);
  enter("Load task","Edit load");
  enter("Existing load","quake");
  assert.equal(field("quake · Acceleration Z").textContent,"0 m/s^2");
  for (const key of ["Acceleration X","Acceleration Y","Gravity","G X","G Y","G Z"]) {
    assert.equal(field("quake · "+key).textContent,"Not entered");
  }
  publish(records);
  assert.equal(screen.queryByLabelText(status),null);
});
