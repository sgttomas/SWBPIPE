import {act, assert, click, enter, entered, row, screen, test, trial} from "../condition-sets/trial.js";
import {fireEvent} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import wind from "./WindExposureForm.js";

const flat = row("wind_load","flat",{uniform_pressure:entered({value:180,unit:"Pa"},true),elements:entered(["run"])});
const records = [
  row("pipe","run"), row("pipe","branch"),
  row("case","idle",{loads:entered(["first"])}), row("case","working",{loads:entered(["first","flat"])}),
  row("case","storm",{loads:entered(["flat","gust"])}),
  row("wind_load","first",{uniform_pressure:entered({value:35,unit:"Pa"})}), flat,
  row("wind_load","gust",{profile:entered("east",true),shape_factor:entered({value:1.2,unit:"1"})}),
  row("wind_profile","east",{name:entered("Ridge")}),
  row("wind_level","low",{profile:entered("east"),pressure:entered({value:120,unit:"Pa"})}),
  row("wind_profile","west",{name:entered("Ridge")}),
  row("wind_level","high",{profile:entered("west"),elevation:entered({value:30,unit:"ft"}),
    pressure:entered({value:240,unit:"Pa"})}),
];
const change = "Change pressure source";
const apply = "Apply pressure source";
const pressure = "Uniform wind pressure";
const profile = "Wind profile";
const field = (name:string)=>screen.getByLabelText<HTMLInputElement | HTMLSelectElement>(name);
const read = (name:string)=>screen.getByLabelText(name).textContent!;

function expectChange(calls:ReturnType<typeof trial>["calls"],target:string,values:object,remove:string) {
  assert.equal(calls.length,1);
  assert.equal(calls[0].name,"apply_changes");
  assert.deepEqual(calls[0].expected,{model:4});
  assert.deepEqual(calls[0].changes,[{id:"entry-0",operation:"update_load",
    arguments:{target,record:"wind_load",values,remove:[remove]}}]);
}

test("a profile replaces only the selected load's uniform pressure, leaving exposure drafts out",async()=>{
  const {calls}=trial(wind,records,{offered:catalogue});
  enter("Wind load","flat");
  enter("Whole exposed members","branch");
  await click(change);
  assert.equal(read("flat · Uniform pressure"),"180 Pa");
  assert.match(read("flat · Uniform pressure source"),/Pending.*assistant/);
  const affected=screen.getByText(/every case using this load/).textContent!;
  assert.match(affected,/working.*storm/);
  assert.doesNotMatch(affected,/idle/);
  assert.equal(screen.queryByLabelText("Wind pressure source"),null);
  assert.equal(screen.queryByLabelText(pressure),null);
  assert.equal(field(profile).value,"");
  for (const id of ["east","west"]) assert.ok(screen.getByRole("option",{name:new RegExp(id)}));
  await click(apply);
  enter(profile,"east");
  assert.equal(read("low · Pressure"),"120 Pa");
  await click("Cancel pressure change");
  await click(change);
  assert.equal(field(profile).value,"");
  assert.equal(screen.queryByLabelText("low · Pressure"),null);
  enter(profile,"west");
  assert.equal(read("west · Name"),"Ridge");
  assert.equal(read("high · Elevation"),"30 ft");
  assert.equal(read("high · Pressure"),"240 Pa");
  assert.equal(screen.queryByLabelText("low · Pressure"),null);
  assert.equal(calls.length,0);
  await click(apply);
  expectChange(calls,"flat",{profile:"west"},"uniform_pressure");
});

for (const digits of ["-0.10000000000000001","-0"]) test("uniform pressure replaces only the selected profile with "+digits,async()=>{
  const {calls}=trial(wind,records,{offered:catalogue});
  enter("Wind load","gust");
  await click(change);
  assert.equal(read("gust · Profile"),"east");
  assert.match(read("gust · Profile source"),/Pending.*assistant/);
  assert.equal(read("low · Pressure"),"120 Pa");
  assert.equal(screen.queryByLabelText("Wind pressure source"),null);
  assert.equal(screen.queryByLabelText(profile),null);
  assert.equal(field(pressure).value,"");
  assert.equal(field(pressure+" unit").value,"");
  enter(pressure,"500");
  enter(pressure+" unit","Pa");
  await click("Cancel pressure change");
  await click(change);
  assert.equal(field(pressure).value,"");
  assert.equal(field(pressure+" unit").value,"");
  enter(pressure,digits);
  await click(apply);
  enter(pressure,"");
  enter(pressure+" unit","psi");
  await click(apply);
  enter(pressure,"1e999");
  await click(apply);
  assert.match(screen.getByRole("alert").textContent!,/finite/);
  assert.equal(calls.length,0);
  enter(pressure,digits);
  await click(apply);
  expectChange(calls,"gust",{uniform_pressure:{value:Number(digits),unit:"psi"}},"profile");
  assert.ok(calls[0].text.includes('"value":'+digits+','));
});

test("switching loads discards a pressure draft and a revision change stops an in-flight edit",async()=>{
  const {calls,publish}=trial(wind,records,{offered:catalogue});
  enter("Wind load","flat");
  await click(change);
  enter(profile,"west");
  enter("Wind load","first");
  assert.equal(screen.queryByRole("button",{name:apply}),null);
  enter("Wind load","flat");
  await click(change);
  assert.equal(field(profile).value,"");
  enter(profile,"east");
  await act(async()=>{
    fireEvent.click(screen.getByRole("button",{name:apply}));
    publish(records);
  });
  assert.equal(calls.length,0);
  assert.equal(field("Wind load").value,"");
  assert.equal(screen.queryByRole("button",{name:apply}),null);
});

for (const only of [undefined,"profile","uniform_pressure"]) test("pressure change requires both update_load fields, with "+(only ?? "no command"),()=>{
  const offered=new Map(catalogue);
  if (only) offered.set("update_load",{...offered.get("update_load")!,
    operation:{action:"modify",records:{wind_load:[only]}}});
  else offered.delete("update_load");
  trial(wind,records,{offered});
  for (const id of ["flat","gust"]) {
    enter("Wind load",id);
    assert.equal(screen.queryByRole("button",{name:change}),null);
  }
});

test("without a stored profile a uniform load has no alternate pressure source",()=>{
  trial(wind,[row("pipe","run"),flat],{offered:catalogue});
  enter("Wind load","flat");
  assert.equal(read("flat · Uniform pressure"),"180 Pa");
  assert.equal(screen.queryByRole("button",{name:change}),null);
});
