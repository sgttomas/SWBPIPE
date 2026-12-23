import "./dom.test.js";
import assert from "node:assert/strict";
import {fireEvent,render} from "@testing-library/react";
import {PerspectiveCamera} from "three";
import {testWithPalette as test} from "./renderer.test.js";
import {array,fixture,reading,readings,record} from "./fixture.test.js";
import {buildReactionOverlay} from "./reactionOverlay.js";
import {geometry,entityKey} from "./geometry.js";
import {buildResultColourOverlay,colourTable} from "./resultColourOverlay.js";
import {SupportMarks} from "./SupportMarks.js";
import {supportState} from "./supportState.js";
import type {ViewportResource} from "./viewportResource.js";
import type {SelectionKey} from "@swbpipe/app";

const kind="nonlinear_support_active_set_state_code";
const states=["Lifted off","Resting","Open","Closed","Out of contact","Holding","Sliding"];
const families=["rest","rest","gap","gap","friction","friction","friction"];
const codes=[0,1,0,1,0,2,3];
const connections=families.map((_,i)=>({kind:"support",id:"s"+i,nodes:{node:"a"}}));
const index=geometry(fixture(new Map([["a",{x:0,y:0,z:0}]]),connections,
  connections.map(({id,kind},i)=>record(kind,id,{family:families[i],node:"a"}))));
const state=(code:number|null,i:number,source?:string)=>reading("r"+i,kind,"s"+i,code,"state_code",
  {component:"active_set_state_code",coordinate_system:"solver_iteration",location:"ux",
    basis:source ?? "active set",sign_convention:"0=inactive, 1=active, 2=sticking, 3=sliding"});
const data={...array("support",codes.map((code,i)=>state(code,i))),combine:"state" as const};

test("each solved state has its own label, colour and selectable shape even at a shared node",()=>{
  const colours=buildResultColourOverlay(index,data,"member");
  assert.deepEqual([...colours.states!.values()],states);
  const paint=colourTable(colours);
  for (const theme of ["light","dark"] as const) {
    assert.equal(new Set([...paint.values()].map(pair=>pair[theme])).size,states.length);
  }
  const camera=new PerspectiveCamera(90,1,0.1,100);
  camera.position.z=5;
  camera.updateMatrixWorld();
  let paintMarks:(()=>void)|null=null;
  const resource={camera,origin:{x:0,y:0,z:0},activeTheme:"dark",setLabelUpdater(fn:()=>void){paintMarks=fn;}} as unknown as ViewportResource;
  const selected:SelectionKey[]=[];
  const marks=(hidden=new Set<string>())=><SupportMarks index={index} colours={colours} resource={resource}
    options={{hidden,grid:false,ghost:false,radii:new Map(),isolate:null}} onSelect={key=>selected.push(key)}/>;
  const ui=render(marks());
  const buttons=Array.from(ui.container.querySelectorAll("button"));
  assert.equal(buttons.length,states.length);
  assert.equal(new Set(buttons.map(b=>b.style.transform)).size,buttons.length);
  assert.equal(new Set(buttons.map(b=>b.textContent)).size,buttons.length);
  buttons.forEach((button,i)=>{
    assert.match(button.title,new RegExp(states[i]));
    assert.equal(button.dataset.ordinal,String(i));
    fireEvent.click(button);
  });
  assert.deepEqual(selected,connections.map(({kind,id})=>({kind,id})));
  ui.rerender(marks(new Set([entityKey({type:"node",id:"a"})])));
  assert.equal(ui.container.querySelectorAll("button").length,0);
  ui.unmount();
  assert.equal(paintMarks,null);
});

test("an absent state is never an inactive support, and invalid family and source combinations fail",()=>{
  assert.equal(supportState("rest",state(null,0)),undefined);
  assert.throws(()=>supportState("friction",state(1,0)),/Inconsistent/);
  assert.throws(()=>supportState("gap",state(3,0)),/Inconsistent/);
  assert.throws(()=>supportState("rest",state(1,0,"source; final_state=inactive")),/Inconsistent/);
  assert.throws(()=>supportState("rest",state(-1,0)),/Inconsistent/);
});

test("the reaction key refuses states for unknown supports and repeated supports across axes and quantities",()=>{
  const source=readings();
  const observe=(...rows:ReturnType<typeof state>[][])=>buildReactionOverlay(index,{...source,
    arrays:new Map(rows.map((entries,i)=>["state"+i,{...data,entries}]))});
  assert.equal(observe([state(0,2)],[state(1,3)]).readings.get("s3")?.state,"Closed");
  assert.throws(()=>observe([state(1,10)]),/Unknown support.*s10/);
  assert.throws(()=>observe([state(null,10)]),/Unknown support.*s10/);
  const other=state(1,2);
  const second={...other,ordinal:1,row:{...other.row,id:"another",metadata:{...other.row.metadata!,location:"uy"}}};
  for(const first of [state(0,2),state(null,2)]) {
    assert.throws(()=>observe([first,second]),/Ambiguous support state.*s2/);
    assert.throws(()=>observe([first],[second]),/Ambiguous support state.*s2/);
  }
});
