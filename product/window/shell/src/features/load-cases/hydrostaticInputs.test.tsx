import {assert,cases,cell,click,enter,field,row,screen,submit,test,trial} from "./trial.js";
import type {TableRow} from "@swbpipe/tables";

const values = {
  temperature:cell({value:14,unit:"degC"}),pressure:cell({value:620,unit:"kPa"}),
  contents_name:cell("Brine"),contents_density:cell({value:1045,unit:"kg/m^3"})
};
const assigned = [
  ...cases("standby","spare"),row("pipe","inlet"),row("pipe","outlet"),
  row("operating_values","other",{condition:cell("cold"),element:cell("inlet"),...values}),
  row("operating_values","partial",{condition:cell("warm"),element:cell("outlet"),contents_name:cell("Oil")}),
  row("operating_values","selected",{condition:cell("cold"),element:cell("outlet"),...values})
];
const options = (label:string)=>Array.from((field(label) as unknown as HTMLSelectElement).options,o=>o.value);

function open(fields:TableRow["fields"],records=assigned) {
  const {sent}=trial([...records,row("test_values","proof",{case:cell("spare"),element:cell("outlet"),...fields})]);
  enter("Load task","Edit case");
  enter("Existing case","spare");
  click("Test input proof");
  return sent;
}

for (const [name,link,remove] of [
  ["Reuse temperature","reuse_temperature",["temperature"]],
  ["Reuse gauge pressure","reuse_pressure",["pressure"]],
  ["Reuse contents","reuse_contents",["contents_name","contents_density"]]
] as const) test(name+" changes only that quantity in one operation",async()=>{
  const sent=open(values);
  enter("Test field",name);
  assert.deepEqual(options("Operating assignment"),["","selected"]);
  assert.equal(field("Operating assignment").value,"");
  await submit("Change test value");
  assert.equal(sent.length,0);
  enter("Operating assignment","selected");
  await submit("Change test value");
  assert.deepEqual(sent.map(call=>call.changes),[[{id:"entry-0",operation:"set_field",arguments:{
    target:"proof",record:"test_values",values:{[link]:"selected"},remove
  }}]]);
});

test("switching the quantity drops the old source and removes only present fields",async()=>{
  const sent=open({contents_name:cell("Oil")});
  enter("Test field","Reuse gauge pressure");
  enter("Operating assignment","selected");
  enter("Test field","Reuse contents");
  assert.equal(field("Operating assignment").value,"");
  assert.ok(screen.getByText("selected · cold · Brine · 1045 kg/m^3"));
  enter("Operating assignment","selected");
  await submit("Change test value");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"proof",record:"test_values",values:{reuse_contents:"selected"},remove:["contents_name"]});
});

test("independent contents replace reuse only after both a name and a density with unit",async()=>{
  const sent=open({reuse_contents:cell("selected")});
  assert.ok(!options("Test field").includes("contents_name"));
  enter("Test field","Contents and density");
  enter("New test contents","Glycol");
  enter("New test density","0.038");
  await submit("Change test value");
  assert.equal(sent.length,0);
  enter("New test density unit","lb/in^3");
  await submit("Change test value");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"proof",record:"test_values",remove:["reuse_contents"],
    values:{contents_name:"Glycol",contents_density:{value:0.038,unit:"lb/in^3"}}});
});

test("separate gauge pressure replaces only its reuse link",async()=>{
  const sent=open({reuse_pressure:cell("selected"),reuse_temperature:cell("selected")});
  enter("Test field","pressure");
  enter("New gauge pressure","175.125");
  enter("New gauge pressure unit","psi");
  await submit("Change test value");
  assert.deepEqual(sent[0].changes[0].arguments,{target:"proof",record:"test_values",remove:["reuse_pressure"],
    values:{pressure:{value:175.125,unit:"psi"}}});
});

test("no operating input means no reuse choice",()=>{
  open({},assigned.slice(0,4));
  assert.ok(!options("Test field").some(name=>name.startsWith("Reuse")));
});

test("a new input never sends conflicting contents or carries a source to a different pipe",async()=>{
  const {sent}=trial(assigned);
  enter("Load task","Edit case");
  enter("Existing case","spare");
  click("Add test input");
  enter("Test input 1 ID","proof");
  enter("Test input 1 pipe","outlet");
  assert.deepEqual(options("Test input 1 reuse contents"),["","selected"]);
  enter("Test input 1 reuse contents","selected");
  enter("Test input 1 contents","Glycol");
  await submit("Apply test inputs");
  assert.equal(sent.length,0);
  assert.match(screen.getByRole("alert").textContent!,/separate contents/);
  enter("Test input 1 pipe","inlet");
  assert.equal(field("Test input 1 reuse contents").value,"");
  assert.deepEqual(options("Test input 1 reuse contents"),["","other"]);
});

test("a copied link to unfinished contents remains visible and can be cleared",()=>{
  trial([...assigned.slice(0,6),row("test_values","old",{
    case:cell("standby"),element:cell("outlet"),reuse_contents:cell("partial")
  })]);
  enter("Load task","Edit case");
  enter("Existing case","spare");
  enter("Copy test inputs from case","standby");
  click("Replace this draft's test inputs with the copy");
  assert.equal(field("Test input 1 reuse contents").value,"partial");
  enter("Test input 1 reuse contents","");
  assert.ok(!screen.queryByLabelText("Test input 1 reuse contents"));
});

test("two absent pipe references in unfinished records cannot establish reuse",async()=>{
  const {sent}=trial([...assigned.slice(0,4),row("condition","cold",{name:cell("Cold")}),
    row("operating_values","orphan",{condition:cell("cold"),...values}),
    row("test_values","unfinished",{case:cell("spare"),pressure:values.pressure})]);
  enter("Load task","Edit case");
  enter("Existing case","spare");
  click("Add test input");
  assert.equal(field("Test input 1 pipe").value,"");
  assert.ok(!screen.queryByLabelText("Test input 1 reuse temperature"));
  click("Test input unfinished");
  assert.ok(!options("Test field").some(name=>name.startsWith("Reuse")));
  await submit("Apply test inputs");
  assert.equal(sent.length,0);
});

test("creation distinguishes repeated condition names, clears all links on retarget and sends assignment IDs",async()=>{
  const records=[...assigned.slice(0,4),
    row("condition","cold",{name:cell("Run")}),row("condition","hot",{name:cell("Run")}),
    row("operating_values","in",{element:cell("inlet"),condition:cell("cold"),...values}),
    row("operating_values","out",{element:cell("outlet"),condition:cell("cold"),...values}),
    row("operating_values","second",{element:cell("outlet"),condition:cell("hot"),
      temperature:cell({value:257,unit:"degF"}),pressure:cell({value:150,unit:"psi"}),
      contents_name:cell("Oil"),contents_density:cell({value:0.031,unit:"lb/in^3"})})];
  const {sent}=trial(records);
  enter("Load task","Edit case");
  enter("Existing case","spare");
  click("Add test input");
  enter("Test input 1 ID","trial");
  enter("Test input 1 pipe","outlet");
  const labels=["Test input 1 reuse temperature","Test input 1 reuse gauge pressure","Test input 1 reuse contents"];
  const choices=(label:string)=>Array.from((field(label) as unknown as HTMLSelectElement).options,
    option=>[option.value,option.text]);
  for (const [i,label] of labels.entries()) {
    assert.equal(field(label).value,"");
    assert.deepEqual(choices(label),[["","Not provided"],
      ["out","out · cold · "+["14 degC","620 kPa","Brine · 1045 kg/m^3"][i]],
      ["second","second · hot · "+["257 degF","150 psi","Oil · 0.031 lb/in^3"][i]]]);
    enter(label,"second");
  }
  enter("Test input 1 pipe","inlet");
  for (const label of labels) {
    assert.equal(field(label).value,"");
    assert.deepEqual(options(label),["","in"]);
  }
  await submit("Apply test inputs");
  assert.equal(sent.length,0);
  enter("Test input 1 pipe","outlet");
  for (const label of labels) assert.equal(field(label).value,"");
  enter(labels[1],"second");
  assert.equal(sent.length,0);
  await submit("Apply test inputs");
  assert.deepEqual(sent.map(call=>call.changes),[[{id:"entry-0",operation:"assign_test_values",arguments:{
    target:"trial",position:records.length,values:{case:"spare",element:"outlet",reuse_pressure:"second"}
  }}]]);
});
