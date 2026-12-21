import { testWithPalette as test } from "./renderer.test.js";
import assert from "node:assert/strict";
import { geometry } from "./geometry.js";
import { fixture, readings } from "./fixture.test.js";
import { buildDeformationOverlay, deformationAtPhase, roundFactor125, stepFactor125 } from "./deformationOverlay.js";
import { deflectionLabel, formatFactor } from "./DeflectedShapeControls.js";
import { drawResults } from "./layers.js";
import { displacementKinds } from "./arraySource.js";
import * as THREE from "three";

test("one stated factor displaces skew geometry with signed metre components before rounding",()=>{
  const view=fixture(new Map([["a",{x:0,y:0,z:0}],["b",{x:3,y:-2,z:1}],["c",{x:1,y:4,z:1}]]),
    [{id:"span",kind:"pipe",nodes:{from_node:"a",to_node:"b"}}]);
  const index=geometry(view);
  const data=readings(view,{a:[0,0,0],b:[2,-3,1],c:[-4,2,-3]},[]);
  const before=structuredClone(data);
  const shape=buildDeformationOverlay(index,data,500);
  assert.equal(shape.state,"available");
  assert.deepEqual(shape.nodePositions.get("a"),{x:0,y:0,z:0});
  assert.deepEqual(shape.nodePositions.get("b"),{x:4,y:-3.5,z:1.5});
  assert.deepEqual(shape.offsets.get("c"),{x:-2,y:1,z:-1.5});
  const half=deformationAtPhase(index,shape,.5);
  assert.deepEqual(half.nodePositions.get("b"),{x:3.5,y:-2.75,z:1.25});
  assert.equal(deflectionLabel(half,"Example"),"Example · ×250");
  assert.deepEqual(deformationAtPhase(index,shape,0).nodePositions.get("b"),index.nodes[1].position);
  assert.deepEqual(deformationAtPhase(index,half,1).nodePositions,shape.nodePositions);
  assert.equal(deformationAtPhase(index,half,Infinity).phase,1);
  const layer=drawResults(index,{x:1,y:1,z:1},new Map(),{deformation:shape},new Set());
  const points=layer.find(item=>item.userData.viewportOwnershipKind==="node");
  assert.ok(points instanceof THREE.InstancedMesh);
  const matrix=new THREE.Matrix4();
  points.getMatrixAt(1,matrix);
  assert.deepEqual(new THREE.Vector3().setFromMatrixPosition(matrix).toArray(),[3,-4.5,.5]);
  assert.deepEqual(data,before);
});

test("missing displacements and unsafe factors do not create shapes",()=>{
  const source=readings();
  const index=geometry(source.view);
  assert.equal(buildDeformationOverlay(index,source).state,"available");
  for (const factor of [0,-1,NaN,Infinity,Number.MAX_VALUE]) {
    const shape=buildDeformationOverlay(index,source,factor);
    assert.equal(shape.state,"unavailable");
    assert.equal(shape.nodePositions.size,0);
  }
  for (const axis of displacementKinds) {
    const arrays=new Map(source.arrays);
    arrays.delete(axis);
    assert.equal(buildDeformationOverlay(index,{...source,arrays}).state,"unavailable");
    const array=source.arrays.get(axis)!;
    arrays.set(axis,{...array,entries:[...array.entries,array.entries[0]]});
    assert.throws(()=>buildDeformationOverlay(index,{...source,arrays}),/one solved node/);
  }
  const zeroes=readings(source.view,{a:[0,0,0],b:[0,0,0]});
  assert.equal(buildDeformationOverlay(index,zeroes).factor,1);
  const mixed=readings(source.view,{a:[0,0,0],b:[0,null,0]});
  assert.equal(buildDeformationOverlay(index,mixed).state,"unavailable");
});

test("1-2-5 steps span orders of magnitude and keep the factor visible",()=>{
  for (const [value,down,up] of [[1,.5,2],[.02,.01,.05],[.5,.2,1],[2,1,5],[5,2,10],[1000,500,2000]]) {
    assert.equal(roundFactor125(value),value);
    assert.equal(stepFactor125(value,"smaller"),down);
    assert.equal(stepFactor125(value,"larger"),up);
    assert.equal(Number(formatFactor(value)),value);
  }
  assert.equal(roundFactor125(4.5),5);
  assert.equal(roundFactor125(-1),1);
  assert.equal(stepFactor125(NaN,"larger"),1);
});

test("auto scale follows the longest vector and the drawing range includes its upper bound",()=>{
  const source=readings();
  const index=geometry(source.view);
  const at=(mm:number|null)=>readings(source.view,{a:[0,0,0],b:[0,mm,0]});
  assert.equal(buildDeformationOverlay(index,at(.5)).factor,1000);
  assert.equal(buildDeformationOverlay(index,at(1000),1e15).state,"available");
  const beyond=buildDeformationOverlay(index,at(1000),1e16);
  assert.equal(beyond.state,"unavailable");
  assert.equal(beyond.reason,"Choose a finite positive drawing factor within the display range");
  assert.equal(beyond.factor,0);
  assert.equal(beyond.phase,1);
  const unavailable=buildDeformationOverlay(index,at(null));
  assert.equal(unavailable.reason,"No simultaneous signed displacement at b");
  assert.equal(deflectionLabel(unavailable,"test"),unavailable.reason);
  const data=source.arrays.get(displacementKinds[0])!;
  const entries=data.entries.map(item=>({...item,row:{...item.row,metadata:{...item.row.metadata!,component:"wrong"}}}));
  const wrong={...source,arrays:new Map(source.arrays).set(displacementKinds[0],{...data,entries})};
  assert.equal(buildDeformationOverlay(index,wrong).state,"unavailable");
});
