import "../../test/dom.js";
import {afterEach, test} from "node:test";
import assert from "node:assert/strict";
import {act, cleanup, fireEvent, render, screen} from "@testing-library/react";
import {openSession} from "../../session.js";
import {service} from "../../test/session.js";
import {CaseLoadPanel} from "./CaseLoadPanel.js";

afterEach(cleanup);
const click = (name:string) => fireEvent.click(screen.getByRole("button",{name}));
const type = (name:string,value:string) => fireEvent.input(screen.getByLabelText(name),{target:{value}});
function choose(name:string, label:string) {
  const field = screen.getByLabelText<HTMLSelectElement>(name);
  const matches = [...field.options].filter(option => option.label === label);
  assert.equal(matches.length,1,name+" "+label);
  field.selectedIndex = matches[0].index;
  fireEvent.change(field);
}

const entered = (value:unknown,pending=false) => ({entered:{value,source:{pending}}});
const group = (id:string,...loads:string[]) => ({id,kind:"case",fields:{loads:entered(loads)}});
const point = (id:string) => ({id,kind:"point_load",fields:{axes:entered("model"),node:entered("n\r1"),
  force_x:entered({value:3,unit:"N"},true)}});
async function open(records:object[], nodes:string[] = ["n\r1"]) {
  const selections:unknown[] = [];
  const writes:unknown[] = [];
  const session = await openSession(async (name,bytes) => {
    if (name==="read_capabilities") return {read_model:service("Read"),
      add:{...service("Add"),operation:{action:"create",record:{default:"point_load"}}},
      correct:{...service("Change"),operation:{action:"modify",default_record:"point_load",records:{point_load:["force_x"]}}}};
    if (name==="read_model") return {revision:4,state:"current",geometry:{revision:4,connections:[],points:nodes.map(id=>({id}))},
      document:{records:[...nodes.map(id=>({kind:"node",id})),...records]}};
    const request = JSON.parse(new TextDecoder().decode(bytes));
    writes.push([name,request.expected,request.arguments]);
    return {};
  },async()=>()=>{});
  render(<CaseLoadPanel session={session} snapshot={session.snapshot()} close={()=>{}} onSelect={key=>selections.push(key)}/>);
  await screen.findByLabelText("Case ID");
  return {selections,writes};
}

const ids = ["a b","a  b","a\tb","a\rb","a\nb","Choose…","\ufeff",'"a\\rb"','"\\ufeff"'];
const labels = ["a b",'"a\\u0020\\u0020b"','"a\\tb"','"a\\rb"','"a\\nb"','"Choose…"','"\\ufeff"',
  JSON.stringify(ids[7]),JSON.stringify(ids[8])];

for (const cases of [true,false]) test("choose an exact "+(cases?"case":"node")+" for a point load",async()=>{
  const groups = (cases ? ids : ["working"]).map(id=>group(id));
  const nodes = cases ? ["tip"] : ids;
  const {writes} = await open(groups,nodes);
  click("Point load");
  const name = cases ? "Load case" : "Target node";
  const options = screen.getByLabelText<HTMLSelectElement>(name).options;
  assert.deepEqual([...options].map(o=>o.label),["Choose…",...labels]);
  choose(cases ? "Target node" : "Load case",cases ? "tip" : "working");
  choose("Action","Force");
  choose("Axes","Model");
  type("X","-1");
  choose("X unit","kN");
  type("Load ID","new");
  await act(async()=>{click("Add point load");});
  assert.match(screen.getByRole("alert").textContent!,new RegExp("Complete "+name));
  assert.deepEqual(writes,[]);
  for (const [index,label] of labels.entries()) {
    choose(name,label);
    const target = "new"+index;
    type("Load ID",target);
    await act(async()=>{click("Add point load");});
    assert.deepEqual(writes[index],["add",{model:4},{target,position:nodes.length+groups.length,case:cases?ids[index]:"working",
      values:{node:cases?"tip":ids[index],axes:"model",force_x:{value:-1,unit:"kN"}}}]);
  }
});

test("case links, inspector and correction preserve shared identities and pending marks",async()=>{
  const {writes,selections} = await open([group("c  1",...ids),group("c 1",ids[3]),...ids.map(point)]);
  click("Select load case c 1");
  click('Select "a\\rb" in "c\\u0020\\u00201"');
  click('Inspect loads in "c\\u0020\\u00201"');
  assert.equal(screen.getAllByText('Node "n\\r1" · Model axes').length,ids.length);
  for (const label of labels) {
    click("Show "+label+" in model");
    click("Edit "+label+" · Force X");
    screen.getByText("Change "+label+" · Force X");
    click("Cancel");
  }
  assert.deepEqual(selections,[{kind:"case",id:"c 1"},{kind:"point_load",id:"a\rb"},...ids.map(id=>({kind:"point_load",id}))]);
  assert.equal(screen.getAllByText("Assistant entry").length,ids.length);
  click('Edit "a\\rb" · Force X');
  screen.getByText('This change updates "a\\rb" in "c\\u0020\\u00201", c 1.');
  type("New value","-2");
  await act(async()=>{click("Apply change");});
  assert.deepEqual(writes,[]);
  choose("New unit","N");
  await act(async()=>{click("Apply change");});
  assert.deepEqual(writes,[["correct",{model:4},{target:"a\rb",values:{force_x:{value:-2,unit:"N"}}}]]);
});

test("a load name cannot impersonate a different load and case or a case action",async()=>{
  const {selections} = await open([group("c","a in b","load case x"),group("b in c","a"),group("x in c"),
    point("a in b"),point("a"),point("load case x")]);
  click("Select a in b in c");
  click('Select "a in b" in c');
  click("Select load case x in c");
  click('Select "load case x" in c');
  assert.deepEqual(selections,[{kind:"point_load",id:"a"},{kind:"point_load",id:"a in b"},
    {kind:"case",id:"x in c"},{kind:"point_load",id:"load case x"}]);
});

test("a load link remains distinct from an empty case or a list of two loads",async()=>{
  const {selections} = await open([group("empty"),group("one","No loads"),group("two","x","y"),group("three","x, y"),
    point("No loads"),point("x"),point("y"),point("x, y")]);
  assert.equal(screen.getByLabelText("Case empty").textContent,"No loads");
  assert.equal(screen.getByLabelText("Case one").textContent,'"No loads"');
  assert.equal(screen.getByLabelText("Case two").textContent,"x, y");
  assert.equal(screen.getByLabelText("Case three").textContent,'"x, y"');
  click('Select "No loads" in one');
  click('Select "x, y" in three');
  assert.deepEqual(selections,[{kind:"point_load",id:"No loads"},{kind:"point_load",id:"x, y"}]);
});

test("sharing and impact distinguish a case containing a comma from two other cases",async()=>{
  await open([group("main","p","q"),group("x, y","p"),group("x","q"),group("y","q"),point("p"),point("q")]);
  click("Inspect loads in main");
  screen.getByText('Also used in "x, y"');
  screen.getByText("Also used in x, y");
  click("Edit p · Force X");
  screen.getByText('This change updates p in main, "x, y".');
  click("Edit q · Force X");
  screen.getByText("This change updates q in main, x, y.");
});
