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
  for (const key of ["Load case","Wind load ID","Wind pressure source","Axes","Whole exposed members","Existing span identities"]) {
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
  enter("Whole exposed members","second");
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
    enter("Span "+index+" member","second");
    enter("Span "+index+" start fraction (1)",String(start));
    enter("Span "+index+" end fraction (1)",String(end));
  }
  await submit();
  assert.match(screen.getByRole("alert").textContent!,/overlap/);
  enter("Span 2 end fraction (1)","0.4");
  enter("Whole exposed members","second");
  await submit();
  assert.match(screen.getByRole("alert").textContent!,/whole or partial/);
  assert.equal(calls.length,0);
  enter("Whole exposed members","");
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
  enter("Whole exposed members","second, first");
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

test("every IF-02 member is visible and selectable for partial exposure, including bends and valves",async()=>{
  const kinds=["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint","rigid",
    "olet","instrument","cap","unclassified"];
  const members=kinds.map(kind=>"part-"+kind);
  const {calls}=trial(wind,[...kinds.map((kind,i)=>row(kind,members[i])),row("support","fixed"),
    row("case","working"),row("node","joint")],{offered:catalogue,selected:{kind:"bend",id:"part-bend"}});
  await draft();
  assert.equal(field("study · Up").textContent,"+Z");
  assert.equal(field("Available members").textContent,members.join(", "));
  enter("Wind pressure source","Uniform pressure");
  amount("Uniform wind pressure","210","Pa");
  enter("Whole exposed members","part-valve");
  await click("Add exposure span");
  assert.deepEqual(options("Span 1 member"),["",...members]);
  assert.equal(field("Span 1 member").value,"");
  enter("Span 1 id","arc");
  enter("Span 1 member","part-bend");
  enter("Span 1 start fraction (1)","0.15");
  enter("Span 1 end fraction (1)","0.8");
  await submit();
  const [span,load]=calls[0].changes;
  assert.deepEqual(span.arguments.values,{element:"part-bend",start_fraction:{value:0.15,unit:"1"},end_fraction:{value:0.8,unit:"1"}});
  assert.deepEqual(load.arguments.values,{elements:["part-valve"],spans:["arc"],uniform_pressure:{value:210,unit:"Pa"},
    shape_factor:{value:1.1,unit:"1"},axes:"model",direction_x:{value:-1,unit:"1"},
    direction_y:{value:0,unit:"1"},direction_z:{value:0,unit:"1"}});
});

test("stored pressure and speed are alternatives and missing heights and up are named in place",async()=>{
  const {calls,publish}=trial(wind,[...records,...profiles,
    row("wind_level","ridge",{profile:entered("valley"),speed:entered({value:22,unit:"m/s"})})],
    {offered:catalogue,project:row("project","site")});
  await draft();
  enter("Wind pressure source","Existing profile");
  enter("Wind profile","valley");
  for (const label of ["site · Up","valley · Datum elevation","valley · Reference density","valley · Drag coefficient",
    "valley-low · Elevation","valley-low · Speed","ridge · Elevation","ridge · Pressure"]) {
    assert.equal(field(label).textContent,"Not entered",label);
  }
  assert.equal(field("valley-low · Pressure").textContent,"175 Pa");
  assert.equal(field("ridge · Speed").textContent,"22 m/s");
  assert.equal(field("ridge · Profile").textContent,"valley");
  enter("Whole exposed members","first");
  await submit();
  const values=calls[0].changes[0].arguments.values as Record<string,unknown>;
  assert.equal(values.profile,"valley");
  for (const key of ["uniform_pressure","up","speed","pressure","elevation"]) assert.ok(!(key in values));
  publish(records);
  await click("New wind load");
  assert.equal(field("Wind pressure source").value,"");
  assert.equal(screen.queryByLabelText("Wind profile"),null);
  assert.equal(screen.queryByLabelText("ridge · Speed"),null);
});

for (const kind of ["wind_span","wind_profile","wind_level"]) test(kind+" alone already prevents solving",async()=>{
  trial(wind,[...records,row(kind,"unused")],{offered:catalogue});
  const notice=field("Wind solve availability");
  assert.match(notice.textContent!,/Solve is unavailable/);
  await click("New wind load");
  assert.match(field("Wind solve availability").textContent!,/Solve is unavailable/);
});

test("span, deletion and exposure controls follow the installed commands",async()=>{
  const offered=new Map(catalogue);
  for (const name of ["create_wind_span","delete_wind_span","update_load"]) offered.delete(name);
  offered.set("create_primitive_load",{...offered.get("create_primitive_load")!,operation:{
    action:"create",record:{default:"wind_load"}
  }});
  trial(wind,[...records,row("wind_span","unused"),row("wind_load","gust")],{offered});
  enter("Wind load","gust");
  assert.equal(field("gust · Elements").textContent,"Not entered");
  for (const name of ["Add exposure span","Remove unused span unused","Apply wind exposure"]) {
    assert.equal(screen.queryByRole("button",{name}),null);
  }
  await click("New wind load");
  assert.equal(screen.queryByRole("button",{name:"Add exposure span"}),null);
  assert.ok(screen.getByRole("button",{name:"Create wind load"}));
});
