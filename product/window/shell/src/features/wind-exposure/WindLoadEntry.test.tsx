import {assert, click, enter, entered, row, screen, test, trial} from "../condition-sets/trial.js";
import {catalogue} from "../entry/catalogue.js";
import wind from "./WindExposureForm.js";

const records = [row("pipe","first"), row("pipe","second"), row("case","idle"), row("case","working")];
const profiles = [
  row("wind_profile","coast",{datum_elevation:entered({value:10,unit:"ft"})}),
  row("wind_level","coast-low",{profile:entered("coast"),elevation:entered({value:15,unit:"ft"}),
    pressure:entered({value:220,unit:"Pa"})}),
  row("wind_profile","valley"),
  row("wind_level","valley-low",{profile:entered("valley"),pressure:entered({value:175,unit:"Pa"})}),
];
const field = (name:string)=>screen.getByLabelText(name) as HTMLInputElement;
const options = (name:string)=>Array.from((screen.getByLabelText(name) as HTMLSelectElement).options,o=>o.value);
const submit = ()=>click("Create wind load");
function amount(label:string, value:string, unit="1") {
  enter(label,value);
  enter(label+" unit",unit);
}
async function draft() {
  await click("New wind load");
  enter("Load case","working");
  enter("Wind load ID","gust");
  amount("Shape factor","1.1");
  enter("Axes","model");
  amount("Wind direction X","-1");
  amount("Wind direction Y","0");
  amount("Wind direction Z","0");
}

test("a new wind load starts with no case, pressure, direction, exposure or assumed units",async()=>{
  const {calls}=trial(wind,records,{offered:catalogue,selected:{kind:"pipe",id:"first"}});
  await click("New wind load");
  assert.deepEqual(options("Wind pressure source"),["","Uniform pressure"]);
  assert.deepEqual(options("Axes"),["","model"]);
  for (const key of ["Load case","Wind load ID","Wind pressure source","Axes","Whole exposed pipes","Existing span identities"]) {
    assert.equal(field(key).value,"");
  }
  for (const key of ["Shape factor","Wind direction X","Wind direction Y","Wind direction Z"]) {
    assert.equal(field(key).value,"");
    assert.deepEqual(options(key+" unit"),["","1"]);
    assert.equal(field(key+" unit").value,"");
  }
  enter("Wind pressure source","Uniform pressure");
  amount("Uniform wind pressure","0.21","psi");
  await click("Cancel new wind load");
  await click("New wind load");
  assert.equal(field("Wind pressure source").value,"");
  assert.equal(screen.queryByLabelText("Uniform wind pressure"),null);
  assert.equal(calls.length,0);
});

test("creation requires an installed wind action and leaves the exposure editor available",()=>{
  const offered=new Map(catalogue);
  offered.set("create_primitive_load",{...offered.get("create_primitive_load")!,operation:{
    action:"create",record:{default:"point_load",alternatives:["seismic_load"]}
  }});
  trial(wind,[...records,row("wind_load","earlier")],{offered});
  assert.equal(screen.queryByRole("button",{name:"New wind load"}),null);
  enter("Wind load","earlier");
  assert.equal(field("earlier · Uniform pressure").textContent,"Not entered");
  assert.equal(field("earlier · Profile").textContent,"Not entered");
  assert.match(field("Wind solve availability").textContent!,/Solve is unavailable/);
});

test("missing units, pressure, direction or exposure never send half of a wind action",async()=>{
  const {calls}=trial(wind,records,{offered:catalogue});
  await draft();
  await submit();
  enter("Wind pressure source","Uniform pressure");
  await submit();
  enter("Uniform wind pressure","1200");
  await submit();
  enter("Uniform wind pressure unit","Pa");
  await submit();
  assert.match(screen.getByRole("alert").textContent!,/whole members or partial spans/);
  enter("Whole exposed pipes","second");
  enter("Wind direction Z","");
  await submit();
  enter("Wind direction Z","0");
  enter("Shape factor unit","");
  await submit();
  assert.equal(calls.length,0);
});

test("partial exposure alone commits its ordered spans and the linked action in one batch",async()=>{
  const {calls}=trial(wind,records,{offered:catalogue});
  await draft();
  enter("Wind pressure source","Uniform pressure");
  amount("Uniform wind pressure","1.45","kPa");
  for (const [index,start,end] of [[1,"0.4","0.9"],[2,"0.2","0.6"]]) {
    await click("Add exposure span");
    enter("Span "+index+" id","span-"+index);
    enter("Span "+index+" pipe","second");
    enter("Span "+index+" start fraction (1)",String(start));
    enter("Span "+index+" end fraction (1)",String(end));
  }
  await submit();
  assert.match(screen.getByRole("alert").textContent!,/overlap/);
  enter("Span 2 end fraction (1)","0.4");
  enter("Whole exposed pipes","second");
  await submit();
  assert.match(screen.getByRole("alert").textContent!,/whole-pipe or partial/);
  assert.equal(calls.length,0);
  enter("Whole exposed pipes","");
  await submit();
  assert.equal(calls.length,1);
  assert.equal(calls[0].name,"apply_changes");
  assert.deepEqual(calls[0].expected,{model:4});
  assert.deepEqual(calls[0].changes.map(change=>change.operation),["create_wind_span","create_wind_span","create_primitive_load"]);
  assert.deepEqual(calls[0].changes[2].arguments,{case:"working",position:6,target:"gust",record:"wind_load",
    values:{spans:["span-1","span-2"],axes:"model",shape_factor:{value:1.1,unit:"1"},
      uniform_pressure:{value:1.45,unit:"kPa"},direction_x:{value:-1,unit:"1"},
      direction_y:{value:0,unit:"1"},direction_z:{value:0,unit:"1"}}});
});

for (const useProfile of [true,false]) test("only the chosen pressure source survives a switch to "+
    (useProfile?"a named profile":"a uniform pressure"),async()=>{
  const {calls}=trial(wind,[...records,...profiles],{offered:catalogue});
  await draft();
  enter("Whole exposed pipes","second, first");
  enter("Wind pressure source","Uniform pressure");
  amount("Uniform wind pressure","5","psi");
  enter("Wind pressure source","Existing profile");
  assert.equal(field("Wind profile").value,"");
  await submit();
  assert.equal(calls.length,0);
  enter("Wind profile","coast");
  assert.equal(field("coast-low · Pressure").textContent,"220 Pa");
  assert.equal(screen.queryByLabelText("valley-low · Pressure"),null);
  if (!useProfile) {
    enter("Wind pressure source","Uniform pressure");
    assert.equal(screen.queryByLabelText("coast-low · Pressure"),null);
    assert.equal(field("Uniform wind pressure").value,"");
    assert.equal(field("Uniform wind pressure unit").value,"");
    amount("Uniform wind pressure","0.25","psi");
  }
  await submit();
  assert.equal(calls.length,1);
  assert.equal(calls[0].changes.length,1);
  assert.deepEqual(calls[0].changes[0].arguments.values,{elements:["second","first"],axes:"model",
    shape_factor:{value:1.1,unit:"1"},direction_x:{value:-1,unit:"1"},direction_y:{value:0,unit:"1"},
    direction_z:{value:0,unit:"1"},...(useProfile ? {profile:"coast"} : {uniform_pressure:{value:0.25,unit:"psi"}})});
});
