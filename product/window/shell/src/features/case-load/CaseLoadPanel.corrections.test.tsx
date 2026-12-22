import "../../test/dom.js";
import { afterEach, test } from "node:test";
import assert from "node:assert/strict";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { openSession } from "../../session.js";
import { outcome, service } from "../../test/session.js";
import { Window } from "../../Window.js";
import solve from "../solve/SolvePanel.js";
import panel from "./CaseLoadPanel.js";

afterEach(cleanup);
const click = (name:string) => fireEvent.click(screen.getByRole("button",{name}));
const control = (name:string) => screen.getByLabelText(name) as HTMLInputElement;
const type = (name:string,value:string) => fireEvent.change(control(name),{target:{value}});
const entered = (value:unknown,pending=false) => ({entered:{value,source:{pending}}});
const force = ["force_x","force_y","force_z"];
const moment = ["moment_x","moment_y","moment_z"];
const update = {...service("Change an existing load"),operation:{
  action:"modify",default_record:"point_load",records:{point_load:[...force,...moment]},
}};

function example(revision:number) {
  const records:unknown[]=[
    {id:"out",kind:"case",fields:{loads:entered(["pull","twist","extra"])}},
    {id:"back",kind:"case",fields:{loads:entered(["pull"])}},
    {id:"pull",kind:"point_load",fields:{node:entered("tip"),axes:entered("model"),
      force_x:entered({value:-0,unit:"N"}),force_y:entered({value:revision===1?1:-2,unit:"kN"},revision===1),
      force_z:entered({value:-400,unit:"N"}),moment_x:{offered:[{value:5,unit:"N*m"}]}}},
    {id:"twist",kind:"point_load",fields:{node:entered("tip"),axes:entered("model"),
      moment_x:entered({value:3,unit:"N*m"}),moment_y:entered({value:-25,unit:"lbf*ft"}),
      moment_z:entered({value:0,unit:"kN*m"})}},
    {id:"extra",kind:"distributed_load",fields:{force_x:entered({value:3,unit:"N"})}},
  ];
  return {revision,state:"s"+revision,geometry:{revision,connections:[],points:[{id:"tip"}]},document:{records}};
}

async function sessionWith(commands:object={correct:update}, document=example(1)) {
  const edits:{name:string;source:string}[]=[];
  let send: (payload:{payload:unknown})=>void;
  let apply:()=>unknown=()=>({});
  const session=await openSession(async (name,bytes)=>{
    if(name==="read_capabilities") return {read_model:service("Current view"),...commands};
    if(name==="read_model") return document;
    edits.push({name,source:new TextDecoder().decode(bytes)});
    return apply();
  },async(_,handler)=>{send=handler;return ()=>{};});
  render(<Window session={session} additions={[panel,solve]}/>);
  click("Panels");
  click("Cases and loads");
  await screen.findByLabelText("Case out");
  const notify=(payload:unknown)=>act(async()=>send({payload}));
  return {edits,notify,setAction:(action:()=>unknown)=>{apply=action;},publish:async(revision:number)=>{
    document=example(revision);
    await notify({event:"view",view:document});
  }};
}

test("a solve leaves partial input alone, but each Edit opens a blank correction",async()=>{
  const {edits,notify}=await sessionWith();
  click("Inspect loads in out");
  click("Edit pull · Force Y");
  type("New value","-6e");
  type("New unit","lbf");
  await notify({event:"progress",solve:"job-1",revision:1,state:"running"});
  await notify({event:"outcome",revision:1,current:true,report:outcome()});
  assert.equal(control("New value").value,"-6e");
  assert.equal(control("New unit").value,"lbf");
  click("Apply change");
  await screen.findByRole("alert");
  click("Edit pull · Force Y");
  assert.equal(control("New value").value,"");
  assert.equal(control("New unit").value,"");
  assert.equal(document.activeElement,control("New value"));
  assert.ok(!screen.queryByRole("alert"));
  assert.deepEqual(edits,[]);
});

test("loads remain selectable by their own kind even when direct component editing is unavailable",async()=>{
  const model=example(1);
  const point={node:entered("tip"),axes:entered("model"),force_y:entered({value:3,unit:"N"})};
  const records=[
    {kind:"point_load",id:"local",fields:{...point,axes:entered("local")}},
    {kind:"point_load",id:"eccentric",fields:{...point,eccentricity_x:entered({value:1,unit:"mm"})}},
    {kind:"point_load",id:"span",fields:{element:entered("leg"),distance:entered({value:.4,unit:"m"})}},
    {kind:"occasional_load",id:"pulse",fields:point},
  ];
  model.document.records.push(...records,{kind:"case",id:"special",fields:{loads:entered(records.map(r=>r.id))}});
  const {edits}=await sessionWith({},model);
  for (const {kind,id} of records) {
    click("Select "+id+" in special");
    assert.equal(control("Selected").textContent,kind.replace("_"," ")+" · "+id);
    assert.equal(screen.getByRole("button",{name:"Select "+id+" in special"}).getAttribute("aria-pressed"),"true");
  }
  assert.deepEqual(edits,[]);
});

test("a shared load stays selected in each case and in its inspector without assigning it to a form",async()=>{
  const {edits}=await sessionWith();
  click("Select pull in out");
  assert.equal(control("Selected").textContent,"point load · pull");
  for (const name of ["Select pull in out","Select pull in back"]) {
    assert.equal(screen.getByRole("button",{name}).getAttribute("aria-pressed"),"true");
  }
  assert.equal(screen.getByRole("button",{name:"Select twist in out"}).getAttribute("aria-pressed"),"false");
  click("Inspect loads in back");
  assert.equal(screen.getByRole("button",{name:"Show pull in model"}).getAttribute("aria-pressed"),"true");
  click("Back to cases");
  click("Select load case back");
  assert.equal(control("Selected").textContent,"case · back");
  assert.equal(screen.getByRole("button",{name:"Select pull in back"}).getAttribute("aria-pressed"),"false");
  click("Point load");
  assert.equal(control("Load case").value,"");
  assert.deepEqual(edits,[]);
});

test("inspection reads the selected case, signed components, source marks and shared loads",async()=>{
  const {edits}=await sessionWith();
  click("Inspect loads in out");
  assert.equal(control("pull · Force X").textContent,"-0 N");
  assert.equal(control("pull · Force Y").textContent,"1 kN");
  assert.equal(control("pull · Force Z").textContent,"-400 N");
  assert.equal(control("twist · Moment X").textContent,"3 N*m");
  assert.equal(control("twist · Moment Y").textContent,"-25 lbf*ft");
  assert.equal(control("twist · Moment Z").textContent,"0 kN*m");
  assert.equal(screen.getAllByText("Node tip · Model axes").length,2);
  assert.ok(screen.getByText("Assistant entry"));
  assert.ok(screen.getByText("Also used in back"));
  assert.ok(!screen.queryByLabelText("pull · Moment X"));
  assert.ok(!screen.queryByLabelText("extra · Force X"));
  click("Back to cases");
  click("Inspect loads in back");
  assert.ok(screen.getByText("Also used in out"));
  assert.ok(!screen.queryByLabelText("twist · Moment Y"));
  assert.equal(edits.length,0);
});

test("correcting one component uses the advertised operation and the exact revision",async()=>{
  const {edits,publish}=await sessionWith();
  click("Inspect loads in out");
  click("Edit pull · Force Y");
  assert.equal(control("New value").value,"");
  assert.equal(control("New unit").value,"");
  assert.equal(control("pull · Force Y").textContent,"1 kN");
  assert.ok(screen.getByText("This change updates pull in out, back."));
  const options=()=>screen.getAllByRole("option").map(o=>o.textContent);
  assert.deepEqual(options(),["Choose…","N","kN","lbf"]);
  type("New value","-2");
  click("Apply change");
  await screen.findByRole("alert");
  assert.equal(edits.length,0);
  type("New unit","kN");
  click("Apply change");
  await waitFor(()=>assert.equal(edits.length,1));
  const [item]=edits;
  assert.equal(item.name,"correct");
  const request=JSON.parse(item.source);
  assert.deepEqual(request.expected,{model:1});
  assert.deepEqual(request.arguments,{target:"pull",values:{force_y:{value:-2,unit:"kN"}}});
  await publish(2);
  assert.equal(control("pull · Force Y").textContent,"-2 kN");
  assert.ok(!screen.queryByText("Assistant entry"));
  assert.ok(!screen.queryByLabelText("New value"));
  click("Edit twist · Moment X");
  assert.deepEqual(options(),["Choose…","N*m","kN*m","lbf*in","lbf*ft"]);
  type("New unit","lbf*in");
  click("Apply change");
  await screen.findByRole("alert");
  assert.equal(edits.length,1);
  type("New value","1.0000000000000000222");
  click("Apply change");
  await waitFor(()=>assert.equal(edits.length,2));
  assert.ok(edits[1].source.includes('"moment_x":{"value":1.0000000000000000222,"unit":"lbf*in"}'));
  assert.equal(JSON.parse(edits[1].source).expected.model,2);
});

test("the person sees where a shared correction applies before submitting a new value and unit",async()=>{
  const initial=example(1);
  initial.document.records.push({kind:"case",id:"third",fields:{loads:entered(["pull"])}});
  const {edits}=await sessionWith({correct:update},initial);
  click("Inspect loads in out");
  assert.equal(screen.getByText("Assistant entry").parentElement?.textContent,"Assistant entry · pending");
  assert.ok(!screen.queryByText(/This change updates/));
  click("Edit pull · Force Y");
  assert.ok(screen.getByText("This change updates pull in out, back, third."));
  type("New value","-83");
  type("New unit","N");
  click("Edit pull · Force Z");
  assert.equal(control("New value").value,"");
  assert.equal(control("New unit").value,"");
  click("Edit twist · Moment X");
  assert.ok(!screen.queryByText(/This change updates/));
  assert.equal(control("New value").value,"");
  assert.equal(control("New unit").value,"");
  click("Back to cases");
  click("Inspect loads in back");
  click("Edit pull · Force Z");
  assert.ok(screen.getByText("This change updates pull in back, out, third."));
  assert.equal(edits.length,0);
});

test("only entered model-axis components at nodes appear, with the complete list of other cases",async()=>{
  const initial=example(1);
  initial.document.records.push(
    {kind:"case",id:"third",fields:{loads:entered(["pull"])}},
    {kind:"case",id:"empty",fields:{}},
    {kind:"case",id:"unrelated",fields:{loads:entered(["extra"])}},
  );
  await sessionWith({plain:service("Read")},initial);
  assert.ok(!screen.queryByRole("button",{name:"Inspect loads in empty"}));
  assert.ok(!screen.queryByRole("button",{name:"Inspect loads in unrelated"}));
  click("Inspect loads in out");
  assert.ok(screen.getByText("Point loads in out"));
  assert.deepEqual(screen.getAllByText(/Also used in/).map(e=>e.textContent),["Also used in back, third"]);
  assert.ok(!screen.queryByRole("button",{name:/^Edit /}));
  assert.equal(control("twist · Moment X").textContent,"3 N*m");
});

test("a duplicated modifier never gets a request for an ambiguous component",async()=>{
  const other = {...update, operation:{...update.operation,records:{point_load:["force_y"]}}};
  const {edits}=await sessionWith({update,other});
  click("Inspect loads in back");
  assert.ok(!screen.queryByRole("button",{name:"Edit pull · Force Y"}));
  click("Edit pull · Force Z");
  assert.ok(document.activeElement===control("New value"));
  type("New value","-288");
  type("New unit","N");
  click("Cancel");
  assert.ok(!screen.queryByLabelText("New value"));
  click("Edit pull · Force Z");
  assert.equal(control("New value").value,"");
  assert.equal(control("New unit").value,"");
  assert.equal(edits.length,0);
});

test("a revision change clears the edit and a late error cannot reach the new model", async()=>{
  const {edits,publish,setAction}=await sessionWith();
  let refuse!: (reason:string)=>void;
  setAction(()=>new Promise((_,reject)=>{refuse=reject;}));
  click("Inspect loads in out");
  click("Edit pull · Force Y");
  type("New value","9");
  type("New unit","N");
  click("Edit twist · Moment Z");
  assert.equal(control("New value").value,"");
  assert.equal(control("New unit").value,"");
  type("New value","2");
  type("New unit","N*m");
  click("Apply change");
  for (const name of ["Back to cases","Edit pull · Force X","Apply change","Cancel"]) {
    assert.ok(screen.getByRole("button",{name}).matches(":disabled"));
  }
  assert.ok(control("New value").matches(":disabled"));
  assert.ok(document.querySelector('[aria-busy="true"]'));
  fireEvent.submit(document.querySelector("form")!);
  assert.equal(edits.length,1);
  await publish(2);
  await act(async()=>refuse("Obsolete"));
  assert.ok(!screen.queryByLabelText("New value") && !screen.queryByRole("alert"));
  assert.equal(control("pull · Force Y").textContent,"-2 kN");
  assert.equal(control("twist · Moment Z").textContent,"0 kN*m");
});
