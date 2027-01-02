import {act, assert, click, enter, entered, row, screen, test, trial} from "../condition-sets/trial.js";
import {catalogue} from "../entry/catalogue.js";
import wind from "./WindExposureForm.js";

const a="High 1", b="High  1", escaped=String.raw`"High\u0020\u00201"`;
const roof=row("wind_level","roof",{profile:entered(b),pressure:entered({value:0.37,unit:"kPa"},true),
  elevation:entered({value:45,unit:"ft"})});
const records=[row("wind_profile",a),row("wind_profile",b),row("wind_profile",escaped),
  row("wind_profile","\ufeff"),roof,row("wind_load","gust",{profile:entered(b)}),
  row("wind_load","breeze",{profile:entered(a)})];
const control=(name:string)=>screen.getByLabelText(name) as HTMLSelectElement;
const task=(name:string)=>enter("Wind input task",name);
const labels=(name:string)=>Array.from(control(name).options,o=>o.label);
const quantity=(name:string,value:string,unit:string)=>{enter(name,value);enter(name+" unit",unit);};

test("a profile starts empty and does not invent density or a drag coefficient",async()=>{
  const {calls}=trial(wind,[],{offered:catalogue});
  assert.equal(control("Wind input task").value,"");
  assert.ok(!labels("Wind input task").includes("New level"));
  task("New profile");
  for (const field of ["Datum elevation","Reference density","Drag coefficient"]) {
    assert.equal(control(field).value,"");
    assert.equal(control(field+" unit").value,"");
  }
  enter("Wind profile ID","\ufeff");
  enter("Datum elevation","-3.25");
  await click("Create wind profile");
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Datum elevation unit/);
  enter("Datum elevation","");
  enter("Datum elevation unit","m");
  await click("Create wind profile");
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Datum elevation is required/);
  enter("Datum elevation","-3.25");
  await click("Create wind profile");
  assert.deepEqual(calls[0].changes,[{id:"entry-0",operation:"create_wind_input",arguments:{
    record:"wind_profile",target:"\ufeff",position:0,values:{datum_elevation:{value:-3.25,unit:"m"}}
  }}]);
});

test("a level needs an explicit profile, elevation and wind data with units",async()=>{
  const {calls}=trial(wind,records,{offered:catalogue});
  task("New level");
  assert.deepEqual(labels("Profile for level"),["Choose…",a,escaped,JSON.stringify(escaped),String.raw`"\ufeff"`]);
  enter("Wind level ID","row");
  quantity("Level elevation","23","ft");
  assert.equal(control("Profile for level").value,"");
  enter("Profile for level",b);
  await click("Create wind level");
  assert.equal(calls.length,0);
  enter("Wind surface pressure","0.37");
  await click("Create wind level");
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/Wind surface pressure unit/);
  enter("Wind surface pressure unit","kPa");
  control("Profile for level").value=a;
  await click("Create wind level");
  assert.equal(calls.length,0);
  assert.match(screen.getByRole("alert").textContent!,/profile/);
  enter("Profile for level",b);
  await click("Create wind level");
  assert.deepEqual(calls[0].changes,[{id:"entry-0",operation:"create_wind_input",arguments:{
    record:"wind_level",target:"row",position:records.length,values:{
      profile:b,elevation:{value:23,unit:"ft"},pressure:{value:0.37,unit:"kPa"}
    }
  }}]);
});

test("speed stays a velocity and changing tasks drops the old draft",async()=>{
  const {calls}=trial(wind,records,{offered:catalogue});
  task("New level");enter("Profile for level",a);quantity("Wind surface pressure","1","bar");
  task("New profile");task("New level");
  assert.equal(control("Wind surface pressure").value,"");
  assert.equal(control("Profile for level").value,"");
  enter("Wind level ID","near");enter("Profile for level","\ufeff");
  quantity("Level elevation","-0","in");quantity("Wind speed","42","m/s");
  await click("Create wind level");
  const values=calls[0].changes[0].arguments.values;
  assert.deepEqual(values,{profile:"\ufeff",elevation:{value:-0,unit:"in"},speed:{value:42,unit:"m/s"}});
});

test("the selected profile shows only its own levels and linked loads",()=>{
  trial(wind,records,{offered:catalogue});task("Stored profile");
  enter("Stored profile",b);
  assert.equal(control("Wind level roof · Pressure").textContent,"0.37 kPa");
  assert.match(control("Wind level roof · Pressure source").textContent!,/Pending/);
  assert.ok(screen.getByText("Referenced by wind loads · gust"));
  enter("Stored profile",a);
  assert.ok(!screen.queryByLabelText("Wind level roof · Pressure"));
  assert.ok(screen.getByText("Referenced by wind loads · breeze"));
});

test("uninstalled wind inputs offer no authoring controls",()=>{
  trial(wind,records);
  assert.ok(!labels("Wind input task").includes("New level"));
  assert.ok(!labels("Wind input task").includes("New profile"));
  task("Stored level");enter("Stored level","roof");
  assert.ok(!screen.queryByLabelText("Wind field to change"));
  assert.ok(!screen.queryByRole("button",{name:"Remove wind level roof"}));
});

test("changing one level preserves the other fields and a new selection drops the draft",async()=>{
  const sibling=row("wind_level","base",{profile:entered(a),elevation:entered({value:1,unit:"m"})});
  const {calls}=trial(wind,[...records,sibling],{offered:catalogue});
  task("Stored level");enter("Stored level","roof");
  enter("Wind field to change","Wind surface pressure");
  quantity("New wind surface pressure","3.2","psi");
  enter("Stored level","base");
  assert.equal(control("Wind field to change").value,"");
  assert.ok(!screen.queryByLabelText("New wind surface pressure"));
  enter("Stored level","roof");enter("Wind field to change","Wind surface pressure");
  assert.equal(control("New wind surface pressure unit").value,"");
  quantity("New wind surface pressure","-0.125","psi");
  await click("Change wind input");
  assert.deepEqual(calls[0].changes,[{id:"entry-0",operation:"edit_wind_input",arguments:{
    record:"wind_level",target:"roof",values:{pressure:{value:-0.125,unit:"psi"}}
  }}]);
  await click("Clear wind surface pressure");
  assert.deepEqual(calls[1].changes[0].arguments,{record:"wind_level",target:"roof",values:{},remove:["pressure"]});
  enter("Wind field to change","Profile for level");
  assert.equal(control("Replacement profile").value,"");
  enter("Replacement profile",escaped);
  await click("Change wind input");
  assert.deepEqual(calls[2].changes[0].arguments,{record:"wind_level",target:"roof",values:{profile:escaped}});
  await click("Remove wind level roof");
  assert.deepEqual(calls[3].changes,[{id:"entry-0",operation:"delete_wind_input",arguments:{
    record:"wind_level",target:"roof"
  }}]);
});

test("density keeps its original units and removal uses the chosen profile ID",async()=>{
  const {calls}=trial(wind,records,{offered:catalogue});
  task("Stored profile");enter("Stored profile",b);
  enter("Wind field to change","Reference density");
  quantity("New reference density","0.000041","lb/in^3");
  await click("Change wind input");
  assert.deepEqual(calls[0].changes[0].arguments,{record:"wind_profile",target:b,values:{
    reference_density:{value:0.000041,unit:"lb/in^3"}
  }});
  assert.ok(screen.getByText(/Reassign or remove linked/));
  await click("Remove wind profile "+escaped);
  assert.deepEqual(calls[1].changes[0].arguments,{record:"wind_profile",target:b});
});

for (const [field,unit] of [
  ["Datum elevation","m"],["Datum elevation",""],["Level elevation","m"],
  ["Wind surface pressure","kPa"],["Wind surface pressure",""]
]) {
  test("spaces need a value for "+field+" with "+(unit || "no unit"),async()=>{
    const {calls}=trial(wind,records,{offered:catalogue});
    const profile=field==="Datum elevation";
    task(profile ? "New profile" : "New level");
    enter(profile ? "Wind profile ID" : "Wind level ID","ws");
    if (!profile) {
      enter("Profile for level",b);
      quantity("Level elevation","2","m");
      quantity("Wind speed","10","m/s");
    }
    quantity(field,"   ",unit);
    await click(profile ? "Create wind profile" : "Create wind level");
    assert.equal(calls.length,0);
    assert.equal(screen.getByRole("alert").textContent,"Error: "+field+" is required.");
  });
}

for (const [stored,id,field,label,unit] of [
  ["Stored level","roof","Wind surface pressure","New wind surface pressure","psi"],
  ["Stored profile",b,"Datum elevation","New datum elevation","m"]
]) {
  test("changing "+field+" names the visible value when only spaces were entered",async()=>{
    const {calls}=trial(wind,records,{offered:catalogue});
    task(stored);enter(stored,id);enter("Wind field to change",field);
    quantity(label,"   ",unit);
    await click("Change wind input");
    assert.equal(calls.length,0);
    assert.equal(screen.getByRole("alert").textContent,"Error: "+label+" is required.");
  });

  test("changing "+field+" names its unit even when submitted directly",async()=>{
    const {calls}=trial(wind,records,{offered:catalogue});
    task(stored);enter(stored,id);enter("Wind field to change",field);
    enter(label,"9007199254740993");
    const select=control(label+" unit");
    assert.ok(select.validity.valueMissing);
    await act(async()=>{select.form!.dispatchEvent(new window.Event("submit",{bubbles:true,cancelable:true}));});
    assert.equal(calls.length,0);
    assert.equal(screen.getByRole("alert").textContent,"Error: "+label+" unit is required.");
    enter(label+" unit",unit);
    await click("Change wind input");
    assert.equal(calls.length,1);
    assert.equal(calls[0].changes[0].arguments.target,id);
    assert.match(calls[0].text,/"value":9007199254740993\b/);
  });
}

test("a profile with every optional quantity left blank sends no values",async()=>{
  const {calls}=trial(wind,records,{offered:catalogue});
  task("New profile");enter("Wind profile ID","West  1");
  await click("Create wind profile");
  assert.deepEqual(calls[0].changes[0].arguments,{record:"wind_profile",target:"West  1",position:records.length,values:{}});
});
