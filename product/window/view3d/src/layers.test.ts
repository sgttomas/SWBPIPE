import { testWithPalette as test } from "./renderer.test.js";
import assert from "node:assert/strict";
import {CylinderGeometry, InstancedMesh, Matrix4, Mesh, SphereGeometry, Vector3} from "three";
import {array,cantilever,fixture,reading,readings} from "./fixture.test.js";
import {entityKey,geometry} from "./geometry.js";
import {drawModel,drawResults,referenceGroundFromBounds} from "./layers.js";
import {buildDeformationOverlay} from "./deformationOverlay.js";
import {buildResultColourOverlay} from "./resultColourOverlay.js";

const zero={x:0,y:0,z:0};
const pipe=entityKey({type:"pipe",id:"first"});
const fitting=entityKey({type:"component",id:"second"});
const points=new Map([["a",{x:-2,y:3,z:4}],["b",{x:3,y:-2,z:5}],["c",{x:3,y:-1.5,z:5}]]);
const view=fixture(points,[
  {kind:"pipe",id:"first",nodes:{from_node:"a",to_node:"b"}},
  {kind:"valve",id:"second",nodes:{from_node:"b",to_node:"c"}},
]);
const index=geometry(view);
const origin={x:1,y:-1,z:2};

function close(a:Vector3,xyz:number[]) {
  assert.ok(a.distanceTo(new Vector3(...xyz))<1e-6,`${a.toArray()} vs ${xyz}`);
}

test("instanced spans preserve both transformed endpoints, diameter, picking keys and surface state",()=>{
  const model=drawModel(index,origin,new Map([[fitting,.14],[pipe,.28]]));
  const source=readings(view,{a:[0,0,0],b:[0,0,0],c:[0,0,0]},[]);
  const deformation=buildDeformationOverlay(index,source,1);
  const moved=drawResults(index,origin,new Map(),{deformation},new Set());
  const schematic=drawModel(index,origin,new Map());
  for(const [i,items] of [model,moved,schematic].entries()) {
    const [spans,nodes]=items;
    assert.ok(spans instanceof InstancedMesh && nodes instanceof InstancedMesh);
    assert.ok(spans.geometry instanceof CylinderGeometry);
    assert.equal(spans.count,2);
    assert.deepEqual(spans.userData.instanceEntityKeys,[pipe,fitting]);
    assert.equal(spans.userData.viewportPaletteRole,i===1?"deformedShape":"pipe");
    assert.equal(nodes.userData.viewportPaletteRole,i===1?"deformedShape":"node");
    assert.deepEqual(nodes.userData.instanceEntityKeys,["a","b","c"].map(id=>entityKey({type:"node",id})));
    assert.equal(nodes.count,3);
    assert.ok(nodes.instanceMatrix.version>0 && spans.instanceMatrix.version>0);
    const c=spans.geometry.parameters;
    assert.deepEqual([c.radiusTop,c.radiusBottom,c.height,c.radialSegments,c.heightSegments,c.openEnded],[1,1,1,10,1,false]);
    assert.ok(nodes.geometry instanceof SphereGeometry);
    const sphere=nodes.geometry.parameters;
    assert.deepEqual([sphere.radius,sphere.widthSegments,sphere.heightSegments],[i===1 ? .059 : .095,12,8]);
    const coordinates=[[-3,4,2],[2,-1,3],[2,-.5,3]];
    const matrix=new Matrix4();
    for (const [slot,xyz] of coordinates.entries()) {
      nodes.getMatrixAt(slot,matrix);
      close(new Vector3().setFromMatrixPosition(matrix),xyz);
      if (slot===2) continue;
      spans.getMatrixAt(slot,matrix);
      close(new Vector3(0,-.5,0).applyMatrix4(matrix),xyz);
      close(new Vector3(0,.5,0).applyMatrix4(matrix),coordinates[slot+1]);
      const radius=i===0 ? [.28,.14][slot] : i===1 ? .032 : .052;
      const scale=new Vector3().setFromMatrixScale(matrix);
      close(scale,[radius,slot===0?Math.sqrt(51):.5,radius]);
    }
  }
  const excluded={...deformation,state:"unavailable" as const};
  assert.deepEqual(drawResults(index,origin,new Map(),{deformation:excluded},new Set()),[]);
});

test("an empty spatial group never owns a batch and a single node owns one",()=>{
  const sparse=fixture(new Map([["alone",zero]]),[]);
  const lone=geometry(sparse);
  const objects=drawModel({...lone,spatialChunks:[...lone.spatialChunks,
    {entityKeys:["absent"],bounds:{min:zero,max:zero}}]},zero,new Map());
  assert.deepEqual(objects.map(m=>[m.count,m.userData.viewportPaletteRole]),[[1,"node"]]);
});

test("the reference grid covers the longer side and stays just below the fitted model",()=>{
  for(const [min,max,size,lines] of [
    [[-4,-2,-3],[0,1,-2],6.4,6], [[-2,5,-24],[-1,7,0],38.4,20],
    [[-.1,1,-.25],[.1,4,.25],1.6,4], [[2,3,4],[3,4,10],9.6,10],
  ] as const) {
    const grid=referenceGroundFromBounds({min:new Vector3(...min),max:new Vector3(...max)});
    close(grid.position,[(min[0]+max[0])/2,min[1]-.02,(min[2]+max[2])/2]);
    grid.geometry.computeBoundingBox();
    // Why: GridHelper stores its opposite edges as signed Float32 coordinates.
    const extent=2*Math.fround(size/2);
    assert.deepEqual(grid.geometry.boundingBox!.getSize(new Vector3()).toArray(),[extent,0,extent]);
    assert.equal(grid.geometry.getAttribute("position").count,(lines+1)*4);
    assert.deepEqual(grid.userData.viewportPaletteGridRoles,{centreLine:"groundGridMajor",line:"groundGridMinor"});
    assert.equal(grid.material.transparent,true);
    assert.equal(grid.material.opacity,1);
    grid.dispose();
  }
});

test("a sleeve starts in the light palette and follows the diameter actually drawn",()=>{
  const model=geometry(cantilever());
  const entries=["end_i","end_j"].map((location,i)=>reading("v"+i,"axial","ab",i+1,"N",{
    location,component:"axial",basis:"case",coordinate_system:"local",sign_convention:"j-side section action"}));
  const data=array("member",entries);
  const colours=buildResultColourOverlay(model,data,"station");
  const [sleeve]=drawResults(model,zero,new Map(),{colours},new Set());
  assert.ok(sleeve instanceof Mesh);
  const {light,dark}=sleeve.userData.viewportContourColours;
  assert.deepEqual(sleeve.geometry.getAttribute("color").array,light);
  assert.notDeepEqual(light,dark);
  const points=sleeve.geometry.getAttribute("position");
  assert.ok(points.count>0);
  for(let i=0;i<points.count;i++) {
    assert.ok(Math.abs(Math.hypot(points.getY(i),points.getZ(i))-.052*1.12)<1e-6);
  }
  const whole=buildResultColourOverlay(model,data,"member");
  assert.deepEqual(drawResults(model,zero,new Map(),{colours:whole},new Set()),[]);
});

test("a deliberately collapsed presentation does not become a schematic tube",()=>{
  const [tube]=drawModel(index,origin,new Map([[pipe,0]]));
  const matrix=new Matrix4();
  tube.getMatrixAt(0,matrix);
  close(new Vector3().setFromMatrixScale(matrix),[0,Math.sqrt(51),0]);
});
