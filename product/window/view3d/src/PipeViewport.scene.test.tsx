import assert from "node:assert/strict";
import { withCleanup } from "./dom.test.js";
import { readdirSync, readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { Color, InstancedMesh, Vector3 } from "three";
import { loadDisplay, WebGLRenderer } from "./sceneRenderer.test.js";
import { array, basis, cantilever, components, fixture, identity, reading, readings, record, testHost } from "./fixture.test.js";
import { entityKey, geometry, type EntityRef } from "./geometry.js";
import { resultScaleHex, viewportTokenColour } from "./viewportPalette.js";
import { createRenderTransform } from "./viewportSelection.js";
import type { SelectionKey, ViewArray, ViewQuantity } from "@swbpipe/app";
import type { CanvasMenu } from "./PipeViewport.js";
import { reactionKind, type ViewHost } from "./arraySource.js";
import type { Locate } from "./resultView.js";

await loadDisplay();
const {Viewport}=await import("./View.js");

const themes=document.createElement("style");
const tokens=readFileSync("../shell/src/generated/tokens.css","utf8");
themes.textContent=tokens.replaceAll(/:root\[data-theme="(dark|light)"\]/g,'$& , $& .figure-canvas');
document.head.append(themes);
const dark=Object.assign(new EventTarget(),{matches:false});
Object.assign(globalThis,{CSSStyleRule:window.CSSStyleRule});
Object.assign(window,{matchMedia:()=>dark});
Object.defineProperty(HTMLCanvasElement.prototype,"getContext",{value:()=>null});
let width=900;
const height=600;
const surface=(e:Element)=>e.matches(".figure-canvas,.figure-labels");
Object.defineProperties(HTMLElement.prototype,{
  clientWidth:{get(){return surface(this)?width:0;}},
  clientHeight:{get(){return surface(this)?height:0;}},
  offsetWidth:{get(){return this.matches(".figure-labels button")?92:0;}},
  offsetHeight:{get(){return this.matches(".figure-labels button")?24:0;}},
});
const test=withCleanup(()=>{
  cleanup();
  width=900;
  document.documentElement.dataset.theme="light";
  dark.matches=false;
});

function button(name:string){return screen.getByRole("button",{name});}
function click(name:string){fireEvent.click(button(name));}
function change(label:string,value:string){fireEvent.change(screen.getByLabelText(label),{target:{value}});}
const labels=(name:string)=>screen.getByLabelText("Select "+name+" in drawing");
const revision=()=>screen.getByLabelText("Drawing revision").textContent;

async function mounted(host:ViewHost=testHost().host,withMenu=true) {
  document.documentElement.dataset.theme="light";
  const selections:SelectionKey[]=[], menus:CanvasMenu[]=[];
  function Editor() {
    const [selected,set]=useState<SelectionKey>();
    return <Viewport host={host} revision={4} selected={selected} onSelect={key=>{selections.push(key);set(key);}}
      previews={[{solve:"preview-1",revision:4}]} menu={withMenu?request=>{menus.push(request);}:undefined}/>;
  }
  const ui=render(<Editor/>);
  await screen.findByLabelText("Drawing revision");
  await waitFor(()=>assert.equal(revision(),"4",document.querySelector(".figure-note")?.textContent ?? "frame"));
  const gpu=WebGLRenderer.last;
  assert.equal(screen.getByLabelText("Pipe geometry"),gpu.domElement);
  return {gpu,ui,selections,menus,canvas:gpu.domElement};
}

function projected(x:number) {
  const origin=createRenderTransform(geometry(cantilever()).geometryBounds).origin;
  const p=new Vector3(x-origin.x,-origin.y,-origin.z).project(WebGLRenderer.last.camera!);
  return {clientX:(p.x+1)*width/2,clientY:(1-p.y)*height/2};
}

function pointer(type:string,point:{clientX:number;clientY:number},id=3,primary=true,button=0,
  target:Element=WebGLRenderer.last.domElement) {
  const event=new MouseEvent("pointer"+type,{...point,button,bubbles:true,cancelable:true});
  Object.assign(event,{pointerId:id,isPrimary:primary,pointerType:"mouse"});
  fireEvent(target,event);
}

test("submitted geometry owns the expected labels, camera, input and disposal",async()=>{
  const {gpu,ui,selections,canvas}=await mounted();
  assert.ok(gpu.scene!.getObjectByName("viewport-reference-ground")?.visible);
  assert.ok(gpu.submitted>0);
  assert.equal(gpu.axes,gpu.submitted);
  assert.equal(gpu.camera!.aspect,1.5);
  const b=labels("node b");
  assert.equal(b.style.visibility,"visible");
  assert.match(b.style.transform,/translate\(/);
  fireEvent.click(b);
  assert.equal(b.getAttribute("aria-pressed"),"true");
  assert.deepEqual(selections,[{kind:"node",id:"b"}]);
  click("Grid");
  assert.equal(gpu.scene!.getObjectByName("viewport-reference-ground")!.visible,false);
  click("Labels");
  assert.ok(document.querySelector(".figure-labels")===null);
  click("Labels");
  ui.unmount();
  assert.ok(!canvas.isConnected && gpu.retired && gpu.disposed && gpu.lost);
});

test("only a primary click selects a real projected item, and menus use that item's anchor and focus",async()=>{
  const {canvas,menus,selections,gpu}=await mounted();
  const at=projected(2);
  const clear={clientX:25,clientY:40};
  pointer("move",at);
  pointer("move",clear);
  for (const action of ["drag","leave","cancel","secondary","other","button"]) {
    pointer("down",at,3,action!=="secondary",action==="button"?2:0);
    if (action==="drag") pointer("move",{...at,clientX:at.clientX+20});
    if (action==="leave") pointer("out",at);
    if (action==="cancel") pointer("cancel",at);
    if (action==="other") pointer("up",at,4,true,0,canvas.parentElement!);
    pointer("up",at);
  }
  assert.deepEqual(selections,[]);
  pointer("down",clear);
  pointer("up",clear);
  assert.equal(selections.length,0);
  fireEvent.contextMenu(canvas,clear);
  fireEvent.keyDown(canvas,{key:"ContextMenu"});
  assert.equal(menus.length,0);
  click("Iso");
  await waitFor(()=>assert.ok(gpu.submitted>1));
  const tip=projected(2);
  pointer("down",tip);
  pointer("up",tip);
  assert.deepEqual(selections,[{kind:"node",id:"b"}]);
  fireEvent.contextMenu(canvas,tip);
  assert.equal(menus.length,1);
  const menu=menus[0];
  assert.equal(menu.request.returnFocus,canvas);
  assert.deepEqual(menu.request.anchor,{x:tip.clientX,y:tip.clientY});
  assert.deepEqual(menu.entries.map(entry=>entry.label),["Select b","Fit b"]);
  const before=gpu.camera!.position.clone();
  act(()=>menu.entries[0].run());
  act(()=>menu.entries[1].run());
  assert.equal(selections.length,2);
  assert.ok(gpu.camera!.position.distanceTo(before)>.1);
  canvas.parentElement!.getBoundingClientRect=()=>new DOMRect(5,7,500,400);
  fireEvent.keyDown(canvas,{key:"F10"});
  fireEvent.keyDown(canvas,{key:"x"});
  assert.equal(menus.length,1);
  fireEvent.keyDown(canvas,{key:"F10",shiftKey:true});
  fireEvent.keyDown(canvas,{key:"ContextMenu"});
  assert.deepEqual(menus.slice(1).map(m=>m.request.anchor),[{x:255,y:207},{x:255,y:207}]);
});

test("an active drawing reuses picked nodes and labels without opening a menu or changing selection",async()=>{
  const {canvas,menus,selections}=await mounted();
  click("Draw");
  const tip=projected(2);
  pointer("down",tip);
  pointer("up",tip);
  assert.equal((screen.getByLabelText("Draw Start node") as HTMLSelectElement).value,"b");
  fireEvent.contextMenu(canvas,tip);
  fireEvent.keyDown(canvas,{key:"ContextMenu"});
  assert.deepEqual(menus,[]);
  assert.deepEqual(selections,[]);
  fireEvent.click(labels("node a"));
  assert.equal((screen.getByLabelText("Draw End node") as HTMLSelectElement).value,"a");
  click("Pick start");
  fireEvent.click(labels("node a"));
  assert.equal((screen.getByLabelText("Draw Start node") as HTMLSelectElement).value,"a");
  click("Pick end");
  fireEvent.click(labels("node b"));
  change("Draw Element ID","new-run");
  change("Draw Local Y","0 1 0");
  click("Draw element");
  await waitFor(()=>assert.deepEqual(selections,[{kind:"pipe",id:"new-run"}]));
  assert.ok(screen.queryByRole("form")===null);
  click("Draw");
  fireEvent.click(labels("support fixed"));
  assert.deepEqual(selections.at(-1),{kind:"support",id:"fixed"});
  assert.equal((screen.getByLabelText("Draw Start node") as HTMLSelectElement).value,"");
});

test("camera controls and visibility commands update the submitted scene without editing the model",async()=>{
  const {host,calls}=testHost();
  const {gpu,canvas,selections,menus}=await mounted(host,false);
  fireEvent.click(labels("node b"));
  fireEvent.contextMenu(canvas,projected(2));
  fireEvent.keyDown(canvas,{key:"ContextMenu"});
  assert.equal(menus.length,0);
  for (const [name,back] of [["Front",[0,0,1]],["Side",[1,0,0]],["Top",[0,1,0]],
      ["Iso",[1,1,1]],["Fit",[1,1,1]]] as const) {
    click(name);
    const direction=gpu.camera!.getWorldDirection(new Vector3()).negate();
    assert.ok(direction.distanceTo(new Vector3(...back).normalize())<1e-4,name);
  }
  const original=gpu.camera!.position.clone();
  visibilityCommand("Fit selection");
  assert.ok(gpu.camera!.position.distanceTo(original)>.1);
  const {ViewportResource}=await import("./viewportResource.js");
  const {vi}=await import("./renderer.test.js");
  const visibility=vi.spyOn(ViewportResource.prototype,"setVisibilityPresentation");
  try {
    visibilityCommand("Isolate");
    const dimmed=visibility.mock.calls.at(-1)?.[1];
    assert.ok(dimmed);
    assert.ok(dimmed.has(entityKey({type:"node",id:"a"})));
    assert.ok(!dimmed.has(entityKey({type:"node",id:"b"})));
  } finally { visibility.mockRestore(); }
  visibilityCommand("Hide");
  assert.ok(screen.queryByLabelText("Select node b in drawing")===null);
  visibilityCommand("Fit selection");
  visibilityCommand("Show all");
  assert.ok(labels("node b"));
  width=750;
  fireEvent(window,new Event("resize"));
  assert.equal(gpu.camera!.aspect,1.25);
  fireEvent.wheel(canvas,{deltaY:-90,clientX:300,clientY:225});
  const moved=gpu.camera!.position.clone();
  click("Grid");
  assert.ok(gpu.camera!.position.distanceTo(moved)<1e-6);
  click("Fit");
  assert.ok(gpu.camera!.position.distanceTo(moved)>.01);
  assert.deepEqual(selections,[{kind:"node",id:"b"}]);
  assert.deepEqual(calls.map(c=>c.name),["read_model"]);
});

test("the projected labels show signed components and restore the unmarked model on close",async()=>{
  const {gpu}=await mounted();
  const sent=gpu.submitted;
  click("Show results on model");
  await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
  await waitFor(()=>assert.ok(gpu.submitted>sent));
  const node=()=>labels("node b").textContent!;
  const reaction=()=>labels("support fixed").textContent!;
  assert.match(node(),/UY 0.4 mm/);
  assert.match(node(),/UZ -0.1 mm/);
  assert.doesNotMatch(node(),/UX/);
  assert.match(reaction(),/Fy -1000 N/);
  assert.match(reaction(),/Fz 400 N/);
  assert.match(reaction(),/My -800 N\*m/);
  assert.match(reaction(),/Mz -2000 N\*m/);
  assert.deepEqual([...labels("support fixed").querySelectorAll("span")].map(group=>group.textContent),
    ["Fy -1000 N   Fz 400 N","My -800 N*m   Mz -2000 N*m"]);
  change("Colour by","");
  assert.ok(screen.queryByLabelText("Colour peak at")===null);
  assert.match(node(),/UY 0.4 mm/);
  change("Colour by","global_nodal_displacement_y");
  fireEvent.click(screen.getByLabelText("Support loads"));
  assert.doesNotMatch(reaction(),/Fy/);
  fireEvent.click(screen.getByLabelText("Displaced shape"));
  assert.match(node(),/0.4 mm/);
  assert.doesNotMatch(node(),/UY/);
  change("Colour by","global_nodal_displacement_z");
  await waitFor(()=>assert.match(node(),/-0.1 mm/));
  click("Return to model");
  assert.equal(node(),"b");
  assert.equal(reaction(),"support fixed");
});

test("a covered window submits the newest drawing once when its WebGL context returns",async()=>{
  Object.defineProperty(document,"visibilityState",{configurable:true,value:"hidden"});
  try {
    document.documentElement.dataset.theme="light";
    const sample=cantilever();
    const read: ViewHost={...testHost().host,async send(name,_,expected) {
      assert.equal(name,"read_model");
      return {...sample,revision:expected.model,geometry:{...sample.geometry,revision:expected.model}};
    }};
    const editor=(rev:number)=><Viewport host={read} revision={rev} previews={[]} onSelect={()=>{}}/>;
    const ui=render(editor(4));
    await screen.findByLabelText("Drawing revision");
    assert.equal(revision(),"4");
    const gpu=WebGLRenderer.last;
    const canvas=gpu.domElement;
    const before=gpu.submitted;
    assert.ok(before>0);
    const event=new Event("webglcontextlost",{cancelable:true});
    fireEvent(canvas,event);
    assert.equal(event.defaultPrevented,true);
    assert.equal(revision(),"Waiting");
    await act(async()=>ui.rerender(editor(5)));
    assert.equal(document.querySelector(".drawing")?.getAttribute("aria-busy"),"false");
    assert.equal(revision(),"Waiting");
    assert.equal(gpu.submitted,before);
    fireEvent(canvas,new Event("webglcontextrestored"));
    assert.equal(gpu.submitted,before+1);
    assert.equal(revision(),"5");
  } finally {
    Reflect.deleteProperty(document,"visibilityState");
  }
});

test("an empty model renders a reference plane and reports incomplete coordinates separately",async()=>{
  const empty=fixture(new Map(),[]);
  const host=testHost(readings(empty,{},[])).host;
  const {gpu,ui}=await mounted(host);
  assert.ok(gpu.scene?.getObjectByName("viewport-reference-ground"));
  assert.ok(screen.getByText("Draw a run or enter a layout row"));
  ui.unmount();
  const partial={...empty,geometry:{...empty.geometry,points:[{id:"new",metres:[1,null,3]}]}};
  await mounted(testHost(readings(partial,{},[])).host);
  assert.ok(screen.getByText("1 incomplete"));
  assert.equal(document.querySelectorAll(".figure-labels button").length,0);
});

test("a lost context refuses authoring and menu actions, then paints again on a visible window",async()=>{
  const {canvas,menus,selections,gpu}=await mounted();
  fireEvent.click(labels("node b"));
  const before=gpu.submitted;
  pointer("down",projected(2));
  fireEvent(canvas,new Event("webglcontextlost",{cancelable:true}));
  const point=projected(2);
  pointer("up",point);
  pointer("down",point);
  pointer("move",point);
  pointer("up",point);
  fireEvent.contextMenu(canvas,point);
  fireEvent.keyDown(canvas,{key:"ContextMenu"});
  assert.equal(menus.length,0);
  assert.equal(selections.length,1);
  assert.equal(revision(),"Waiting");
  assert.equal(gpu.submitted,before);
  fireEvent(canvas,new Event("webglcontextrestored"));
  await waitFor(()=>assert.ok(gpu.submitted>before));
  assert.equal(revision(),"4");
});

test("a refused initialisation or failed scene cannot report a revision or accept selections",async()=>{
  const {Drawing}=await import("./display.js");
  const original=Drawing.prototype.show;
  const match=window.matchMedia;
  for(const fault of ["palette","constructor","error","other"]) {
    try {
      if (fault==="palette") themes.remove();
      if (fault==="constructor") window.matchMedia=()=>{throw "unavailable";};
      if (fault==="error") Drawing.prototype.show=()=>{throw Error("Cannot build mesh");};
      if (fault==="other") Drawing.prototype.show=()=>{throw "cannot submit";};
      const menus:CanvasMenu[]=[], selections:SelectionKey[]=[];
      render(<Viewport host={testHost().host} revision={4} selected={{kind:"node",id:"a"}} previews={[]}
        onSelect={s=>{selections.push(s);}} menu={m=>{menus.push(m);}}/>);
      const reason={palette:"Missing light drawing colours.",constructor:"Cannot open the drawing",
        error:"Cannot build mesh",other:"Cannot draw this revision"}[fault];
      await screen.findByText(reason!);
      const surface=document.querySelector(".figure-canvas")!;
      fireEvent.pointerDown(surface);
      fireEvent.pointerMove(surface);
      fireEvent.pointerUp(surface);
      fireEvent.pointerOut(surface);
      fireEvent.keyDown(surface,{key:"ContextMenu"});
      fireEvent.contextMenu(surface);
      assert.equal(revision(),"Waiting");
      assert.equal(selections.length+menus.length,0);
      assert.ok(!surface.querySelector("canvas"));
      click("Fit");
      click("More view controls");
      click("Fit selection");
    } finally {
      Drawing.prototype.show=original;
      window.matchMedia=match;
      if (!themes.isConnected) document.head.append(themes);
      cleanup();
    }
  }
});

test("a changed theme recolours the existing scene and releases its observers on close",async()=>{
  const {gpu,ui,canvas}=await mounted();
  const background=()=> (gpu.scene!.background as Color).getHex();
  const light=background();
  await act(async()=>{document.documentElement.dataset.theme="dark";});
  assert.notEqual(background(),light);
  const saved=background();
  const host=canvas.parentElement!;
  const root=document.documentElement;
  const rules=Array.from(themes.sheet!.cssRules) as CSSStyleRule[];
  const setAutomatic=async(matches:boolean)=>{
    const selector='[data-theme="'+(matches?"dark":"light")+'"]';
    host.style.cssText=rules.find(rule=>rule.selectorText?.includes(selector))!.style.cssText;
    await act(async()=>{
      dark.matches=matches;
      delete root.dataset.theme;
      dark.dispatchEvent(new Event("change"));
    });
  };
  await setAutomatic(false);
  assert.equal(background(),light);
  await setAutomatic(true);
  assert.equal(background(),saved);
  ui.unmount();
  await act(async()=>{root.dataset.theme="light";dark.dispatchEvent(new Event("change"));});
  assert.equal(background(),saved);
});

test("an empty scene reserves no fake revision and a late, unrelated selection cannot open the menu",async()=>{
  const {Drawing}=await import("./display.js");
  const {ViewportSizeWatch}=await import("./viewportSizeWatch.js");
  const host=document.createElement("div");
  host.className="figure-canvas";
  document.documentElement.dataset.theme="light";
  document.body.append(host);
  const shown:number[]=[];
  const scene=Drawing.open(host,new ViewportSizeWatch(),()=>{},r=>shown.push(r));
  try {
    const key={kind:"node",id:"missing"};
    scene.select(key);
    scene.fitCamera("top",["unknown"]);
    await waitFor(()=>assert.ok(WebGLRenderer.last.submitted>0));
    assert.deepEqual(shown,[]);
    assert.equal(scene.hit({clientX:900,clientY:600}),undefined);
    const index=geometry(cantilever());
    const options={hidden:new Set<string>(),grid:true,ghost:false,isolate:null,radii:new Map<string,number>()};
    scene.show(index,{},options);
    await waitFor(()=>assert.deepEqual(shown,[4]));
    const pick=scene.resource.pick;
    try {
      scene.resource.pick=()=>({type:"node",id:"detached"});
      assert.equal(scene.hit({clientX:1,clientY:1}),undefined);
    } finally { scene.resource.pick=pick; }
    scene.show(index,{}, {...options,radii:new Map()});
    await waitFor(()=>assert.deepEqual(shown,[4,4]));
  } finally {
    scene.dispose();
    host.remove();
  }
  const menus:CanvasMenu[]=[];
  render(<Viewport host={testHost().host} revision={4} previews={[]} selected={{kind:"pipe",id:"absent"}}
    onSelect={()=>{}} menu={m=>menus.push(m)}/>);
  const canvas=await screen.findByLabelText("Pipe geometry");
  await waitFor(()=>assert.equal(revision(),"4"));
  fireEvent.keyDown(canvas,{key:"ContextMenu"});
  assert.equal(menus.length,0);
});

test("a left-out support is marked and zero reactions do not create labels for nonzero loads",async()=>{
  for(const excluded of [true,false]) {
    const view=cantilever([record("support_choice","choice",
      {case:"tip-load",support:"fixed",behaviour:excluded?"left_out":"as_designed"})]);
    const source=readings(view,undefined,excluded?[]:components("fixed",[0,0,0,0,0,0]));
    const {ui}=await mounted(testHost(source).host);
    click("Show results on model");
    await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
    assert.equal(labels("support fixed").textContent,excluded?"support fixedLeft out":"support fixed");
    fireEvent.click(screen.getByLabelText("Dim original geometry"));
    ui.unmount();
  }
});

test("a detached scene cannot issue a menu command or finish an input started on the old canvas",async()=>{
  const {PipeViewport}=await import("./PipeViewport.js");
  const {ViewportSizeWatch}=await import("./viewportSizeWatch.js");
  document.documentElement.dataset.theme="light";
  const selected={kind:"node",id:"b"};
  const drawing:{current:import("./display.js").Drawing|null}={current:null};
  let points=0, menus=0;
  render(<PipeViewport index={geometry(cantilever())} overlays={{}} labels={false}
    options={{grid:true,ghost:true,hidden:new Set(),isolate:null,radii:new Map()}}
    drawing={drawing} selected={selected} watch={new ViewportSizeWatch()} onSelect={()=>{}}
    onPoint={()=>{points++;}} menu={()=>{menus++;}}/>);
  await waitFor(()=>assert.equal(revision(),"4"));
  const point=projected(2);
  const canvas=WebGLRenderer.last.domElement;
  const first=drawing.current!;
  pointer("down",point);
  drawing.current=Object.create(first);
  pointer("up",point);
  drawing.current=first;
  pointer("down",point);
  drawing.current=null;
  fireEvent.keyDown(canvas,{key:"ContextMenu"});
  pointer("up",point);
  pointer("down",point);
  pointer("up",point);
  assert.equal(menus,0);
  assert.equal(points,0);
});

test("a person can remove the member axes and keep a chosen camera when the next revision arrives",async()=>{
  document.documentElement.dataset.theme="light";
  const data=cantilever();
  const read:ViewHost={...testHost().host,async send(name,_,expected){
    assert.equal(name,"read_model");
    return {...data,revision:expected.model,geometry:{...data.geometry,revision:expected.model}};
  }};
  const editor=(rev:number)=><Viewport host={read} revision={rev} previews={[]} onSelect={()=>{}}/>;
  const ui=render(editor(4));
  await screen.findByLabelText("Drawing revision");
  await waitFor(()=>assert.equal(revision(),"4"));
  const gpu=WebGLRenderer.last;
  click("More view controls");
  change("Element axes","global");
  const axisCount=()=>{
    let count=0;
    gpu.scene!.traverseVisible(part=>{
      if(part instanceof InstancedMesh && part.name.startsWith("viewport-element-axis-")) count+=part.count;
    });
    return count;
  };
  assert.equal(axisCount(),6);
  change("Element axes","");
  assert.equal(axisCount(),0);
  fireEvent.wheel(gpu.domElement,{deltaY:100,clientX:350,clientY:287});
  const after=gpu.camera!.position.clone();
  width=680;
  fireEvent(window,new Event("resize"));
  assert.ok(gpu.camera!.position.distanceTo(after)<1e-5);
  ui.rerender(editor(5));
  await waitFor(()=>assert.equal(revision(),"5"));
  assert.ok(gpu.camera!.position.distanceTo(after)<1e-5);
});

test("a style read refused after canvas creation releases the renderer and all listeners",async()=>{
  const original=globalThis.getComputedStyle;
  document.documentElement.dataset.theme="light";
  try {
    globalThis.getComputedStyle=(element,...rest)=>{
      if (element.matches(".figure-canvas")) throw Error("Theme read refused");
      return original(element,...rest);
    };
    render(<Viewport host={testHost().host} revision={4} previews={[]} onSelect={()=>{}}/>);
    await screen.findByText("Theme read refused");
    const gpu=WebGLRenderer.last;
    assert.equal(revision(),"Waiting");
    assert.ok(gpu.disposed && gpu.retired && gpu.lost);
    assert.equal(gpu.domElement.isConnected,false);
  } finally {
    globalThis.getComputedStyle=original;
  }
});

test("an incomplete displacement cannot move a label, and absent values supply no colour key or support",async()=>{
  const view=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:1,y:0,z:0}]]),[]);
  const source=readings(view,{a:[0,null,0],b:[0,null,-1]},[]);
  const {host}=testHost(source);
  await mounted(host);
  click("Show results on model");
  await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
  assert.equal(labels("node b").textContent,"b");
  assert.ok(screen.getByText("No readings of this quantity"));
  assert.ok(!screen.queryByLabelText("Colour peak at"));
  assert.ok(!screen.queryByLabelText("Drawing support"));
  assert.ok(screen.getAllByText("No simultaneous signed displacement at a").length>0);
});

test("only a submitted revision can hover or accept one uninterrupted primary gesture",async()=>{
  const {Drawing}=await import("./display.js");
  const {PipeViewport}=await import("./PipeViewport.js");
  const {ViewportSizeWatch}=await import("./viewportSizeWatch.js");
  const original=Drawing.open;
  const drawing:{current:ReturnType<typeof Drawing.open>|null}={current:null};
  const watch=new ViewportSizeWatch();
  const options={hidden:new Set<never>(),grid:true,ghost:false,isolate:null,radii:new Map()};
  let status!:Parameters<typeof Drawing.open>[2], frame!:Parameters<typeof Drawing.open>[3];
  const points:unknown[]=[], hover:unknown[]=[];
  const model=geometry(cantilever());
  const renderAt=(revision:number)=><PipeViewport index={{...model,revision}} options={options}
    overlays={{}} labels={false} drawing={drawing} watch={watch} onSelect={()=>{}}
    onPoint={(_point,key)=>points.push(key)}/>;
  Drawing.open=(host,sizes,notify,submitted)=>{
    status=notify;
    frame=submitted;
    return original(host,sizes,()=>{},()=>{});
  };
  document.documentElement.dataset.theme="light";
  try {
    const ui=render(renderAt(4));
    const view=drawing.current!;
    assert.ok(view);
    const container=view.resource.host;
    const mark=()=>document.querySelector(".figure")!.getAttribute("aria-busy");
    const move=(type:string,x=40,id=1,primary=true,button=0)=>
      pointer(type,{clientX:x,clientY:70},id,primary,button,container);
    view.resource.pick=()=>({type:"node",id:"b"});
    view.resource.setHoverPresentation=key=>{hover.push(key);};
    assert.equal(mark(),"false");
    assert.ok(screen.getByText("Starting 3D view"));
    assert.ok(screen.queryByText("0 incomplete")===null);
    act(()=>status("ready"));
    assert.equal(mark(),"true");
    assert.ok(screen.getByText("Drawing…"));
    move("move");
    move("down");
    assert.deepEqual(hover,[]);
    act(()=>frame(4));
    assert.equal(mark(),"false");
    assert.equal(revision(),"4");
    move("up");
    move("move");
    view.resource.pick=()=>null;
    move("move");
    view.resource.pick=()=>({type:"node",id:"b"});
    move("move");
    move("out");
    const key=entityKey({type:"node",id:"b"});
    assert.deepEqual(hover,[key,null,key,null]);
    move("down"); move("move",72); move("up");
    move("down"); move("out"); move("up");
    move("down"); move("cancel"); move("up");
    move("down",40,1,false); move("up");
    move("down",40,1,true,2); move("up");
    move("down"); move("up",40,9); move("up");
    move("down");
    ui.rerender(renderAt(5));
    assert.equal(mark(),"true");
    assert.equal(revision(),"Waiting");
    assert.ok(screen.getByText("Drawing…"));
    act(()=>frame(5));
    move("up");
    assert.deepEqual(points,[]);
    move("down"); move("up"); move("up");
    assert.deepEqual(points,[{kind:"node",id:"b"}]);
    ui.unmount();
    assert.ok(drawing.current===null);
  } finally { Drawing.open=original; }
});

test("inspection on an earlier solve cannot open the editing menu on the current model",async()=>{
  const {host}=testHost();
  const earlier={...cantilever(),revision:3,current:false,geometry:{...cantilever().geometry,revision:3}};
  const inspect:ViewHost={...host,async send(name,raw,expected){
    if(name==="read_solved_view") return earlier;
    const answer=await host.send(name,raw,expected);
    if(name==="read_view_array") return {...answer as object,identity:earlier,current:false};
    return answer;
  }};
  document.documentElement.dataset.theme="light";
  const menus:CanvasMenu[]=[], selections:SelectionKey[]=[];
  render(<Viewport host={inspect} revision={4} previews={[{solve:earlier.solve,revision:3}]}
    onSelect={entry=>selections.push(entry)} menu={entry=>menus.push(entry)}/>);
  await waitFor(()=>assert.equal(revision(),"4"));
  click("Show results on model");
  await waitFor(()=>assert.equal(revision(),"3"));
  assert.equal(screen.getByLabelText("Drawing results").textContent,"Earlier revision");
  const canvas=WebGLRenderer.last.domElement;
  fireEvent.click(labels("node b"));
  fireEvent.keyDown(canvas,{key:"ContextMenu"});
  fireEvent.contextMenu(canvas,projected(2));
  assert.deepEqual(menus,[]);
  assert.deepEqual(selections,[]);
  click("Return to model");
  await waitFor(()=>assert.equal(revision(),"4"));
  fireEvent.contextMenu(canvas,projected(2));
  assert.equal(menus.length,1);
});

test("a failed frame releases the editor's drawing reference before the component unmounts",async()=>{
  const {PipeViewport}=await import("./PipeViewport.js");
  const {Drawing}=await import("./display.js");
  const {ViewportSizeWatch}=await import("./viewportSizeWatch.js");
  const original=Drawing.prototype.show;
  const drawing:{current:ReturnType<typeof Drawing.open>|null}={current:null};
  document.documentElement.dataset.theme="light";
  try {
    Drawing.prototype.show=()=>{throw Error("Refused geometry");};
    render(<PipeViewport index={geometry(cantilever())} options={{hidden:new Set(),grid:false,
      ghost:false,isolate:null,radii:new Map()}} overlays={{}} watch={new ViewportSizeWatch()} drawing={drawing}
      labels={false} onPoint={()=>{}} onSelect={()=>{}}/>);
    assert.ok(screen.getByText("Refused geometry"));
    assert.ok(WebGLRenderer.last.disposed);
    assert.ok(drawing.current===null);
    assert.equal(revision(),"Waiting");
  } finally {Drawing.prototype.show=original;}
});

test("an outside diameter is used only for its own model and a late conversion cannot repaint a newer one",async()=>{
  const {Drawing}=await import("./display.js");
  const pipe=entityKey({type:"pipe",id:"ab"});
  const calls:{revision:number;value:number;finish:(value:unknown)=>void}[]=[];
  const data=(revision:number)=>{
    const view=cantilever([record("section","size",{outside_diameter:{value:revision*50,unit:"mm"}}),
      record("pipe","ab",{section:"size"})]);
    return {...view,revision,geometry:{...view.geometry,revision}};
  };
  const target:ViewHost={...testHost().host,async send(name,raw,expected){
    if (name==="read_model") return data(expected.model);
    assert.equal(name,"convert_quantities");
    const {items}=JSON.parse(raw);
    assert.deepEqual(items,[{id:"ab",value:expected.model*50,dimension_id:"length",from_unit:"mm",to_unit:"m"}]);
    return new Promise(done=>calls.push({revision:expected.model,value:items[0].value,finish:done}));
  }};
  const complete=async(i:number)=>{
    const call=calls[i];
    await act(async()=>call.finish({items:[{id:"ab",unit:"m",status:"converted",value:call.value/1000}]}));
  };
  const frames:{revision:number;radius:number|undefined}[]=[];
  const original=Drawing.prototype.show;
  Drawing.prototype.show=function(index,layers,options){
    frames.push({revision:index.revision,radius:options.radii.get(pipe)});
    original.call(this,index,layers,options);
  };
  const editor=(rev:number)=><Viewport host={target} revision={rev} previews={[]} onSelect={()=>{}}/>;
  document.documentElement.dataset.theme="light";
  try {
    const ui=render(editor(4));
    await waitFor(()=>assert.equal(revision(),"4"));
    click("More view controls");
    click("Outside diameter");
    await waitFor(()=>assert.equal(calls.length,1));
    assert.equal(frames.at(-1)?.radius,undefined);
    await complete(0);
    assert.deepEqual(frames.at(-1),{revision:4,radius:0.1});
    ui.rerender(editor(5));
    await waitFor(()=>assert.equal(calls.length,2));
    assert.deepEqual(frames.at(-1),{revision:5,radius:undefined});
    assert.ok(screen.getByText("Reading section diameters…"));
    ui.rerender(editor(6));
    await waitFor(()=>assert.equal(calls.length,3));
    assert.deepEqual(calls.map(call=>call.revision),[4,5,6]);
    await complete(2);
    assert.deepEqual(frames.at(-1),{revision:6,radius:0.15});
    await complete(1);
    assert.deepEqual(frames.at(-1),{revision:6,radius:0.15});
    assert.ok(screen.queryByText("Reading section diameters…")===null);
    assert.ok(frames.every(f=>f.radius===undefined || f.radius===f.revision*50/2000));
    if(!screen.queryByRole("button",{name:"Outside diameter"}))fireEvent.click(screen.getByRole("button",{name:/^More view controls/}));
    click("Outside diameter");
    assert.equal(frames.at(-1)?.radius,undefined);
  } finally {Drawing.prototype.show=original;}
});

test("labels clear the fitted clamp, both leaders and both arrows on a folded run",async()=>{
  const points=new Map([["n0",new Vector3()],["n2",new Vector3(1.16,1.08,.8)],["n5",new Vector3(2.56,1.28,2.2)]]);
  const input=fixture(points,[
    {kind:"support",id:"clamp",nodes:{node:"n0"}},
    {kind:"support",id:"hold",nodes:{node:"n5"}},
  ],[record("support","clamp",{node:"n0",family:"anchor"}),record("support","hold",{node:"n5",family:"anchor"})]);
  const model={...input,document:{...input.document,project:record("project","p",{up:"+Z"})}};
  const data=readings(model,{n0:[0,0,0],n2:[0,.1,0],n5:[0,0,0]},[
    ...components("clamp",[-26,-730,461,531,-281,-436]),...components("hold",[566,-278,704,102,217,-43]),
  ]);
  const {gpu}=await mounted(testHost(data).host);
  click("Show results on model");
  await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
  change("Drawing support","clamp");
  const before=gpu.submitted;
  click("Fit load arrows");
  await waitFor(()=>assert.ok(gpu.submitted>before));
  assert.ok(gpu.scene!.getObjectByName("support-attachment"));
  const clamp=labels("support clamp");
  assert.equal(clamp.style.visibility,"visible");
  assert.equal(clamp.querySelector("b")!.textContent,"support clamp · node n0");
  const visible=[...document.querySelectorAll<HTMLElement>(".figure-labels button")]
    .filter(label=>label.style.visibility==="visible");
  const origin=createRenderTransform(geometry(model).geometryBounds).origin;
  const anchor=new Vector3().sub(origin).project(gpu.camera!);
  const check=(point:Vector3)=>{
    const x=(point.x+1)*width/2,y=(1-point.y)*height/2;
    for(const label of visible) {
      const [left,top]=label.style.transform.match(/-?\d+/g)!.map(Number);
      assert.ok(x<left || x>left+label.offsetWidth || y<top || y>top+label.offsetHeight,label.textContent!);
    }
  };
  for (const part of ["force-shaft","moment-head"]) {
    const mesh=gpu.scene!.getObjectByName("viewport-reaction-"+part) as InstancedMesh;
    const pose=mesh.matrix.clone();
    mesh.getMatrixAt(0,pose);
    const end=new Vector3(0,part==="force-shaft"?-.5:.5,0).applyMatrix4(pose).project(gpu.camera!);
    for(let i=0;i<=20;i++) check(anchor.clone().lerp(end,i/20));
  }
});

test("Show all restores the other loads after a profile with nothing hidden or isolated",async()=>{
  const input=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}]]),[
    {kind:"pipe",id:"ab",nodes:{from_node:"a",to_node:"b"}},
    {kind:"support",id:"left",nodes:{node:"a"}},
    {kind:"support",id:"right",nodes:{node:"b"}},
  ],[record("support","left",{node:"a",family:"anchor"}),record("support","right",{node:"b",family:"anchor"})]);
  const {host,calls}=testHost(readings(input,undefined,[
    ...components("left",[0,2,0,0,0,-4]),...components("right",[0,-3,0,0,0,2]),
  ]));
  const {gpu,selections}=await mounted(host);
  click("Show results on model");
  await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
  const before=calls.length;
  const owners=(name:string)=>gpu.scene!.getObjectByName(name)!.userData.instanceEntityKeys.map(
    (key:string)=>JSON.parse(key)[1]);
  const lines=()=>gpu.scene!.getObjectsByProperty("name","support-attachment").length;
  assert.deepEqual(owners("viewport-reaction-force-head"),["left","right"]);
  click("Fit load arrows");
  const pose=gpu.camera!.position.clone();
  assert.equal(lines(),1);
  assert.deepEqual(owners("symbol-anchor-dimmed"),["right"]);
  assert.deepEqual(owners("viewport-reaction-force-head-dimmed"),["right"]);
  fireEvent.click(screen.getByRole("button",{name:/^More view controls/}));
  const frame=gpu.submitted;
  Object.defineProperty(document,"visibilityState",{value:"hidden",configurable:true});
  try {
    click("Show all");
    assert.ok(gpu.submitted>frame);
  } finally {
    Reflect.deleteProperty(document,"visibilityState");
  }
  assert.equal(lines(),0);
  assert.deepEqual(owners("symbol-anchor-dimmed"),[]);
  assert.deepEqual(owners("viewport-reaction-force-head-dimmed"),[]);
  assert.deepEqual(owners("viewport-reaction-force-head"),["left","right"]);
  assert.ok(gpu.camera!.position.equals(pose));
  assert.equal(calls.length,before);
  assert.deepEqual(selections,[]);
});

test("fit load arrows faces the signed vectors and never edits, resolves or borrows a zero direction",async()=>{
  const up=new Vector3(0,0,1);
  const data=cantilever();
  const view={...data,document:{...data.document,project:record("project","p",{up:"+Z"})}};
  for(const values of [
    [3,-4,5,6,7,-8],[0,0,-2,0,0,0],[0,0,0,0,9,0],[1,1,0,-2,-2,0],[1,0,0,0,1,0],
    [0,0,0,0,0,0],[0,null,3,null,0,0],
  ]){
    const {host,calls}=testHost(readings(view,undefined,components("fixed",values)));
    const {gpu,selections,ui}=await mounted(host);
    click("Show results on model");
    await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
    const vectors=[values.slice(0,3),values.slice(3)].filter(row=>row.some(Boolean)&&!row.includes(null));
    const before=calls.length;
    if(vectors.length) {
      click("Fit load arrows");
      const camera=gpu.camera!;
      const normal=camera.getWorldDirection(new Vector3());
      assert.ok(camera.up.equals(up));
      const anchor=new Vector3(-1,0,0);
      assert.ok(normal.dot(anchor)<.00001);
      const center=anchor.clone().project(camera);
      assert.ok(Math.hypot(center.x,center.y)<.001);
      for(const row of vectors) {
        const direction=new Vector3().fromArray(row as number[]).normalize();
        assert.ok(Math.abs(normal.dot(direction))<.00001,JSON.stringify({values,normal,direction}));
        for (const sign of [1,-1]) {
          const p=anchor.clone().addScaledVector(direction,sign*1.68).project(camera);
          assert.ok(Math.max(Math.abs(p.x),Math.abs(p.y))<.91);
        }
      }
      click("Front");
      assert.ok(camera.getWorldDirection(new Vector3()).distanceTo(new Vector3(0,1,0))<1e-6);
      fireEvent.click(screen.getByLabelText("Support loads"));
    }
    assert.equal(screen.queryAllByRole("button",{name:"Fit load arrows"}).length,0);
    assert.equal(calls.length,before);
    assert.deepEqual(selections,[]);
    ui.unmount();
  }
});

function selectedMarker() {
  const gpu=WebGLRenderer.last;
  const group=gpu.scene!.getObjectByName("viewport-selected-authored-primitives")!;
  assert.ok(group.visible);
  const marks=group.children[1] as import("three").Points;
  assert.equal(marks.geometry.drawRange.count,1);
  const position=new Vector3().fromBufferAttribute(marks.geometry.getAttribute("position"),0);
  const p=position.clone().project(gpu.camera!);
  assert.ok(Math.max(Math.abs(p.x),Math.abs(p.y),Math.abs(p.z))<=1,JSON.stringify(p));
  return {position,load:marks.geometry.getAttribute("isLoad").getX(0)};
}

function visibilityCommand(command:string) {
  if (!screen.queryByRole("button",{name:command})) {
    fireEvent.click(screen.getByRole("button",{name:/^More view controls/}));
  }
  click(command);
}

test("an outside selection reveals its own attachment, preserves other hides and leaves manual navigation alone",async()=>{
  document.documentElement.dataset.theme="light";
  const model=fixture(new Map([["start",{x:0,y:0,z:0}],["middle",{x:10,y:0,z:0}],["end",{x:100,y:0,z:0}]]),[
    {kind:"support",id:"rest",nodes:{node:"end"}},
    {kind:"point_load",id:"force",nodes:{node:"end"}},
    {kind:"occasional_load",id:"pulse",nodes:{node:"end"}},
    {kind:"valve",id:"v",nodes:{from_node:"middle",to_node:"end"}},
  ],[record("support","rest",{node:"end",family:"anchor"})]);
  const {host,calls}=testHost(readings(model));
  const picks:SelectionKey[]=[];
  const display=(selected:SelectionKey,locate?:{key:SelectionKey})=><Viewport host={host} revision={4}
    selected={{...selected}} locate={locate} onSelect={p=>picks.push(p)} previews={[]}/>;
  const start={kind:"node",id:"start"}, end={kind:"node",id:"end"};
  const ui=render(display(start));
  await waitFor(()=>assert.equal(revision(),"4"));
  const gpu=WebGLRenderer.last, camera=gpu.camera!;
  click("Front");
  visibilityCommand("Fit selection");
  visibilityCommand("Isolate");
  ui.rerender(display({kind:"node",id:"middle"}));
  visibilityCommand("Hide");
  ui.rerender(display(end));
  visibilityCommand("Hide");
  assert.ok(!screen.queryByLabelText("Select support rest in drawing"));
  assert.ok(new Vector3(50,0,0).project(camera).x>1);
  const request={key:{kind:"support",id:"rest"}};
  ui.rerender(display(request.key,request));
  assert.ok(selectedMarker().position.distanceTo(new Vector3(50,-.26,0))<1e-6);
  assert.equal(labels("support rest").getAttribute("aria-pressed"),"true");
  assert.ok(!screen.queryByLabelText("Select node middle in drawing"));
  assert.deepEqual(gpu.scene!.getObjectByName("symbol-anchor")!.userData.instanceEntityKeys,['["support","rest"]']);
  assert.ok(camera.getWorldDirection(new Vector3()).distanceTo(new Vector3(0,0,-1))<1e-6);
  fireEvent.wheel(gpu.domElement,{deltaY:130,clientX:410,clientY:300});
  const here=camera.position.clone();
  ui.rerender(display(request.key,{...request}));
  assert.ok(camera.position.equals(here),"a visible selection should preserve the camera");
  const next={...request};
  ui.rerender(display(request.key,next));
  visibilityCommand("Hide");
  ui.rerender(display(request.key,next));
  assert.ok(!screen.queryByLabelText("Select support rest in drawing"));
  ui.rerender(display(start));
  visibilityCommand("Fit selection");
  fireEvent.wheel(gpu.domElement,{deltaY:-100,clientX:410,clientY:300});
  const away=camera.position.clone();
  ui.rerender(display(request.key));
  assert.ok(camera.position.equals(away),"an ordinary pick cannot refit");
  ui.rerender(display(request.key,{...request}));
  assert.ok(camera.position.distanceTo(away)>90);
  const load={kind:"point_load",id:"force"};
  ui.rerender(display(load,{key:load}));
  assert.deepEqual(selectedMarker(),{position:new Vector3(50,0,0),load:1});
  assert.equal(labels("point_load force").getAttribute("aria-pressed"),"true");
  assert.equal(labels("node end").getAttribute("aria-pressed"),"false");
  pointer("down",{clientX:450,clientY:300});
  pointer("up",{clientX:450,clientY:300});
  assert.deepEqual(picks,[end]);
  const pulse={kind:"occasional_load",id:"pulse"};
  ui.rerender(display(pulse,{key:pulse}));
  assert.deepEqual(selectedMarker(),{position:new Vector3(50,0,0),load:1});
  assert.equal(labels("occasional_load pulse").getAttribute("aria-pressed"),"true");
  assert.equal(screen.queryByLabelText("Select point_load force in drawing"),null);
  const valve={kind:"valve",id:"v"};
  ui.rerender(display(valve,{key:valve}));
  assert.deepEqual(selectedMarker(),{position:new Vector3(5,0,0),load:0});
  assert.equal(labels("valve v").getAttribute("aria-pressed"),"true");
  assert.deepEqual(calls.map(c=>c.name),["read_model"]);
});

test("a record chosen elsewhere keeps the quantity on the current model and leaves an earlier solve",async()=>{
  const source=readings();
  for (const current of [true,false]) {
    const view={...source.view,current};
    const open=current ? 4 : 5;
    const live={...view,revision:open,current:true,geometry:{...view.geometry,revision:open}};
    const host:ViewHost={offered:testHost().host.offered,async send(name,request){
      if (name==="read_model") return live;
      if (name==="read_solved_view") return view;
      return {...source.arrays.get(JSON.parse(request).kind),current};
    }};
    const node={kind:"node",id:"b"}, pipe={kind:"pipe",id:"ab"};
    const reading={ordinal:1,kind:"global_nodal_displacement_z",quantity:"Displacement Z",value:"-0.1 mm",
      frame:"global",component:"nodal_displacement_z",station:"node"};
    const display=(selected:SelectionKey,locate:Locate)=><Viewport host={host} revision={open} previews={[view]}
      selected={selected} onSelect={()=>{}} locate={locate}/>;
    document.documentElement.dataset.theme="light";
    const ui=render(display(node,{key:node,basis,source:view,reading}));
    assert.equal((await screen.findByLabelText("Table reading")).textContent,"-0.1 mm");
    await waitFor(()=>assert.equal(revision(),"4"));
    const {camera,domElement}=WebGLRenderer.last;
    fireEvent.wheel(domElement,{deltaY:-2000,clientX:450,clientY:300});
    const near=camera!.position.clone();
    ui.rerender(display(pipe,{key:pipe}));
    await waitFor(()=>assert.equal(revision(),String(open)));
    assert.equal(labels("pipe ab").getAttribute("aria-pressed"),"true");
    assert.ok(!screen.queryByLabelText("Table reading"));
    assert.ok(!screen.queryByRole("alert"));
    if (current) {
      assert.ok(camera!.position.distanceTo(near)>.1,"the chosen pipe must come into view");
      assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision");
      assert.equal((screen.getByLabelText("Colour by") as HTMLSelectElement).value,reading.kind);
    } else assert.ok(!screen.queryByLabelText("Drawing results"));
    ui.unmount();
  }
});

test("the selected end keeps its own signed reading when the other end supplies the colour peak",async()=>{
  document.documentElement.dataset.theme="light";
  const kind="element_local_axial_force";
  const key={kind:"pipe",id:"ab"};
  const data=readings();
  const arrays=new Map(data.arrays);
  arrays.set(kind,array("member",["end_i","end_j"].map((location,i)=>
    reading(location,kind,"ab",i ? 958 : -958,"N",{location,component:"axial_force",basis:"computed",
      coordinate_system:"element_local",sign_convention:"end action"}))));
  const {host}=testHost({...data,arrays});
  function display(station:string,value:string) {
    const reading={kind,quantity:"Axial force",value,station,component:"axial_force",frame:"element_local"};
    return <Viewport host={host} revision={4} previews={[identity]} selected={key}
      locate={{key,source:identity,basis,reading}} onSelect={()=>{}}/>;
  }
  const ui=render(display("end_j","958.000 N"));
  await screen.findByText("Axial force · load_case:tip-load");
  const label=()=>labels("pipe ab");
  await waitFor(()=>assert.equal(label().style.visibility,"visible"));
  assert.equal(screen.getByLabelText("Table reading").textContent,"958.000 N");
  assert.equal(label().textContent,"pipe ab · End j958.000 N");
  const atJ=label().style.transform;
  assert.ok(screen.getByText("|-958 N|"));
  ui.rerender(display("end_i","-958.000 N"));
  assert.equal(label().textContent,"pipe ab · End i-958.000 N");
  assert.notEqual(label().style.transform,atJ);
  assert.ok(screen.getByText("|-958 N|"));
  change("Colour by","global_nodal_displacement_y");
  assert.equal(screen.queryByLabelText("Table reading"),null);
  assert.equal(label().textContent,"pipe ab");
});

test("a units refresh updates only the linked row and cannot restore a cleared reading or move the camera",async()=>{
  document.documentElement.dataset.theme="light";
  const {host}=testHost();
  const key={kind:"node",id:"b"};
  const reading={ordinal:1,kind:"global_nodal_displacement_y",quantity:"Displacement Y",value:"0.4 mm",
    station:"node",component:"nodal_displacement_y",frame:"global"};
  const display=(update:Partial<Locate>={})=><Viewport host={host} revision={4} previews={[identity]} selected={key}
    locate={{key,source:identity,basis,reading,...update}} onSelect={()=>assert.fail("selection changed")}/>;
  const ui=render(display());
  await screen.findByLabelText("Table reading");
  await waitFor(()=>assert.equal(revision(),"4"));
  const si={refresh:true,reading:{...reading,value:"0.0004 m"}};
  for (const source of [{...identity,solve:"other"},{...identity,state:"other"},{...identity,revision:3}]) {
    ui.rerender(display({...si,source}));
    assert.equal(screen.getByLabelText("Table reading").textContent,"0.4 mm");
  }
  ui.rerender(display({...si,reading:{...si.reading,ordinal:0}}));
  assert.equal(screen.getByLabelText("Table reading").textContent,"0.4 mm");
  click("Fit load arrows");
  const active=WebGLRenderer.last.camera!.position.clone();
  ui.rerender(display(si));
  assert.ok(WebGLRenderer.last.camera!.position.equals(active));
  assert.ok(WebGLRenderer.last.scene!.getObjectByName("support-attachment"));
  assert.equal(labels("node b").textContent,"bUY 0.0004 m");
  ui.rerender(display({refresh:true}));
  assert.equal(labels("node b").textContent,"bUY 0.4 mm");
  change("Colour by","");
  click("Fit load arrows");
  const gpu=WebGLRenderer.last;
  const pose=gpu.camera!.position.clone();
  assert.ok(gpu.scene!.getObjectByName("support-attachment"));
  ui.rerender(display(si));
  assert.ok(!screen.queryByLabelText("Table reading"));
  assert.ok(gpu.scene!.getObjectByName("support-attachment"));
  assert.ok(gpu.camera!.position.equals(pose));
  ui.rerender(display({reading:si.reading}));
  assert.equal(screen.getByLabelText("Table reading").textContent,"0.0004 m");
  assert.ok(!gpu.scene!.getObjectByName("support-attachment"));
  ui.rerender(display({refresh:true,reading:undefined}));
  assert.ok(!screen.queryByLabelText("Table reading"));
  assert.equal(labels("node b").getAttribute("aria-pressed"),"true");
  assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision");
  ui.rerender(display(si));
  assert.ok(!screen.queryByLabelText("Table reading"));
});

for (const discard of [false,true]) for (const si of [false,true]) {
  test(`return to the ${si ? "SI" : "stored"} reading after ${discard ? "discarding" : "leaving"} an earlier solve`,async()=>{
    document.documentElement.dataset.theme="light";
    const key={kind:"support",id:"fixed"};
    function sample(solve:string,revision:number,node:string,moment:number) {
      const model=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}]]),[
        {kind:"pipe",id:"span",nodes:{from_node:"a",to_node:"b"}},{...key,nodes:{node}},
      ],[record("support","fixed",{family:"anchor",node})],revision);
      const view={...model,solve,state:"state-"+solve,current:revision===2};
      return readings(view,{a:[0,0,0],b:[0,0,0]},components(key.id,[0,-150,0,0,0,moment]));
    }
    const earlier=sample("A",1,"a",-240), current=sample("B",2,"b",60);
    const host:ViewHost={offered:testHost().host.offered,async send(name,raw){
      if (name==="read_model") return current.view;
      const {solve,kind}=JSON.parse(raw);
      const data=solve==="A" ? earlier : current;
      if (name==="read_solved_view") return data.view;
      assert.equal(name,"read_view_array");
      return {...data.arrays.get(kind),identity:data.view,current:data.view.current};
    }};
    const reading={ordinal:5,kind:reactionKind,quantity:"Support reaction component",component:"Mz",
      station:"node",frame:"global",value:"60 N*m"};
    const live={source:current.view,key,basis,reading};
    const display=(locate:Locate,removed=false)=><Viewport host={host} revision={2} selected={key} locate={locate}
      previews={removed ? [current.view] : [current.view,earlier.view]} onSelect={()=>assert.fail("selection changed")}/>;
    async function check(current:boolean) {
      const node=current ? "b" : "a", value=current ? "60 N*m" : "-240 N*m";
      await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,
        current ? "Current revision" : "Earlier revision"));
      await waitFor(()=>assert.equal(revision(),current ? "2" : "1"));
      assert.equal((screen.getByLabelText("Drawing solve") as HTMLSelectElement).value,current ? "B" : "A");
      assert.ok(screen.getByText(current ? "state-B" : "state-A"));
      assert.ok(!screen.queryByText(current ? "state-A" : "state-B"));
      assert.equal(screen.getByLabelText("Table reading").textContent,value);
      assert.equal(screen.getByLabelText("3D Mz").textContent,value);
      assert.equal(screen.getByLabelText("Reaction node").textContent,node);
      assert.equal(labels("support fixed").textContent,"support fixed · node "+node+"Mz "+value);
      assert.ok(selectedMarker().position.distanceTo(new Vector3(current ? 1 : -1,-.26,0))<1e-6);
    }
    const ui=render(display(live));
    await check(true);
    const retained=si ? {...live,refresh:true} : live;
    if (si) {
      ui.rerender(display(retained));
      await check(true);
    }
    ui.rerender(display({source:earlier.view,key,basis,reading:{...reading,value:"-240 N*m"}}));
    await check(false);
    // Why: A non-drawable earlier row and a discarded preview both expose the retained live request.
    ui.rerender(display(retained,discard));
    await check(true);
  });
}

test("a new result at a node without displacement rows never borrows another node's readings",async()=>{
  document.documentElement.dataset.theme="light";
  const {host}=testHost(readings(cantilever(),{b:[0,.4,-.1]}));
  const reading={kind:"paired_displacement",quantity:"Trial displacement",value:"4.25000 mm",
    component:"y",frame:"global",station:"node"};
  const choose=(id:string)=>{
    const key={kind:"node",id};
    return <Viewport host={host} revision={4} previews={[identity]} selected={key}
      locate={{key,source:identity,basis,reading}} onSelect={()=>{}}/>;
  };
  const ui=render(choose("a"));
  await screen.findByLabelText("Table reading");
  await waitFor(()=>assert.equal(revision(),"4"));
  for (const id of ["a","b","a"]) {
    ui.rerender(choose(id));
    assert.equal(labels("node "+id).getAttribute("aria-pressed"),"true");
    assert.equal((screen.getByLabelText("Drawing node") as HTMLSelectElement).value,id);
    assert.equal(screen.getByLabelText("3D UY").textContent,id==="a" ? "Unavailable" : "0.4 mm");
    assert.equal(screen.getByLabelText("Table reading").textContent,"4.25000 mm");
  }
});

test("a chosen node or support shows that table component with its displayed units, including zero",async()=>{
  document.documentElement.dataset.theme="light";
  const {host}=testHost();
  for (const [key,kind,component,value,expected] of [
    [{kind:"node",id:"b"},"global_nodal_displacement_y","nodal_displacement_y","0.000400000 m","UY 0.000400000 m"],
    [{kind:"support",id:"fixed"},"support_reaction_component_v2","Fx","0.00000 N","Fx 0.00000 N"],
  ] as const) {
    const reading={kind,quantity:"Global component",value,station:"node",component,frame:"global"};
    const ui=render(<Viewport host={host} revision={4} previews={[identity]} selected={key}
      locate={{key,source:identity,basis,reading}} onSelect={()=>{}}/>);
    await waitFor(()=>assert.equal(revision(),"4"));
    const target=labels(key.kind+" "+key.id);
    assert.deepEqual([...target.querySelectorAll("span")].map(item=>item.textContent),[expected]);
    assert.equal(screen.getByLabelText("3D Fy").textContent,"-1000 N");
    assert.equal(screen.getByLabelText("3D UY").textContent,"0.4 mm");
    ui.unmount();
  }
});

test("a result goes to the original case and support after a move or deletion, with the draft paused",async()=>{
  document.documentElement.dataset.theme="light";
  const solved=cantilever([record("case","first")]);
  const source={solve:"older",revision:3,state:"old-state"};
  const previous={...solved,...source,current:false,geometry:{...solved.geometry,revision:3}};
  const key={kind:"support",id:"fixed"};
  const {host}=testHost();
  for (const moved of [true,false]) {
    const live=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}]]),
      moved ? [{...key,nodes:{node:"b"}}] : []);
    const read:ViewHost={...host,async send(name,raw,expected){
      assert.equal(expected.model,4);
      if (name==="read_model") return live;
      const args=JSON.parse(raw);
      if (name==="read_solved_view") {
        assert.deepEqual(args,{solve:"older",revision:3});
        return previous;
      }
      assert.equal(name,"read_view_array");
      assert.equal(args.basis.ref_id,"tip-load");
      return {...await host.send(name,raw,expected) as object,identity:source,current:false};
    }};
    const locate={source,key,basis:{ref_type:"load_case",ref_id:"tip-load"}};
    const selections:SelectionKey[]=[];
    let returns=0;
    const display=(historical:boolean)=><Viewport host={read} revision={4} previews={[source]}
      selected={historical ? undefined : {kind:"node",id:"b"}} onSelect={k=>selections.push(k)}
      locate={historical ? locate : undefined} onReturnToModel={()=>returns++}/>;
    const ui=render(display(false));
    await waitFor(()=>assert.equal(revision(),"4"));
    click("Draw");
    change("Draw Element ID","unfinished");
    ui.rerender(display(true));
    await waitFor(()=>assert.equal(revision(),"3"));
    assert.equal((screen.getByLabelText("Drawing case") as HTMLSelectElement).value,"load_case:tip-load");
    assert.equal(screen.getByLabelText("Reaction node").textContent,"a");
    assert.equal(screen.getByLabelText("3D Fy").textContent,"-1000 N");
    assert.ok(screen.getByText(source.state));
    assert.ok(!screen.queryByLabelText("Draw Element ID"));
    assert.ok(selectedMarker().position.distanceTo(new Vector3(-1,-.26,0))<1e-6);
    fireEvent.click(labels("node b"));
    assert.equal(labels("node b").getAttribute("aria-pressed"),"true");
    assert.ok(!screen.queryByRole("alert"));
    ui.rerender(display(true));
    assert.equal(labels("node b").getAttribute("aria-pressed"),"true");
    click("Return to model");
    assert.equal(returns,1);
    ui.rerender(display(false));
    await waitFor(()=>assert.equal(revision(),"4"));
    assert.equal((screen.getByLabelText("Draw Element ID") as HTMLInputElement).value,"unfinished");
    assert.equal(labels("node b").getAttribute("aria-pressed"),"true");
    assert.equal(!!screen.queryByLabelText("Select support fixed in drawing"),moved);
    assert.deepEqual(selections,[]);
    ui.unmount();
  }
});

test("a late solved response cannot take over a newer result or mark a current item during the read",async()=>{
  document.documentElement.dataset.theme="light";
  const {host}=testHost();
  const current={revision:4,solve:"preview-1",state:"invented"};
  const previous={revision:3,solve:"earlier",state:"earlier-state"};
  const key={kind:"support",id:"fixed"};
  const tip={kind:"node",id:"b"};
  const old=cantilever();
  let release!:(value:unknown)=>void;
  const pending=new Promise(resolve=>{release=resolve;});
  const read:ViewHost={...host,async send(name,raw,expected){
    if (JSON.parse(raw).solve===previous.solve && name==="read_solved_view") return pending;
    return host.send(name,raw,expected);
  }};
  const display=(source:typeof current,target:SelectionKey)=><Viewport host={read} revision={4}
    previews={[current,previous]} locate={{source,key:target}} selected={source===current ? target : undefined}
    onSelect={()=>assert.fail("Programmatic navigation must not emit a selection")}/>;
  const ui=render(display(previous,key));
  await screen.findByText("Reading solved geometry…");
  assert.ok(!screen.queryByLabelText("Select support fixed in drawing"));
  ui.rerender(display(current,tip));
  await waitFor(()=>assert.equal(revision(),"4"));
  assert.equal(labels("node b").getAttribute("aria-pressed"),"true");
  await act(async()=>release({...old,...previous,current:false,geometry:{...old.geometry,revision:3}}));
  assert.equal(revision(),"4");
  assert.equal(labels("node b").getAttribute("aria-pressed"),"true");
  assert.equal(labels("support fixed").getAttribute("aria-pressed"),"false");
  click("Fit load arrows");
  const gpu=WebGLRenderer.last;
  assert.ok(gpu.scene!.getObjectByName("support-attachment"));
  const pose=gpu.camera!.position.clone();
  const locate={source:current,key:tip};
  const same=()=><Viewport host={read} revision={4} previews={[current]} selected={{...tip}} locate={locate} onSelect={()=>{}}/>;
  ui.rerender(same());
  assert.ok(!gpu.scene!.getObjectByName("support-attachment"));
  click("Fit load arrows");
  ui.rerender(same());
  assert.ok(gpu.scene!.getObjectByName("support-attachment"));
  assert.ok(gpu.camera!.position.equals(pose));
});

test("a missing key or inconsistent solve, revision, state or case never highlights the current namesake",async()=>{
  document.documentElement.dataset.theme="light";
  const {host}=testHost();
  const source={revision:3,solve:"earlier",state:"old"};
  const key={kind:"support",id:"fixed"};
  const solved=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}]]),[],[],3);
  for (const [fault,reason] of [
    ["solve",/solve and geometry/],["revision",/solve and geometry/],["state",/model states/],
    ["missing",/No drawing location for support fixed in revision 3/],["case",/no selected case/],
    ["preview",/unavailable at this revision/],["current",/open model belong to different states/],
  ] as const) {
    const read:ViewHost={...host,async send(name,raw,expected) {
      if(name==="read_solved_view") return {...solved,...source,current:false,[fault]:"wrong"};
      const answer=await host.send(name,raw,expected);
      if(name==="read_view_array") return {...answer as object,identity:source,current:false,entries:[]};
      return answer;
    }};
    const wanted=fault==="current" ? {...source,revision:4} : source;
    const locate={key,source:wanted,basis:fault==="case" ? {ref_type:"load_case",ref_id:"gone"} : undefined};
    const ui=render(<Viewport host={read} revision={4} previews={fault==="preview" ? [] : [wanted]}
      locate={locate} selected={fault==="current" ? key : undefined} onSelect={()=>assert.fail()}/>);
    await waitFor(()=>assert.ok(screen.queryAllByRole("alert").some(a=>reason.test(a.textContent!)),fault));
    assert.ok(!screen.queryByLabelText("Select support fixed in drawing"));
    if (fault==="missing") {
      await waitFor(()=>assert.equal(revision(),"3"));
      assert.equal(document.querySelectorAll('.figure-labels [aria-pressed="true"]').length,0);
    } else assert.equal(revision(),"Waiting");
    click("Return to model");
    await waitFor(()=>assert.equal(revision(),"4"));
    assert.ok(labels("support fixed"));
    ui.unmount();
  }
});

type Declaration=Omit<ViewQuantity,"basis"|"quantity"|"count"> & {label:string};
const folder="../../crates/results/kinds/";
const declarations=readdirSync(folder).filter(name=>name.endsWith(".json"))
  .map(name=>JSON.parse(readFileSync(folder+name,"utf8")) as Declaration);
const places:Record<string,string>={node:"b",support:"fixed",member:"elbow",connector:"joint",case:"solver"};

test("every declared result can be chosen in the drawing and each one with a place is coloured there",async()=>{
  const view=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}],["c",{x:4,y:2,z:0}]]),[
    {kind:"expansion_joint",id:"joint",nodes:{from_node:"a",to_node:"b"}},
    {kind:"bend",id:"elbow",nodes:{from_node:"b",to_node:"c"}},
    {kind:"support",id:"fixed",nodes:{node:"a"}},
  ],[record("support","fixed",{family:"anchor",node:"a"})]);
  const arrays=new Map<string,ViewArray>();
  const quantities=declarations.map((d):ViewQuantity=>{
    const {kind,label,units,place,combine,sign,axes,section}=d;
    assert.ok(Object.hasOwn(places,place),"No drawing place for "+kind+" at a "+place);
    const [unit]=Object.keys(units);
    const entry=reading("row-"+kind,kind,places[place],1,unit,{component:kind===reactionKind ? "Fy" : "value",coordinate_system:axes,
      location:kind==="curved_bend_macro_element_review" ? places.member : "midspan",basis:"solved",sign_convention:sign});
    arrays.set(kind,{...array(place,[entry],label),combine,sign});
    return {basis,kind,quantity:label,units,place,axes,section,sign,combine,count:1};
  });
  const {host}=testHost({view:{...view,quantities},basis,arrays});
  const {gpu}=await mounted(host);
  click("Show results on model");
  await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision"));
  const offered=Array.from((screen.getByLabelText("Colour by") as HTMLSelectElement).options,o=>o.value).filter(Boolean);
  assert.deepEqual(offered.sort(),declarations.map(d=>d.kind).sort());
  function drawn(place:string) {
    const type=(place==="node" || place==="support" ? place : "component") as EntityRef["type"];
    const key=entityKey({type,id:places[place]});
    const shades:number[]=[];
    gpu.scene!.traverse(mesh=>{
      if (!(mesh instanceof InstancedMesh) || mesh.name.startsWith("viewport-")) return;
      const slot=mesh.userData.instanceEntityKeys?.indexOf(key) ?? -1;
      if (slot<0) return;
      const shade=new Color();
      mesh.getColorAt(slot,shade);
      shades.push(shade.getHex());
    });
    return [...new Set(shades)];
  }
  for (const {kind,place,combine} of declarations) {
    change("Colour by",kind);
    await waitFor(()=>{
      assert.equal(screen.queryByRole("alert")?.textContent,undefined,kind);
      assert.equal(document.querySelector(".drawing-key")?.getAttribute("data-id"),"row-"+kind,kind);
    });
    assert.equal(screen.getByLabelText("Drawing results").textContent,"Current revision",kind);
    assert.equal(screen.getByLabelText("Drawing entity").textContent,places[place],kind);
    if (place==="case") {
      assert.ok(!document.querySelector(".drawing-key .colour-scale"),kind);
      continue;
    }
    const expected=combine==="state" ? viewportTokenColour("light","cat.2").hex : resultScaleHex("light",1);
    await waitFor(()=>assert.deepEqual(drawn(place),[expected],kind));
    change("Colour by","");
    await waitFor(()=>assert.ok(!drawn(place).includes(expected),kind+" keeps its colour"));
  }
});

for (const exit of ["Return to model","History filter or units"]) {
  test(exit+" restores a live SI reading after inspecting a recorded solve",async()=>{
    document.documentElement.dataset.theme="light";
    const {host}=testHost();
    const key={kind:"node",id:"b"};
    const reading={ordinal:1,kind:"global_nodal_displacement_y",quantity:"Displacement Y",
      value:"0.4 mm",station:"node",component:"nodal_displacement_y",frame:"global"};
    const stored={key,source:identity,basis,reading};
    const si={...stored,refresh:true,reading:{...reading,value:"0.0004 m"}};
    const saved={...identity,solve:"saved",state:"recorded-state"};
    const source=readings();
    const group=async(kind:string)=>({...source.arrays.get(kind)!,identity:saved,current:false});
    const initial=await group(reactionKind);
    const {ordinal,row}=initial.entries[5];
    const history:Locate={key:{kind:"support",id:"fixed"},source:saved,basis,
      recorded:{windowKey:1,openedAt:4,projectRevision:4,ordinal,id:row.id,initial,group,
        view:{...source.view,...saved,current:false}},
      reading:{ordinal,row,kind:row.kind,quantity:initial.quantity,value:"-2000 N*m",station:"node",
        component:"Mz",frame:"global",sign:initial.sign}};
    function Trial() {
      const [request,locate]=useState<Locate>(stored);
      return <>
        <button onClick={()=>locate(si)}>Live SI</button>
        <button onClick={()=>locate(history)}>Inspect recorded</button>
        <button onClick={()=>locate(si)}>History filter or units</button>
        <Viewport host={host} revision={4} previews={[identity]} selected={key} locate={request}
          onSelect={()=>assert.fail("Live selection changed")} onReturnToModel={()=>locate(si)}/>
      </>;
    }
    render(<Trial/>);
    const label=(name:string)=>screen.getByLabelText(name).textContent;
    await waitFor(()=>assert.equal(label("Table reading"),"0.4 mm"));
    click("Live SI");
    assert.equal(label("Table reading"),"0.0004 m");
    click("Inspect recorded");
    await waitFor(()=>assert.equal(label("Drawing results"),"Recorded solve · read only"));
    assert.equal(label("Table reading"),"-2000 N*m");
    assert.equal(label("Reaction node"),"a");
    assert.equal(labels("support fixed").getAttribute("aria-pressed"),"true");
    assert.ok(screen.getByText("Revision 4 · saved"));
    click(exit);
    await waitFor(()=>assert.equal(label("Drawing results"),"Current revision"));
    assert.equal(label("Table reading"),"0.0004 m");
    assert.equal(label("3D UY"),"0.4 mm");
    assert.equal(labels("node b").getAttribute("aria-pressed"),"true");
    assert.equal(labels("node b").textContent,"bUY 0.0004 m");
    assert.match(screen.getByLabelText("Table reading").closest(".linked-reading")!.getAttribute("title")!,/global/);
    assert.equal((screen.getByLabelText("Drawing solve") as HTMLSelectElement).value,identity.solve);
    assert.ok(screen.getByText("Revision 4 · "+identity.solve,{selector:"p"}));
    assert.ok(screen.getByText(identity.state));
    assert.equal(screen.queryByText("recorded-state"),null);
  });
}


test("leaving a recorded support restores the live marker and only its still-linked reading",async()=>{
  document.documentElement.dataset.theme="light";
  const key={kind:"support",id:"fixed"};
  function solve(node:string,moment:number) {
    const model=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:2,y:0,z:0}]]),[
      {kind:"pipe",id:"span",nodes:{from_node:"a",to_node:"b"}},{...key,nodes:{node}},
    ],[record("support","fixed",{family:"anchor",node})]);
    const view={...model,document:{...model.document,project:record("project","project",{up:"+Z"})}};
    const data=readings(view,{a:[0,0,0],b:[0,0,0]},components("fixed",[0,-150,0,0,0,moment]));
    const quantities=[...data.arrays].map(([kind,{quantity,place,combine,sign,entries}])=>({
      kind,quantity,place,combine,sign,count:entries.length,basis,axes:"global",section:"published_basis",
      units:{N:{dimension:"force"},"N*m":{dimension:"moment"},mm:{dimension:"length"}},
    }));
    return {...data,view:{...view,quantities}};
  }
  const {host}=testHost(solve("b",60));
  const saved=solve("a",-240);
  const source={...identity,solve:"saved",state:"before-move"};
  const group=async(kind:string)=>({...saved.arrays.get(kind)!,identity:source,current:false});
  const initial=await group(reactionKind);
  const {ordinal,row}=initial.entries[5];
  const reading={ordinal,kind:reactionKind,quantity:initial.quantity,station:"node",component:"Mz",frame:"global"};
  const live={key,basis,source:identity,reading:{...reading,value:"60 N*m"}};
  const history={key,basis,source,reading:{...reading,row,value:"-240 N*m",sign:initial.sign},
    recorded:{windowKey:1,openedAt:2,projectRevision:4,ordinal,id:row.id,initial,group,
      view:{...saved.view,...source,current:false}}};
  const display=(locate:Locate)=><Viewport host={host} revision={4} previews={[identity]} selected={key}
    locate={locate} onSelect={()=>assert.fail("Inspecting a solve changed the live selection")}/>;
  async function check(current:boolean,linked=true) {
    const status=current ? "Current revision" : "Recorded solve · read only";
    await waitFor(()=>assert.equal(screen.getByLabelText("Drawing results").textContent,status));
    await waitFor(()=>assert.equal(labels("support fixed").getAttribute("aria-pressed"),"true"));
    const value=current ? "60 N*m" : "-240 N*m";
    assert.equal(screen.getByLabelText("Reaction node").textContent,current ? "b" : "a");
    assert.equal(screen.getByLabelText("3D Mz").textContent,value);
    assert.equal(screen.queryByLabelText("Table reading")?.textContent,linked ? value : undefined);
    assert.ok(selectedMarker().position.distanceTo(new Vector3(current ? 1 : -1,0,-.26))<1e-6);
  }
  const ui=render(display(live));
  await check(true);
  for (const linked of [true,false]) {
    click("Front");
    const camera=WebGLRenderer.last.camera!;
    camera.updateMatrixWorld();
    const pose=camera.matrixWorld.clone();
    const projection=camera.projectionMatrix.clone();
    const active={...live,refresh:true,reading:linked ? live.reading : undefined};
    ui.rerender(display(active));
    await check(true,linked);
    camera.updateMatrixWorld();
    // Why: Repeated camera updates can round a coordinate by a few ulps without moving the view.
    assert.ok(camera.matrixWorld.elements.every((value,i)=>Math.abs(value-pose.elements[i])<1e-12));
    assert.ok(camera.projectionMatrix.equals(projection));
    ui.rerender(display(history));
    await check(false);
    ui.rerender(display(active));
    await check(true,linked);
  }
});
