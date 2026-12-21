import "./dom.test.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import { fireEvent, render, screen } from "@testing-library/react";
import { OrthographicCamera, PerspectiveCamera } from "three";
import type { SelectionKey } from "@swbpipe/app";
import type { ViewportResource } from "./viewportResource.js";
import { buildDeformationOverlay } from "./deformationOverlay.js";
import { buildReactionOverlay } from "./reactionOverlay.js";
import { ResultValueLabels } from "./ResultValueLabels.js";
import { geometry } from "./geometry.js";
import { cantilever, components, fixture, readings } from "./fixture.test.js";

test("unprojected, clipped and crowded labels stay out of the way and every visible node keeps its key",()=>{
  const source=readings(cantilever(),undefined,components("fixed",[null,-1000,400,null,null,null]));
  const index=geometry(source.view);
  const deformation=buildDeformationOverlay(index,source,1000);
  const reactions=buildReactionOverlay(index,source);
  const camera=new PerspectiveCamera(50,1,.1,100);
  const callbacks:{draw?:(()=>void)|null;invalidated:number}={invalidated:0};
  const resource={camera,origin:{x:0,y:0,z:0},submissionSequence:0,
    scheduler:{invalidate(){callbacks.invalidated++;}},
    setOverlayLabelUpdater(fn:(()=>void)|null){callbacks.draw=fn;}} as unknown as ViewportResource;
  const picks:SelectionKey[]=[];
  const sparse={...deformation,readings:new Map([...deformation.readings].filter(([id])=>id==="b"))};
  const ui=render(<ResultValueLabels resource={resource} index={index} hidden={new Set()}
    overlays={{reactions,deformation:sparse}} onSelect={key=>picks.push(key)}/>);
  const layer=ui.container.querySelector(".figure-labels")!;
  const buttons=Array.from(layer.querySelectorAll("button"));
  assert.equal(callbacks.invalidated,1);
  assert.ok(buttons.length>=3 && buttons.every(button=>!button.style.transform));
  for (const button of buttons) {
    Object.defineProperties(button,{offsetWidth:{value:90},offsetHeight:{value:28}});
  }
  let extent=600;
  Object.defineProperties(layer,{clientWidth:{get:()=>extent},clientHeight:{get:()=>extent}});
  function project(z:number) {
    camera.position.set(1,0,z);
    camera.updateMatrixWorld();
    callbacks.draw!();
  }
  project(-6);
  assert.ok(buttons.every(button=>button.style.visibility==="hidden"));
  project(6);
  const tip=screen.getByLabelText("Select node b in drawing");
  assert.equal(tip.style.visibility,"visible");
  assert.equal(tip.textContent,"bUY 0.4 mm   UZ -0.1 mm");
  assert.equal(tip.style.transform,"translate(413px,222px)");
  const fixed=screen.getByLabelText("Select support fixed in drawing");
  assert.equal(fixed.textContent,"support fixedFy -1000 N   Fz 400 N");
  assert.equal(fixed.style.transform,"translate(201px,294px)");
  assert.doesNotMatch(fixed.textContent!,/Mx|My|Mz|Fx/);
  fireEvent.click(tip);
  assert.deepEqual(picks,[{kind:"node",id:"b"}]);
  extent=20;
  project(6);
  assert.ok(buttons.every(button=>button.style.visibility==="hidden"));
  extent=600;
  project(6);
  assert.equal(tip.style.visibility,"visible");
  ui.unmount();
  assert.equal(callbacks.draw,null);
});

test("the lower left labels clear the axis inset at its actual eight-pixel offset",()=>{
  const camera=new PerspectiveCamera(90,1.5,.1,20);
  camera.position.z=1;
  camera.updateMatrixWorld();
  const index=geometry(fixture(new Map([["tip",{x:-1.3,y:-.07,z:0}]]),[]));
  let update!:()=>void;
  const resource={camera,origin:{x:0,y:0,z:0},submissionSequence:0,scheduler:{invalidate(){}},
    labelObstacles:[{left:8,top:96,right:104,bottom:192}],
    setOverlayLabelUpdater(callback:()=>void){update=callback;}} as unknown as ViewportResource;
  const labels=()=> <ResultValueLabels resource={resource} index={index} selected={{kind:"node",id:"tip"}}
    hidden={new Set()} overlays={{}} onSelect={()=>{}}/>;
  const ui=render(labels());
  const button=screen.getByLabelText("Select node tip in drawing");
  const layer=button.parentElement!;
  Object.defineProperties(layer,{clientWidth:{value:300},clientHeight:{value:200}});
  Object.defineProperties(button,{offsetWidth:{value:46},offsetHeight:{value:24}});
  assert.equal(button.style.visibility,"");
  update();
  assert.equal(button.style.visibility,"visible");
  assert.equal(button.style.transform,"translate(36px,67px)");
  // Why: A covered window may never schedule a second frame after the first drawing reaches the screen.
  Object.assign(resource,{submissionSequence:1});
  camera.position.x=.1;
  camera.updateMatrixWorld();
  ui.rerender(labels());
  assert.equal(button.style.visibility,"visible");
  assert.equal(button.style.transform,"translate(26px,67px)");
  ui.unmount();
});

test("labels use the closed clip boundary and a readable fitting name",()=>{
  const camera=new OrthographicCamera(-1,1,1,-1,1,3);
  camera.position.z=2;
  camera.updateMatrixWorld();
  const index=geometry(fixture(new Map([["x",{x:1,y:.25,z:0}],["y",{x:0,y:0,z:0}]]),
    [{kind:"expansion_joint",id:"J",nodes:{from_node:"x",to_node:"y"}}]));
  let update!:()=>void;
  const resource={camera,origin:{x:0,y:0,z:0},submissionSequence:0,scheduler:{invalidate(){}},
    setOverlayLabelUpdater(callback:()=>void){update=callback;}} as unknown as ViewportResource;
  const ui=render(<ResultValueLabels resource={resource} index={index} selected={{kind:"node",id:"x"}}
    hidden={new Set()} overlays={{}} onSelect={()=>{}}/>);
  const tip=screen.getByLabelText("Select node x in drawing");
  const layer=tip.parentElement!;
  Object.defineProperties(layer,{clientWidth:{value:300},clientHeight:{value:200}});
  for (const button of layer.querySelectorAll("button")) {
    Object.defineProperties(button,{offsetWidth:{value:46},offsetHeight:{value:24}});
  }
  update();
  assert.equal(tip.style.visibility,"visible");
  assert.equal(tip.style.transform,"translate(246px,43px)");
  assert.equal(screen.getByLabelText("Select expansion_joint J in drawing").textContent,"expansion joint J");
  ui.unmount();
});

test("support labels keep priority on a crowded model even when the support is far from the centre",()=>{
  const values=new Map(Array.from({length:120},(_,i)=>["node"+i,{x:i,y:0,z:0}] as const));
  const index=geometry(fixture(values,[{kind:"support",id:"restraint",nodes:{node:"node119"}}]));
  const resource={origin:{x:0,y:0,z:0},submissionSequence:0,scheduler:{invalidate(){}},
    setOverlayLabelUpdater(){}} as unknown as ViewportResource;
  const ui=render(<ResultValueLabels resource={resource} index={index} hidden={new Set()} overlays={{}} onSelect={()=>{}}/>);
  assert.equal(ui.container.querySelectorAll("button").length,80);
  assert.equal(ui.container.querySelector("button")?.getAttribute("aria-label"),"Select support restraint in drawing");
  ui.unmount();
});
