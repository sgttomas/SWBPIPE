import { testWithPalette as test } from "./renderer.test.js";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import * as THREE from "three";
import { fixture, record, array, reading, cantilever } from "./fixture.test.js";
import { drawModel,drawResults } from "./layers.js";
import { buildResultColourOverlay } from "./resultColourOverlay.js";
import { entityKey,geometry } from "./geometry.js";
import { disposeObjectChildren } from "./viewportResource.js";

test("every fitting and support kind has distinct mesh data, centred at its own place with a stable record key",()=>{
  const fittings=["bend","tee","branch","olet","reducer","flange","valve","rigid","expansion_joint","cap","instrument","unclassified"];
  const supports=["anchor","guide","line_stop","rest","gap","friction","linear_spring","variable_spring_hanger",
    "spring_hanger","constant_effort_support","snubber","undefined"];
  const kinds=[...fittings,...supports];
  const hashes=new Set<string>();
  for(const [i,kind] of kinds.entries()) {
    const support=supports.includes(kind);
    const points=new Map([["a",{x:i,y:0,z:0}],["b",{x:i+2,y:0,z:0}],["c",{x:i+4,y:0,z:0}]]);
    const pairs=[["a","b"],["b","c"]];
    const input=fixture(points,pairs.map(([from,to],index)=>{
      const nodes:Record<string,string>=support?{node:from}:{from_node:from,to_node:to};
      return {id:"symbol"+index,kind:support?"support":kind,nodes};
    }),support ? pairs.map(([node],index)=>record("support","symbol"+index,{node,family:kind})) : []);
    const objects=drawModel(geometry(input),{x:i,y:0,z:0},new Map());
    const mesh=objects.find(item=>item.name==="symbol-"+kind);
    assert.ok(mesh,kind);
    assert.equal(mesh.count,2);
    for(const slot of [0,1]) {
      const matrix=new THREE.Matrix4();
      mesh.getMatrixAt(slot,matrix);
      assert.equal(mesh.userData.instanceEntityKeys[slot],entityKey({type:support?"support":"component",id:"symbol"+slot}));
      assert.deepEqual(new THREE.Vector3().setFromMatrixPosition(matrix).toArray(),[2*slot+(support?0:1),0,0]);
    }
    const positions=mesh.geometry.getAttribute("position").array;
    assert.ok(positions.length>0 && positions.every(Number.isFinite));
    const digest=createHash("sha256").update(new Uint8Array(positions.buffer)).digest("hex");
    assert.equal(hashes.has(digest),false,kind);
    hashes.add(digest);
    disposeObjectChildren(new THREE.Group().add(...objects));
  }
  assert.equal(hashes.size,kinds.length);
});

test("a coloured sleeve belongs to the chosen member, respects isolation, and releases its geometry",()=>{
  const index=geometry(cantilever());
  const rows=["end_i","end_j"].map((location,i)=>reading("X"+i,"axial","ab",i+1,"N",{
    location,component:"axial",basis:"test",coordinate_system:"element_local",sign_convention:"j-side section action"}));
  const colours=buildResultColourOverlay(index,array("member",rows),"station");
  const draw=(hidden=new Set<string>())=>drawResults(index,{x:1,y:0,z:0},new Map(),{colours},hidden);
  const [mesh]=draw();
  assert.ok(mesh instanceof THREE.Mesh);
  assert.equal(draw(new Set([entityKey({type:"pipe",id:"ab"})])).length,0);
  let geometryReleased=false,materialReleased=false;
  mesh.geometry.addEventListener("dispose",()=>{geometryReleased=true;});
  mesh.material.addEventListener("dispose",()=>{materialReleased=true;});
  disposeObjectChildren(new THREE.Group().add(mesh));
  assert.ok(geometryReleased && materialReleased);
});
