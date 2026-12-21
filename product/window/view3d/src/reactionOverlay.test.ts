import { testWithPalette as test } from "./renderer.test.js";
import assert from "node:assert/strict";
import { geometry } from "./geometry.js";
import { array, cantilever, components, fixture, reaction, readings, record } from "./fixture.test.js";
import { buildReactionOverlay, REACTION_FORCE_MAX_DISPLAY_LENGTH, REACTION_MOMENT_MAX_DISPLAY_LENGTH } from "./reactionOverlay.js";
import { reactionKind, type Sources } from "./arraySource.js";
import { drawResults } from "./layers.js";
import * as THREE from "three";

function load(source:Sources) {
  return buildReactionOverlay(geometry(source.view),source);
}

test("support on pipe uses all three global components and a separate right-hand moment",()=>{
  const source=readings();
  const copy=structuredClone(source);
  const overlay=load(source);
  const force=overlay.forces.get("fixed")!, moment=overlay.moments.get("fixed")!;
  assert.equal(force.nodeId,"a");
  assert.deepEqual(force.components,{x:0,y:-1000,z:400});
  assert.deepEqual(moment.components,{x:0,y:-800,z:-2000});
  assert.equal(force.displayLength,REACTION_FORCE_MAX_DISPLAY_LENGTH);
  assert.equal(moment.displayLength,REACTION_MOMENT_MAX_DISPLAY_LENGTH);
  assert.deepEqual(source,copy);

  const index=geometry(source.view);
  const objects=drawResults(index,{x:1,y:0,z:0},new Map(),{reactions:overlay},new Set());
  assert.deepEqual(objects.map(o=>o.name),["viewport-reaction-force-shaft","viewport-reaction-force-head",
    "viewport-reaction-moment-shaft","viewport-reaction-moment-head"]);
  for (const mesh of objects) {
    assert.ok(mesh instanceof THREE.InstancedMesh);
    const count=mesh.name.endsWith("moment-head") ? 2 : 1;
    assert.equal(mesh.count,count);
    const expected=mesh.name.includes("force") ? force : moment;
    const {x,y,z}=expected.direction;
    for (let i=0;i<count;i++) {
      const matrix=new THREE.Matrix4();
      mesh.getMatrixAt(i,matrix);
      const direction=new THREE.Vector3(0,1,0).transformDirection(matrix);
      assert.ok(direction.distanceTo(new THREE.Vector3(x,y,z)) < 1e-6,mesh.name);
      assert.equal(mesh.userData.instanceEntityKeys[i],'["support","fixed"]');
      assert.equal(new THREE.Vector3().setFromMatrixPosition(matrix).x,-1);
    }
  }
});

test("a locked reaction, a solved zero, a missing axis and a left-out support are distinct",()=>{
  const ids=["locked","zero","partial","absent","out"];
  const view=fixture(new Map([["n",{x:2,y:3,z:4}]]),ids.map(id=>({kind:"support",id,nodes:{node:"n"}})),
    [record("support_choice","c1",{case:"tip-load",support:"locked",behaviour:"locked"}),
     record("support_choice","c2",{case:"tip-load",support:"out",behaviour:"left_out"}),
     record("support_choice","c3",{case:"other",support:"zero",behaviour:"left_out"})]);
  const rows=[...components("locked",[3,4,-1,1,2,-4]), ...components("zero",[0,0,0,0,0,0]),
    ...components("partial",[1,null,3,1,0,2])].reverse();
  const overlay=load(readings(view,{},rows));
  assert.equal(overlay.readings.get("locked")?.participation,"locked");
  assert.ok(overlay.forces.get("locked")!.displayLength>0);
  assert.equal(overlay.forces.get("zero")?.displayLength,0);
  assert.equal(overlay.forces.get("partial"),undefined);
  assert.ok(overlay.moments.has("partial"));
  assert.equal(overlay.readings.get("partial")?.components.get("Fy")?.reading.si_value,null);
  assert.equal(overlay.readings.get("absent")?.components.size,0);
  assert.equal(overlay.readings.get("out")?.participation,"left_out");
  assert.equal(overlay.forces.has("out"),false);
  assert.throws(()=>load(readings(view,{},[...rows,reaction("out","Fx",0)])),{message:"Unexpected reaction at omitted support out"});
  assert.throws(()=>load(readings(view,{},[...rows,rows[0]])),{message:"Expected one reading per model axis at support partial"});
  assert.throws(()=>load(readings(view,{},[reaction("unknown","Fx",1)])),{message:"Expected one reading per model axis at support unknown"});
});

test("no vector can borrow axes from unsigned rows, another body, basis, unit or frame",()=>{
  const original=readings();
  const input=original.arrays.get(reactionKind)!;
  for (const change of [{basis:"absolute"},{coordinate_system:"local"},{sign_convention:"pipe on support"},{location:"midspan"}]) {
    const entries=input.entries.map((r,i)=>i===0?{...r,row:{...r.row,metadata:{...r.row.metadata!,...change}}}:r);
    const overlay=load({...original,arrays:new Map([[reactionKind,array("support",entries)]])});
    assert.equal(overlay.forces.size,0);
    assert.equal(overlay.moments.size,1);
  }
  for (const ref_type of ["envelope","combination"]) {
    const overlay=load({...original,basis:{ref_type,ref_id:"different"}});
    assert.equal(overlay.forces.size+overlay.moments.size,0);
    assert.equal(overlay.readings.get("fixed")?.components.size,6);
  }
  assert.equal(load({...original,arrays:new Map([[reactionKind,{...input,combine:"magnitude"}]])}).moments.size,0);
  const wrong=input.entries.map(row=>({...row,si_unit:"mm"}));
  assert.equal(load({...original,arrays:new Map([[reactionKind,array("support",wrong)]])}).forces.size,0);
  assert.equal(load({...original,arrays:new Map()}).forces.size,0);
});

test("a support cannot acquire an unknown or contradictory participation state",()=>{
  const choice=(id:string,behaviour?:string,support?:string)=>record("support_choice",id,
    {case:"tip-load",support,behaviour});
  const asDesigned=choice("source","as_designed","fixed");
  const model=cantilever([choice("missing"),choice("unset",undefined,"fixed"),asDesigned]);
  const view=load(readings(model,{},components("fixed",[0,0,0,0,0,0])));
  assert.equal(view.readings.get("fixed")?.participation,"as_designed");
  assert.equal(view.forces.get("fixed")?.displayLength,0);
  assert.equal(view.moments.get("fixed")?.displayLength,0);
  assert.throws(()=>load(readings(cantilever([asDesigned,choice("duplicate","locked","fixed")]))),
    {message:"Ambiguous support behaviour for fixed"});
  assert.throws(()=>load(readings(cantilever([choice("invalid","disabled","fixed")]))),
    {message:"Unknown support behaviour for fixed"});
  const omitted=load(readings(cantilever([choice("skip","left_out","fixed")]),{},[reaction("fixed","Mx",null)]));
  assert.equal(omitted.readings.get("fixed")?.participation,"left_out");
  assert.equal(omitted.moments.size,0);
});

test("invalid locations, missing axes, invalid component names and overflow cannot supply a reaction",()=>{
  const source=readings();
  const data=source.arrays.get(reactionKind)!;
  const a=data.entries[0];
  assert.throws(()=>load({...source,arrays:new Map([[reactionKind,{...data,place:"node"}]])}),/at supports/);
  for (const metadata of [undefined,{...a.row.metadata!,component:""},{...a.row.metadata!,component:"Mxz"}]) {
    assert.throws(()=>load(readings(source.view,{},[{...a,row:{...a.row,metadata}}])),/one reading/);
  }
  const v=Number.MAX_VALUE;
  assert.throws(()=>load(readings(source.view,{},components("fixed",[v,-v,v,0,0,0]))),
    {message:"Reaction outside the drawing range at fixed"});
});

test("sub-unit reaction vectors share the correct force scale, independent of the support state",()=>{
  const values=components("fixed",[.3,-.4,0,0,0,0]).map(entry=>({...entry,row:{...entry.row,
    metadata:{...entry.row.metadata!,sign_convention:"support_on_pipe_positive_global_force_right_hand_couple_at_attachment_node"}}}));
  const overlay=load(readings(cantilever(),{},values));
  const vector=overlay.forces.get("fixed")!;
  assert.equal(overlay.readings.get("fixed")!.participation,"unstated");
  assert.equal(vector.displayLength,.9);
  assert.deepEqual(vector.direction,{x:.6,y:-.8,z:0});
  assert.deepEqual(overlay.moments.get("fixed")!.direction,{x:0,y:0,z:0});
});
