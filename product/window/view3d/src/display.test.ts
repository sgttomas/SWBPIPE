import { withCleanup } from "./dom.test.js";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {Box3,LineSegments,Vector3} from "three";
import {loadDisplay} from "./sceneRenderer.test.js";
import {vi} from "./renderer.test.js";
import {SelectionPresentationBinding} from "./selectionPresentationBinding.js";
import {ViewportSizeWatch} from "./viewportSizeWatch.js";
import {cantilever,components,fixture,readings,record} from "./fixture.test.js";
import {entityKey,geometry} from "./geometry.js";
import {standardViewPose,type CameraRuleState} from "./viewportCameraRule.js";
import {buildDeformationOverlay} from "./deformationOverlay.js";
import {buildReactionOverlay} from "./reactionOverlay.js";
import {buildResultColourOverlay,colourTable} from "./resultColourOverlay.js";
import {displacementKinds} from "./arraySource.js";
import type {ViewOptions} from "./display.js";

const {Drawing}=await loadDisplay();
const {ViewportResource}=await import("./viewportResource.js");
const themes=document.createElement("style");
const tokens=readFileSync("../shell/src/generated/tokens.css","utf8");
themes.textContent=tokens.replaceAll(/:root\[data-theme="(dark|light)"\]/g,'$& , $& .figure-canvas');
document.head.append(themes);
const dark=Object.assign(new EventTarget(),{matches:false});
const media:string[]=[];
Object.assign(globalThis,{CSSStyleRule:window.CSSStyleRule});
Object.assign(window,{matchMedia:(query:string)=>{media.push(query);return dark;}});
Object.defineProperty(HTMLCanvasElement.prototype,"getContext",{value:()=>null});
Object.defineProperty(document,"visibilityState",{value:"hidden"});

const index=geometry(cantilever());
const tip=entityKey({type:"node",id:"b"}),root=entityKey({type:"node",id:"a"});
const member=entityKey({type:"pipe",id:"ab"});
const options:ViewOptions={hidden:new Set(),isolate:null,radii:new Map(),grid:true,ghost:true};
const dispose:(()=>void)[]=[];
const test=withCleanup(()=>{
  for(const close of dispose.splice(0)) close();
  vi.restoreAllMocks();
  dark.matches=false;
  media.length=0;
});

function drawing(up?:typeof index.up){
  document.documentElement.dataset.theme="light";
  const host=document.createElement("div");
  host.className="figure-canvas";
  const size={width:900,height:600};
  Object.defineProperties(host,{clientWidth:{get:()=>size.width},clientHeight:{get:()=>size.height}});
  document.body.append(host);
  const rendered:number[]=[];
  const view=Drawing.open(host,new ViewportSizeWatch(),()=>{},revision=>rendered.push(revision),up);
  dispose.push(()=>{view.dispose();host.remove();});
  const state=()=> (view as unknown as {rule:CameraRuleState}).rule;
  return {view,host,size,rendered,state,resource:view.resource};
}

test("standard views, ground plane and the orbit pole follow each signed project axis",()=>{
  const original=cantilever();
  const project=(up:string)=>geometry({...original,document:{...original.document,project:record("project","p",{up})}});
  assert.throws(()=>project("east"),/Unknown project up/);
  assert.equal(index.up,project("+Y").up);
  for(const [axis,x,y,z] of [
    ["+X",1,0,0], ["-X",-1,0,0], ["+Y",0,1,0], ["-Y",0,-1,0], ["+Z",0,0,1], ["-Z",0,0,-1],
  ] as const) {
    const model=project(axis);
    const {view,resource}=drawing(model.up);
    const {camera,controls}=resource;
    const up=new Vector3(x,y,z), right=x ? new Vector3(0,1,0) : new Vector3(1,0,0);
    const front=new Vector3().crossVectors(right,up);
    assert.ok(camera.up.equals(up));
    view.show(model,{},options);
    const plane=resource.diagnosticLayer.children[0];
    assert.ok(new Vector3(0,1,0).applyQuaternion(plane.quaternion).distanceTo(up)<1e-10);
    assert.ok(Math.abs(plane.position.dot(up) - Math.min(-x,x) + .02)<1e-9);
    for (const [face,eye] of [
      ["front",front],["top",up],["side",right],["iso",right.clone().add(up).add(front).normalize()],
    ] as const) {
      view.fitCamera(face);
      assert.ok(camera.position.clone().sub(controls.target).normalize().distanceTo(eye)<2e-6,axis+" "+face);
      const horizontal=new Vector3(1,0,0).applyQuaternion(camera.quaternion);
      if (face==="front" || face==="top") assert.ok(horizontal.distanceTo(right)<2e-6,axis+" "+face+" right");
      if (face==="top") assert.ok(controls.getPolarAngle()<2e-6);
      if (face==="front") assert.ok(Math.abs(controls.getPolarAngle()-Math.PI/2)<1e-6);
      const box=new Box3().setFromObject(resource.modelLayer);
      camera.updateMatrixWorld();
      for (const x of [box.min.x,box.max.x]) for (const y of [box.min.y,box.max.y])
        for (const z of [box.min.z,box.max.z]) {
          const p=new Vector3(x,y,z).project(camera);
          assert.ok(Math.max(Math.abs(p.x),Math.abs(p.y))<.901);
        }
    }
  }
});

test("hiding stale geometry during a read does not shrink the next revision to one pixel",()=>{
  const {view,resource,size,rendered}=drawing();
  view.show(index,{},options);
  const canvas=resource.renderer.domElement;
  for(const [width,height] of [[0,0],[0,600],[900,0]]) {
    size.width=width;
    size.height=height;
    window.dispatchEvent(new Event("resize"));
    assert.deepEqual([canvas.width,canvas.height],[900,600]);
  }
  size.width=900;
  size.height=600;
  view.show({...index,revision:5},{},options);
  assert.deepEqual(rendered,[4,5]);
  assert.equal(resource.camera.aspect,1.5);
  assert.deepEqual([canvas.width,canvas.height],[900,600]);
});

test("a missing or hidden support and a missing direction cannot move the camera",()=>{
  const {view,resource}=drawing();
  const fixed=entityKey({type:"support",id:"fixed"});
  const axis={x:1,y:0,z:0};
  const prior=resource.camera.position.clone();
  view.fitLoads("fixed",[axis]);
  assert.ok(resource.camera.position.equals(prior));
  view.show(index,{},options);
  view.fitCamera("top");
  const full=resource.camera.position.clone();
  view.fitLoads("absent",[axis]);
  view.fitLoads("fixed",[]);
  assert.ok(resource.camera.position.equals(full));
  view.show(index,{},{...options,hidden:new Set([fixed])});
  const hidden=resource.camera.position.clone();
  view.fitLoads("fixed",[axis]);
  assert.ok(resource.camera.position.equals(hidden));
});

test("a support profile uses one visibility change and restores normal presentation only once",()=>{
  const {view,resource,state}=drawing();
  const dim=vi.spyOn(resource,"setVisibilityPresentation");
  const ghost=vi.spyOn(resource,"setUndeformedGhostPresentation");
  view.fitCamera("side");
  assert.equal(dim.mock.calls.length,0);
  const deformation=buildDeformationOverlay(index,readings());
  view.show(index,{deformation},options);
  const muted=new Set([member,root,tip]);
  assert.deepEqual(ghost.mock.calls.at(-1)?.[0],muted);
  dim.mockClear();
  view.fitLoads("fixed",[{x:0,y:1,z:0}]);
  assert.equal(state().standardView,null);
  assert.equal(state().lastStandardView,"side");
  assert.equal(state().fitted,null);
  assert.equal(dim.mock.calls.length,1);
  assert.deepEqual(dim.mock.calls[0],[new Set(),muted]);
  view.fitCamera();
  assert.equal(dim.mock.calls.length,2);
  assert.deepEqual(dim.mock.calls[1],[new Set(),new Set()]);
  assert.equal(ghost.mock.calls.length,1);
  view.fitCamera("side");
  view.select({kind:"support",id:"fixed"});
  assert.equal(dim.mock.calls.length,2);
  view.fitLoads("fixed",[{x:1,y:0,z:0}]);
  view.show(index,{},options);
  dim.mockClear();
  view.fitCamera();
  assert.equal(dim.mock.calls.length,0);
});

test("a centred support keeps its handed profile at the parallel limit and the orbit pole",()=>{
  const {view,resource}=drawing();
  const x=new Vector3(1,0,0),y=new Vector3(0,1,0),z=new Vector3(0,0,1);
  const model=geometry(fixture(new Map([["a",new Vector3()]]),[
    {kind:"support",id:"s",nodes:{node:"a"}},
  ],[record("support","s",{node:"a",family:"anchor"})]));
  view.show(model,{},options);
  const {camera,controls}=resource;
  const check=(first:Vector3,second:Vector3,expected:Vector3)=>{
    view.fitLoads("s",[first,second]);
    assert.equal(controls.target.length(),0);
    const eye=camera.position.clone().normalize();
    assert.ok(eye.distanceTo(expected.clone().normalize())<1e-8,eye.toArray().join(","));
  };
  check(x,y,z);
  check(y,y,z);
  // Why: The two cross products lose a unique direction at different points.
  const s=1e-6, c=Math.sqrt(1-s*s);
  check(x,new Vector3(c,0,s),new Vector3(0,-1,s));
  check(x,new Vector3(c,0,s/2),z);
  const tilted=new Vector3(0,c,s);
  check(tilted,tilted,new Vector3(-1,0,0));
  check(z,x,new Vector3(0,1,s));
  const right=new Vector3(1,0,0).applyQuaternion(camera.quaternion);
  assert.ok(right.distanceTo(x)<1e-8);
  check(new Vector3(1,-1,0).normalize(),new Vector3(1,1,-2).normalize(),new Vector3(1,1,1));
  // Why: Each corner of the arrow clearance box has to fit, even in an oblique view.
  let reach=0;
  camera.updateMatrixWorld();
  for(const i of [-1.8,1.8]) for(const j of [-1.8,1.8]) for(const k of [-1.8,1.8]){
    const p=new Vector3(i,j,k).project(camera);
    reach=Math.max(reach,Math.abs(p.x),Math.abs(p.y));
  }
  assert.ok(Math.abs(reach-.9)<1e-8,String(reach));
});

test("parallel reactions follow the front plane of a Z-up model",()=>{
  const up=new Vector3(0,0,1);
  const {view,resource}=drawing(up);
  const model=geometry(fixture(new Map([["a",new Vector3()]]),[
    {kind:"support",id:"s",nodes:{node:"a"}},
  ],[record("support","s",{node:"a",family:"anchor"})]));
  view.show({...model,up},{},options);
  view.fitLoads("s",[up,up.clone().negate()]);
  assert.ok(resource.camera.position.clone().normalize().distanceTo(new Vector3(0,-1,0))<1e-8);
});

test("fitting one support fades only the other support symbols until the next view or pick",()=>{
  const {view,resource}=drawing();
  const points=new Map([["a",{x:-2,y:0,z:0}],["b",{x:2,y:0,z:0}]]);
  const pairs=[["left","a"],["right","b"]];
  const model=geometry(fixture(points,pairs.map(([id,node])=>({kind:"support",id,nodes:{node}})),
    pairs.map(([id,node])=>record("support",id,{node,family:"anchor"}))));
  const keys=(name:string)=>resource.modelLayer.getObjectByName(name)!.userData.instanceEntityKeys;
  const dimmed=()=>keys("symbol-anchor-dimmed");
  const anchor=(id:string)=>entityKey({type:"support",id});
  const frameArrows=(id:string)=>view.fitLoads(id,[{x:0,y:1,z:0},{x:0,y:0,z:1}]);
  view.show(model,{},options);
  assert.deepEqual(dimmed(),[]);
  for(const [id,other,side] of [["left","right",-1],["right","left",1]] as const) {
    frameArrows(id);
    assert.deepEqual(keys("symbol-anchor"),[anchor(id)]);
    assert.deepEqual(dimmed(),[anchor(other)]);
    assert.ok(resource.camera.position.x*side>2);
    assert.equal(resource.controls.target.x,side*2);
    view.fitCamera("iso");
    assert.deepEqual(dimmed(),[]);
    frameArrows(id);
    view.select({kind:"support",id:other});
    assert.deepEqual(dimmed(),[]);
    frameArrows(id);
    view.show(model,{},options);
    assert.deepEqual(dimmed(),[]);
  }
});

test("a profile follows the chosen arrows, then restores isolation and the ghost on exit",()=>{
  const {view,resource}=drawing();
  const pairs=[["left","a"],["right","b"]];
  const input=fixture(new Map([["a",{x:10,y:0,z:0}],["b",{x:14,y:0,z:0}]]),[
    {kind:"pipe",id:"ab",nodes:{from_node:"a",to_node:"b"}},
    ...pairs.map(([id,node])=>({kind:"support",id,nodes:{node}})),
  ],pairs.map(([id,node])=>record("support",id,{node,family:"anchor"})));
  const model=geometry(input);
  const data=readings(input,undefined,[
    ...components("left",[0,2,0,0,0,-4]),...components("right",[0,-3,0,0,0,0]),
  ]);
  const reactions=buildReactionOverlay(model,data), deformation=buildDeformationOverlay(model,data);
  const left=entityKey({type:"support",id:"left"}), right=entityKey({type:"support",id:"right"});
  const isolated={...options,isolate:new Set([left,member,root,tip])};
  const {modelLayer,resultLayer}=resource;
  const arrowKeys=(name:string)=>resultLayer.getObjectByName("viewport-reaction-"+name)!.userData.instanceEntityKeys;
  const ghostNodes=()=>modelLayer.children.find(mesh=>mesh.userData.viewportPaletteRole==="node")!
    .children[0].userData.instanceEntityKeys;
  const fadedShape=()=>resultLayer.children.filter(mesh=>mesh.userData.viewportPaletteRole==="deformedShape")
    .flatMap(mesh=>mesh.children[0].userData.instanceEntityKeys);
  const lines=()=>resultLayer.getObjectsByProperty("name","support-attachment");
  const profile=(id:string)=>view.fitLoads(id,[reactions.forces.get(id)!.direction]);
  const ordinary=()=>{
    assert.equal(resource.loadProfile,undefined);
    assert.equal(lines().length,0);
    assert.deepEqual(arrowKeys("force-head"),[left]);
    assert.deepEqual(arrowKeys("force-head-dimmed"),[right]);
    assert.deepEqual(arrowKeys("moment-head"),[left,left]);
    assert.deepEqual(modelLayer.getObjectByName("symbol-anchor-dimmed")!.userData.instanceEntityKeys,[right]);
    assert.deepEqual(ghostNodes(),[root,tip]);
    assert.deepEqual(fadedShape(),[]);
  };
  view.show(model,{deformation,reactions},isolated);
  ordinary();
  const present=vi.spyOn(resource,"presentChange");
  view.leaveLoadProfile();
  assert.equal(present.mock.calls.length,0);
  const released:string[]=[];
  for(const id of ["right","left","right"]){
    profile(id);
    const chosen=id==="right"?right:left;
    assert.equal(resource.loadProfile,chosen);
    assert.deepEqual(arrowKeys("force-shaft"),[chosen]);
    assert.deepEqual(arrowKeys("force-head-dimmed"),[chosen===right?left:right]);
    assert.deepEqual(arrowKeys("moment-head-dimmed"),chosen===right?[left,left]:[]);
    assert.deepEqual(modelLayer.getObjectByName("symbol-anchor")!.userData.instanceEntityKeys,[chosen]);
    assert.deepEqual(ghostNodes(),[root,tip]);
    assert.deepEqual(new Set(fadedShape()),new Set([root,tip,member]));
    assert.equal(lines().length,1);
    const [leader]=lines();
    assert.ok(leader instanceof LineSegments);
    const points=leader.geometry.getAttribute("position");
    assert.equal(points.count,chosen===right?2:4);
    assert.equal(points.getX(0),chosen===right?2:-2);
    assert.ok(Math.abs(points.getY(1)-(chosen===right ? .22 : -.77))<1e-6);
    leader.geometry.addEventListener("dispose",()=>released.push("line"));
    leader.material.addEventListener("dispose",()=>released.push("ink"));
  }
  assert.equal(released.length,4);
  view.fitCamera("front");
  ordinary();
  assert.deepEqual(released.sort(),["ink","ink","ink","line","line","line"]);
  profile("right");
  view.select({kind:"support",id:"left"});
  ordinary();
  profile("left");
  present.mockClear();
  view.select();
  assert.equal(present.mock.calls.length,1);
  ordinary();
  present.mockClear();
  view.select();
  assert.equal(present.mock.calls.length,0);
  view.select({kind:"support",id:"left"});
  assert.equal(present.mock.calls.length,1);
  profile("right");
  resource.renderer.domElement.dispatchEvent(new window.WheelEvent("wheel",{deltaY:80,cancelable:true}));
  ordinary();
  profile("right");
  view.show(model,{deformation,reactions},{...isolated,hidden:new Set([right])});
  profile("right");
  assert.equal(lines().length,0);
  profile("left");
  const colours=buildResultColourOverlay(model,data.arrays.get(displacementKinds[1])!,"member");
  view.show(model,{deformation,reactions,colours},options);
  profile("left");
  assert.deepEqual(fadedShape(),[member]);
  view.show(model,{deformation,reactions},{...options,ghost:false});
  profile("right");
  assert.deepEqual(fadedShape(),[]);
  view.show(model,{},options);
  assert.equal(resultLayer.children.length,0);
});

test("a reaction profile keeps the pipe outside the isolation dimmed with the ghost off",()=>{
  const {view,resource}=drawing();
  const fixed=entityKey({type:"support",id:"fixed"});
  const source=readings();
  const reactions=buildReactionOverlay(index,source), deformation=buildDeformationOverlay(index,source);
  const display={...options,ghost:false};
  view.show(index,{reactions,deformation},{...display,isolate:new Set([fixed,root,tip])});
  const pipe=resource.modelLayer.children.find(mesh=>mesh.userData.viewportPaletteRole==="pipe")!;
  const isolated=()=>{
    assert.deepEqual(pipe.userData.instanceEntityKeys,[]);
    assert.deepEqual(pipe.children[0].userData.instanceEntityKeys,[member]);
    assert.deepEqual(resource.resultLayer.getObjectByName("viewport-reaction-force-head")!.userData.instanceEntityKeys,[fixed]);
  };
  isolated();
  view.fitLoads("fixed",[reactions.forces.get("fixed")!.direction]);
  assert.ok(resource.resultLayer.getObjectByName("support-attachment"));
  isolated();
  view.fitCamera("front");
  isolated();
  view.show(index,{reactions,deformation},display);
  assert.deepEqual(pipe.userData.instanceEntityKeys,[member]);
  assert.deepEqual(pipe.children[0].userData.instanceEntityKeys,[]);
});

test("one geometry generation per change and one acknowledgement per submitted generation",()=>{
  const applied=vi.spyOn(SelectionPresentationBinding.prototype,"apply");
  const {view,resource,rendered}=drawing();
  const {domElement:canvas}=resource.renderer;
  assert.equal(canvas.tabIndex,0);
  assert.equal(canvas.getAttribute("aria-label"),"Pipe geometry");
  view.show(index,{},options);
  view.select({kind:"node",id:"b"});
  assert.equal(resource.authoredLoadLayer.visible,true);
  assert.deepEqual(applied.mock.calls.map(([,generation,keys])=>[generation,keys]),[[1,[tip]]]);
  const first=resource.modelLayer.children[0];
  view.show(index,{},{...options,grid:false});
  assert.equal(resource.modelLayer.children[0],first);
  assert.deepEqual(rendered,[4]);
  view.show(index,{},{...options,radii:new Map([[member,.25]])});
  view.select({kind:"pipe",id:"ab"});
  assert.ok(first!==resource.modelLayer.children[0]);
  assert.deepEqual(applied.mock.calls.map(([,generation,keys])=>[generation,keys]),[[1,[tip]],[2,[member]]]);
  assert.deepEqual(rendered,[4,4]);
  assert.equal(resource.pendingAppOwnedRafCount,0);
});

test("fitting a visible selection keeps it in frame through resize and respects a manual move",()=>{
  const {view,state,resource,size}=drawing();
  view.show(index,{},options);
  const {camera}=resource;
  const box=new Box3().setFromObject(resource.modelLayer);
  const expected=standardViewPose("front",box,camera.fov,camera.aspect);
  view.fitCamera("front");
  assert.ok(camera.position.distanceTo(expected.position)<1e-8);
  assert.ok(resource.controls.target.distanceTo(expected.target)<1e-8);
  assert.equal(camera.near,expected.near);
  assert.equal(camera.far,expected.far);
  assert.equal(state().standardView,"front");
  assert.equal(state().lastStandardView,"front");
  assert.equal(state().fitted?.kind,"standard-view");
  view.fitCamera(undefined,[tip]);
  assert.equal(state().fitted?.kind,"fit-selection");
  assert.deepEqual(state().fitted?.keys,[tip]);
  assert.equal(resource.controls.target.x,1);
  size.width=300;
  window.dispatchEvent(new Event("resize"));
  assert.equal(state().fitted?.width,300);
  assert.equal(resource.controls.target.x,1);
  const hidden={...options,hidden:new Set([tip])};
  view.show(index,{},hidden);
  view.fitCamera();
  const whole=camera.position.clone();
  view.fitCamera(undefined,[tip]);
  assert.equal(state().fitted?.kind,"fit-model");
  assert.equal(camera.position.distanceTo(whole),0);
  view.fitCamera("side");
  const canvas=resource.renderer.domElement;
  canvas.dispatchEvent(new window.WheelEvent("wheel",{deltaY:90,clientX:130,clientY:230,cancelable:true}));
  assert.equal(state().standardView,null);
  assert.equal(state().lastStandardView,"side");
  view.fitCamera();
  size.width=420;
  view.show({...index,revision:5},{},options);
  assert.equal(state().fitted?.width,420);
});

test("painted keys are never dimmed and supports remain distinct in a ghosted model",()=>{
  const {view,resource}=drawing();
  const dim=vi.spyOn(resource,"setUndeformedGhostPresentation");
  const colour=vi.spyOn(resource,"setResultColourPresentation");
  const source=readings();
  const deformation=buildDeformationOverlay(index,source);
  const colours=buildResultColourOverlay(index,source.arrays.get(displacementKinds[1])!,"member");
  view.show(index,{},options);
  view.show(index,{deformation},options);
  view.show(index,{deformation,colours},options);
  view.show(index,{deformation,colours},{...options,ghost:false});
  assert.deepEqual(dim.mock.calls.map(([keys])=>[...keys]),[[],[root,tip,member],[member],[]]);
  assert.deepEqual(colour.mock.calls.map(([data])=>data),[null,null,colourTable(colours),colourTable(colours)]);
});

test("explicit light and dark themes override the system preference and callbacks stop at disposal",()=>{
  const repaint=vi.spyOn(ViewportResource.prototype,"setThemePresentation");
  dark.matches=true;
  const {view,host}=drawing();
  assert.deepEqual(media,["(prefers-color-scheme: dark)"]);
  const change=()=>dark.dispatchEvent(new Event("change"));
  change();
  dark.matches=false;
  document.documentElement.dataset.theme="dark";
  change();
  delete document.documentElement.dataset.theme;
  const automatic=(name:string)=>{
    const selector='[data-theme="'+name+'"]';
    const rules=[...themes.sheet!.cssRules] as CSSStyleRule[];
    host.style.cssText=rules.find(r=>r.selectorText?.includes(selector))!.style.cssText;
    change();
  };
  automatic("light");
  dark.matches=true;
  automatic("dark");
  view.dispose();
  change();
  assert.deepEqual(repaint.mock.calls.map(([theme])=>theme),["light","light","dark","light","dark"]);
});

test("showing a new revision at the previous size submits the restored canvas while animation is paused",()=>{
  const {view,size,rendered,resource}=drawing();
  view.show(index,{},options);
  view.fitCamera("front");
  size.width=0;
  size.height=0;
  window.dispatchEvent(new Event("resize"));
  size.width=900;
  size.height=600;
  view.show({...index,revision:5},{},options);
  const earlier=resource.submissionSequence;
  window.dispatchEvent(new Event("resize"));
  assert.equal(resource.submissionSequence,earlier+1);
  assert.equal(resource.renderer.domElement.width,900);
  assert.equal(resource.renderer.domElement.height,600);
  assert.equal(resource.pendingAppOwnedRafCount,0);
  assert.deepEqual(rendered,[4,5]);
});

test("clearing a mark submits one frame even while the window is covered",()=>{
  const {view,resource}=drawing();
  view.show(index,{},options);
  view.select({kind:"pipe",id:"ab"});
  const submitted=resource.submissionSequence;
  view.select();
  assert.equal(resource.submissionSequence,submitted+1);
  view.select();
  assert.equal(resource.submissionSequence,submitted+1);
});

test("a locate waits for a visible canvas, checks depth and retains the fit through a diameter read",()=>{
  const {view,resource,size}=drawing();
  view.show(index,{},options);
  view.fitCamera("front");
  const {camera,controls}=resource;
  camera.position.z=-2;
  camera.updateMatrixWorld();
  size.width=0;
  view.locate([tip]);
  view.select({kind:"node",id:"b"});
  assert.equal(camera.position.z,-2);
  size.width=450;
  window.dispatchEvent(new Event("resize"));
  assert.equal(controls.target.x,1);
  assert.ok(camera.position.z>0);
  view.show(index,{},{...options,radii:new Map([[member,.4]])});
  assert.equal(controls.target.x,1);
  size.width=240;
  view.locate([root]);
  assert.equal(camera.aspect,.4);
  assert.equal(controls.target.x,-1);
});
