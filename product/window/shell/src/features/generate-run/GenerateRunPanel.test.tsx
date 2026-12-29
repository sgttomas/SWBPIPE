import "../../test/dom.js";
import assert from "node:assert/strict";
import {afterEach,test} from "node:test";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {catalogue} from "../entry/catalogue.js";
import {CommitContext} from "../entry/controls.js";
import {encode} from "../entry/encoding.js";
import {pipe,props,row} from "../geometry-tools/trial.js";
import {trial} from "../../test/session.js";
import {Generate} from "./GenerateRunPanel.js";
import {generate,leg,resolveLegs} from "./leg.js";

afterEach(cleanup);
const records=[row("node","a"),row("node","b"),pipe("feed","a","b"),row("section","S"),row("material","M")];
const pick=(label:string,value:string)=>fireEvent.change(screen.getByLabelText(label),{target:{value}});
const click=(name:string)=>act(async()=>{fireEvent.click(screen.getByRole("button",{name}));});
const operation=generate("b",[]).operation;
async function start() {
  const request={id:"entry-0-0",operation:"create_node",arguments:{target:"c",position:5,values:{}}};
  const state=await trial(Object.fromEntries(catalogue),()=>({model:1,changes:[{
    id:"entry-0",operation,target:"b",records:[{after:{record:row("node","c")}}],
    expansion:{operations:[{...request,target:"c"}],selection:[{kind:"record",record:"b"}]},
  }]}));
  const {session}=state;
  render(<CommitContext.Provider value={{session,revision:1}}>
    <Generate {...props(records)} offered={session.offered}/>
  </CommitContext.Provider>);
  return state;
}

test("use the installed expansion and require both preview and commit support",()=>{
  for (const name of [operation,"check_changes","apply_changes"]) {
    const offered=new Map(catalogue);
    offered.delete(name);
    const tree=render(<Generate {...props(records)} offered={offered}/>);
    screen.getByText(/unavailable/);
    tree.unmount();
  }
  render(<Generate {...props([])}/>);
  screen.getByText(/starting node/);
});

test("preview and commit exactly the requested ordered parts, without automatic pipe inputs",async()=>{
  const {session,calls}=await start();
  await click("Generate run");
  assert.match(screen.getByRole("alert").textContent!,/starting node/);
  pick("Start at node","b");
  pick("Leg 1 geometry","End coordinates");
  pick("Leg 1 length unit","mm");
  pick("Leg 1 End X","2200.00000000000000001");
  pick("Leg 1 End Y","0");
  pick("Leg 1 End Z","0");
  pick("Leg 1 part 1 node ID","c");
  pick("Leg 1 part 1 pipe ID","bc");
  const count=calls.length;
  await click("Generate run");
  const first=JSON.parse(calls[count].source).arguments.changes[0].arguments.run.legs[0];
  assert.deepEqual(Object.keys(first).sort(),["geometry","parts"]);
  pick("Leg 1 source pipe","feed");
  assert.ok(!screen.queryByText("Commit Generate run"));
  await click("Generate run");
  await click("Divide Leg 1 further");
  assert.ok(!screen.queryByText("Commit Generate run"));
  await click("Generate run");
  assert.match(screen.getByRole("alert").textContent!,/node and pipe ID/);
  pick("Leg 1 part 2 node ID","d");
  pick("Leg 1 part 2 pipe ID","cd");
  pick("Leg 1 add property","Added weight");
  pick("Leg 1 Added weight","9");
  pick("Leg 1 Added weight unit","N/m");
  await click("Generate run");
  await click("Commit Generate run");
  const [preview,write]=calls.slice(-2);
  assert.deepEqual([preview.name,write.name],["check_changes","apply_changes"]);
  const changes=(wire:string)=>JSON.parse(wire).arguments.changes;
  assert.deepEqual(changes(preview.source),changes(write.source));
  for (const {source} of [preview,write]) assert.ok(source.includes("2200.00000000000000001"));
  const [edit]=changes(write.source);
  assert.equal(edit.operation,operation);
  assert.deepEqual(edit.arguments,{target:"b",run:{legs:[{geometry:{to:{x:2200,y:0,z:0,unit:"mm"}},copy_from:"feed",
    parts:[{node:"c",pipe:"bc"},{node:"d",pipe:"cd"}],properties:{added_weight:{value:9,unit:"N/m"}}}]}});
  session.close();
});

test("each leg keeps its own mode, identities, local axes and explicit overrides when another is removed",async()=>{
  const {session,calls}=await start();
  pick("Start at node","a");
  await click("Add leg");
  pick("Leg 2 geometry","Length and direction");
  pick("Leg 2 Length","12");
  pick("Leg 2 length unit","in");
  pick("Leg 2 source pipe","feed");
  pick("Leg 2 material","M");
  pick("Leg 2 section","S");
  for (const [axis,direction,y] of [["X","3","0"],["Y","4","0"],["Z","0","1"]]) {
    pick("Leg 2 Direction "+axis,direction);
    pick("Leg 2 Local Y "+axis,y);
  }
  pick("Leg 2 part 1 node ID","c");
  pick("Leg 2 part 1 pipe ID","ac");
  pick("Leg 2 add property","Notes");
  pick("Leg 2 Notes","A note");
  await click("Remove Leg 2 Notes");
  await click("Remove Leg 1");
  await click("Generate run");
  const args=JSON.parse(calls.at(-1)!.source).arguments.changes[0].arguments;
  assert.deepEqual(args.run.legs,[{geometry:{length:{value:12,unit:"in"},direction:{x:3,y:4,z:0}},
    section:"S",material:"M",local_y:{x:0,y:0,z:1},copy_from:"feed",parts:[{node:"c",pipe:"ac"}]}]);
  session.close();
});

test("a leg can have any number of parts, with complete vectors and explicitly typed properties",()=>{
  const draft=leg();
  draft.inputs={geometry:"End coordinates",unit:"m","End X":"9","End Y":"3","End Z":"0",
    "Local Y X":"0",material:"M",section:"S",exposed_to_wind:"No",tags:'["North","4"]'};
  draft.parts=Array.from({length:7},(_,i)=>({node:"n"+i,pipe:"pipe"+i}));
  draft.properties=["tags","exposed_to_wind"];
  assert.throws(()=>resolveLegs("a",[draft]),/Local Y Y/);
  draft.inputs["Local Y Y"]="0";
  draft.inputs["Local Y Z"]="1";
  const legs=resolveLegs("a",[draft,draft,draft]);
  assert.equal(legs.length,3);
  assert.deepEqual(JSON.parse(encode(legs[0].properties)),{tags:["North","4"],exposed_to_wind:false});
  assert.deepEqual(legs[0].parts,draft.parts);
  assert.throws(()=>resolveLegs("a",[]),/Add a leg/);
});
