import {assert,cases,click,enter,field,row,screen,submit,test,trial} from "./trial.js";
import {thermalTargets} from "./ThermalTargets.js";

const records=[row("pipe","inlet"),row("pipe","outlet"),row("support","fixed"),...cases("standby","spare")];
const options=(label:string)=>Array.from((screen.getByLabelText(label) as HTMLSelectElement).options,o=>o.value);

function draft() {
  const controls=trial(records,{selected:{kind:"pipe",id:"inlet"}});
  enter("Load kind","thermal");
  enter("Load case","spare");
  enter("Load ID","shift");
  return controls;
}

test("thermal targets are explicit, distinct and stored in entry order on a single signed interval",async()=>{
  const {sent,publish}=draft();
  for (const name of ["Target pipe","Magnitude","Magnitude unit"]) assert.equal(field(name).value,"");
  assert.deepEqual(options("Target pipe"),["","inlet","outlet"]);
  enter("Target pipe","outlet");
  click("Add target pipe");
  assert.deepEqual(options("Target pipe 2"),["","inlet"]);
  assert.equal(field("Target pipe 2").value,"");
  enter("Magnitude","-36");
  enter("Magnitude unit","degF");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Target pipe 2","inlet");
  assert.deepEqual(options("Target pipe"),["","outlet"]);
  await submit("Add load");
  assert.equal(sent.length,1);
  assert.deepEqual(sent[0].changes,[{id:"entry-0",operation:"create_primitive_load",arguments:{
    case:"spare",target:"shift",record:"temperature_load",position:records.length,
    values:{elements:["outlet","inlet"],interval:{value:-36,unit:"degF"}}
  }}]);
  publish();
  enter("Load kind","thermal");
  assert.equal(field("Target pipe").value,"");
  assert.equal(screen.queryByLabelText("Target pipe 2"),null);
});

test("removing a thermal target releases its choice and switching load kinds discards the entire draft interval",async()=>{
  const {sent}=draft();
  enter("Target pipe","outlet");
  click("Add target pipe");
  enter("Target pipe 2","inlet");
  enter("Magnitude","20");
  enter("Magnitude unit","K");
  click("Remove last target pipe");
  assert.deepEqual(options("Target pipe"),["","inlet","outlet"]);
  assert.equal(field("Target pipe").value,"outlet");
  click("Add target pipe");
  assert.equal(field("Target pipe 2").value,"");
  enter("Target pipe 2","inlet");
  enter("Load kind","distributed_force");
  assert.equal(screen.queryByLabelText("Target pipe 2"),null);
  assert.equal(field("Target pipe").value,"");
  enter("Load kind","thermal");
  assert.equal(screen.queryByLabelText("Target pipe 2"),null);
  for (const name of ["Target pipe","Magnitude","Magnitude unit"]) assert.equal(field(name).value,"");
  enter("Target pipe","inlet");
  enter("Magnitude","30");
  await submit("Add load");
  assert.equal(sent.length,0);
  enter("Magnitude unit","K");
  await submit("Add load");
  assert.deepEqual(sent[0].changes[0].arguments.values,{elements:["inlet"],interval:{value:30,unit:"K"}});
});

test("a missing or repeated thermal target cannot be encoded even without the selectors",()=>{
  const data=new window.FormData();
  assert.throws(()=>thermalTargets(data),/each thermal target/);
  data.append("target","outlet");
  data.append("target","");
  assert.throws(()=>thermalTargets(data),/each thermal target/);
  data.set("target","inlet");
  data.append("target","inlet");
  assert.throws(()=>thermalTargets(data),/only once/);
});

test("changing an earlier target preserves later choices and releases only the old pipe",async()=>{
  const {sent}=trial([...records,row("pipe","branch")]);
  enter("Load kind","thermal");
  enter("Load case","spare");
  enter("Load ID","other");
  enter("Target pipe","outlet");
  click("Add target pipe");
  enter("Target pipe 2","inlet");
  enter("Target pipe","branch");
  assert.equal(field("Target pipe 2").value,"inlet");
  click("Add target pipe");
  assert.deepEqual(options("Target pipe 3"),["","outlet"]);
  assert.equal(field("Target pipe 3").value,"");
  enter("Target pipe 3","outlet");
  assert.equal(screen.queryByRole("button",{name:"Add target pipe"}),null);
  enter("Magnitude","0");
  enter("Magnitude unit","degC");
  await submit("Add load");
  assert.deepEqual(sent[0].changes[0].arguments.values,{
    elements:["branch","inlet","outlet"],interval:{value:0,unit:"degC"}
  });
});
