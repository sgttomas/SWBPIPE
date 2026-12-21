import "../../test/dom.js";
import { test, afterEach } from "node:test";
import assert from "node:assert/strict";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { openSession, type Session } from "../../session.js";
import { service } from "../../test/session.js";
import { Window, type Surface } from "../../Window.js";
import panel, { CaseLoadPanel } from "./CaseLoadPanel.js";

afterEach(cleanup);
const button = (name: string) => screen.getByRole("button", {name}) as HTMLButtonElement;
const press = (name: string) => fireEvent.click(button(name));
const control = (name: string) => screen.getByLabelText(name) as HTMLInputElement | HTMLSelectElement;
const fill = (name: string, value: string) => fireEvent.change(control(name), {target:{value}});
function model(revision: number, loads: string[] = []) {
  return {revision, state:"state-"+revision, geometry:{revision, connections:[],
    points:["n1","n2","n3","n4"].map(id=>({id,metres:[1,2,3]}))},
    document:{records:[{id:"n1",kind:"node"}, {id:"A",kind:"case",fields:{loads:{entered:{value:loads}}}}]}};
}
const picker = (record: unknown) => ({...service("Add"),operation:{action:"create",record}});
async function setup() {
  const calls: {name:string; source:string}[]=[];
  let current = model(1);
  let read: () => unknown = () => current;
  let edit: () => unknown = () => ({});
  let receive!: (event: {payload: unknown}) => void;
  const session=await openSession(async(name, bytes)=>{
    if (name==="read_capabilities") return {read_model:service("Read"),
      makeCase:picker("case"), makeLoad:picker({default:"point_load"})};
    if (name==="read_model") return read();
    calls.push({name, source:new TextDecoder().decode(bytes)});
    return edit();
  }, async (_, handler) => {receive=handler;return ()=>{};});
  return {session, calls, setRead: (fn:()=>unknown)=>{read=fn;}, setEdit: (fn:()=>unknown)=>{edit=fn;},
    publish(next:ReturnType<typeof model>) {
      current=next;
      receive({payload:{event:"view", view:next}});
    }};
}
function renderPanel(session: Session) {
  return render(<CaseLoadPanel session={session} snapshot={session.snapshot()} close={()=>{}}/>);
}

test("a selected node never becomes the target and no fields are carried across entries", async()=>{
  const trial=await setup();
  const surface: Surface={content:()=>null, selected:{kind:"node",id:"n1"},select(){}};
  render(<Window session={trial.session} additions={[panel]} surfaces={{table:surface,viewport:surface}}/>);
  press("Panels");
  press("Cases and loads");
  await screen.findByLabelText("Case ID");
  const caseFields=["Case ID","Category","Initial loads","Pressure regions"];
  const loadFields=["Load ID","Load case","Target node","Action","Axes","X","Y","Z","X unit","Y unit","Z unit"];
  const blank=(labels:string[])=>{for(const label of labels) assert.equal(control(label).value,"",label);};
  blank(caseFields);
  assert.equal(button("New case").getAttribute("aria-pressed"),"true");
  assert.equal(button("Point load").getAttribute("aria-pressed"),"false");
  assert.equal(control("Case A").textContent,"No loads");
  ["B","Bracing","Start empty","No pressure regions"].forEach((value,i)=>fill(caseFields[i],value));
  press("Define case");
  await waitFor(()=>assert.equal(button("Define case").disabled,false));
  assert.equal(trial.calls[0].name,"makeCase");
  await act(async()=>trial.publish(model(2)));
  blank(caseFields);
  press("Point load");
  blank(loadFields);
  assert.equal(button("New case").getAttribute("aria-pressed"),"false");
  assert.equal(button("Point load").getAttribute("aria-pressed"),"true");
  const options=()=>[...(control("X unit") as HTMLSelectElement).options].map(option=>option.label);
  assert.deepEqual(options(),["Choose…","N","kN","lbf","N*m","kN*m","lbf*in","lbf*ft"]);
  fill("Action","Moment");
  assert.deepEqual(options(),["Choose…","N*m","kN*m","lbf*in","lbf*ft"]);
  fill("X unit","N*m");
  fill("Action","");
  assert.equal(options().length,8);
  fill("Action","Force");
  assert.deepEqual(options(),["Choose…","N","kN","lbf"]);
  assert.equal(control("X unit").value,"");
  for (const [label,value] of Object.entries({"Load ID":"tip","Load case":"A","Target node":"n4",Axes:"Model",
    X:"13","X unit":"N",Y:"-4","Y unit":"kN"})) fill(label,value);
  press("Add point load");
  await waitFor(()=>assert.equal(button("Add point load").disabled,false));
  assert.equal(trial.calls[1].name,"makeLoad");
  const call=JSON.parse(trial.calls[1].source);
  assert.deepEqual(call.expected,{model:2});
  assert.deepEqual(call.arguments,{target:"tip",case:"A",position:2,values:{node:"n4",axes:"model",
    force_x:{value:13,unit:"N"},force_y:{value:-4,unit:"kN"}}});
  await act(async()=>trial.publish(model(3,["tip","second"])));
  assert.equal(control("Case A").textContent,"tip, second");
  trial.setRead(()=>new Promise(()=>{}));
  await act(async()=>trial.publish(model(4)));
  screen.getByText("Reading cases…");
  assert.ok(screen.queryByLabelText("Case A") === null);
  assert.ok(screen.queryByLabelText("Load ID") === null);
  trial.setRead(()=>model(5));
  await act(async()=>trial.publish(model(5)));
  blank(loadFields);
  fill("Target node","n3");
  fill("Z","250");
  press("New case");
  blank(caseFields);
  press("Point load");
  blank(loadFields);
  press("Close panel");
  press("Panels");
  press("Cases and loads");
  await screen.findByLabelText("Case ID");
  blank(caseFields);
});

test("a missing value or a native refusal preserves the draft and a pending request cannot be sent twice",async()=>{
  const trial=await setup();
  renderPanel(trial.session);
  await screen.findByLabelText("Case ID");
  press("Define case");
  assert.match((await screen.findByRole("alert")).textContent!, /Complete Case ID/);
  assert.deepEqual(trial.calls,[]);
  fill("Case ID","Line-1");
  fill("Category","Trial");
  fill("Initial loads","Start empty");
  press("Define case");
  await screen.findByText(/State whether there are pressure/);
  assert.deepEqual(trial.calls,[]);
  fill("Pressure regions","No pressure regions");
  control("Category").removeAttribute("name");
  press("Define case");
  await screen.findByText("Error: Missing field Category.");
  control("Category").setAttribute("name", "Category");
  let reject!: (error:string)=>void;
  trial.setEdit(()=>new Promise((_,bad)=>{reject=bad;}));
  press("Define case");
  assert.ok(button("Define case").disabled && button("New case").disabled && button("Point load").disabled);
  assert.ok(control("Case ID").matches(":disabled"));
  assert.ok(document.querySelector('[aria-busy="true"]'));
  fireEvent.submit(document.querySelector("form")!);
  await act(async()=>{});
  assert.equal(trial.calls.length,1);
  assert.ok(button("Define case").disabled);
  assert.ok(screen.queryByRole("alert") === null);
  await act(async()=>reject("Out of date"));
  assert.equal(screen.getByRole("alert").textContent,"Out of date");
  assert.equal(control("Case ID").value,"Line-1");
  assert.equal(control("Pressure regions").value,"No pressure regions");
  assert.ok(!button("Define case").disabled);
  assert.ok(document.querySelector('[aria-busy="true"]') === null);
  press("Point load");
  assert.ok(screen.queryByRole("alert") === null);
});

test("a missing model, a failed read and late replies never offer a stale target",async()=>{
  const trial=await setup();
  const show=()=> <CaseLoadPanel session={trial.session} snapshot={trial.session.snapshot()} close={()=>{}}/>;
  const root=render(<CaseLoadPanel session={trial.session} snapshot={{runs:[]}} close={()=>{}}/>);
  screen.getByText("Waiting for the native model.");
  const delayed: {ok:(data:unknown)=>void;bad:(why:string)=>void}[]=[];
  trial.setRead(()=>new Promise((ok,bad)=>delayed.push({ok,bad})));
  root.rerender(show());
  screen.getByText("Reading cases…");
  assert.ok(document.querySelector('[aria-busy="true"]'));
  for(const i of [2,3]) { trial.publish(model(i)); root.rerender(show()); }
  await act(async()=>delayed[2].bad("Reader failed"));
  assert.equal(screen.getByRole("alert").textContent,"Reader failed");
  assert.ok(document.querySelector('[aria-busy="true"]') === null);
  await act(async()=>{delayed[0].ok(model(1));delayed[1].bad("Obsolete");});
  assert.equal(screen.getByRole("alert").textContent,"Reader failed");
  assert.ok(screen.queryByLabelText("Target node") === null);
  trial.setRead(()=>({...model(4), document:{records:[]}}));
  trial.publish(model(4));
  root.rerender(show());
  await screen.findByText("No cases in this model.");
  assert.ok(screen.queryByRole("alert") === null);
  trial.setRead(()=>({...model(5), document:{records:[{kind:"case", id:"draft", fields:{}}]}}));
  trial.publish(model(5));
  root.rerender(show());
  assert.equal((await screen.findByLabelText("Case draft")).textContent,"Loads not entered");
});
