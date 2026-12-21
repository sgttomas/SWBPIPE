import { testWithPalette as test } from "./renderer.test.js";
import assert from "node:assert/strict";
import { array, reading, readings } from "./fixture.test.js";
import { rotationKinds, type Sources } from "./arraySource.js";
import { buildDeformationOverlay, buildRotationOverlay } from "./deformationOverlay.js";
import { geometry } from "./geometry.js";
import { drawResults } from "./layers.js";
import * as THREE from "three";

function rotationInput(a:number[],b:(number|null)[]): Sources {
  const source=readings();
  const arrays=new Map(source.arrays);
  rotationKinds.forEach((kind,i)=>{
    const axis="xyz"[i];
    arrays.set(kind,array("node",[a,b].map((coords,j)=>reading(["a","b"][j]+axis,kind,["a","b"][j],coords[i],"rad",{
      component:"nodal_rotation_"+axis,location:"node",coordinate_system:"global",basis:"solved_from_global_linear_system",
      sign_convention:"positive value follows the right-hand-rule rotation about the global cartesian "+axis.toUpperCase()+" axis",
    }))));
  });
  return {...source,arrays};
}

test("rotation glyphs follow the global axes, anchor at the deflected node and scale together",()=>{
  const source=rotationInput([0,0,-2.5],[3,-4,0]);
  const index=geometry(source.view);
  const deformation=buildDeformationOverlay(index,source,1000);
  const before=structuredClone(deformation);
  const rotations=buildRotationOverlay(index,source);
  assert.deepEqual(rotations.glyphs.get("b"),{axis:{x:.6,y:-.8,z:0},displayLength:.5});
  assert.deepEqual(rotations.glyphs.get("a")?.axis,{x:0,y:0,z:-1});
  assert.equal(rotations.glyphs.get("a")?.displayLength,.25);
  const items=drawResults(index,{x:0,y:0,z:0},new Map(),{deformation,rotations},new Set());
  const shaft=items.find(item=>item.name==="viewport-rotation-glyph-shaft");
  assert.ok(shaft instanceof THREE.InstancedMesh);
  const matrix=new THREE.Matrix4();
  shaft.getMatrixAt(1,matrix);
  const centre=new THREE.Vector3().setFromMatrixPosition(matrix);
  assert.ok(centre.x>2 && centre.y<.4 && Math.abs(centre.z+.1)<1e-7);
  assert.deepEqual(deformation,before);
});

test("a solved zero has readings and no rotation glyph, and a missing or unsigned axis stays missing",()=>{
  for(const input of [rotationInput([0,0,0],[0,0,0]),rotationInput([0,0,0],[1,null,3])]) {
    const overlay=buildRotationOverlay(geometry(input.view),input);
    assert.equal(overlay.readings.size,2);
    assert.equal(overlay.glyphs.size,0);
  }
  const source=rotationInput([1,2,3],[1,-2,3]);
  for (const kind of rotationKinds) {
    const arrays=new Map(source.arrays);
    const axis=arrays.get(kind)!;
    for (const entries of [[],axis.entries.map(e=>({...e,si_unit:"deg"}))]) {
      arrays.set(kind,{...axis,entries});
      assert.equal(buildRotationOverlay(geometry(source.view),{...source,arrays}).glyphs.size,0);
    }
    arrays.set(kind,{...axis,entries:[...axis.entries,axis.entries[0]]});
    assert.throws(()=>buildRotationOverlay(geometry(source.view),{...source,arrays}),/Ambiguous/);
  }
});

test("only complete signed components at known nodes can be used for a rotation or displacement",()=>{
  const source=rotationInput([0,0,1],[1,2,3]);
  const index=geometry(source.view);
  for (const [kind,draw] of [
    ["global_nodal_displacement_x",buildDeformationOverlay],
    ["global_nodal_rotation_x",buildRotationOverlay],
  ] as const) {
    const axis=source.arrays.get(kind)!;
    const first=axis.entries[0];
    const show=(value:typeof axis)=>draw(index,{...source,arrays:new Map(source.arrays).set(kind,value)});
    assert.throws(()=>show({...axis,place:"member"}),/nodal/);
    const extra={...first,row:{...first.row,entity_ref:"missing"}};
    assert.throws(()=>show({...axis,entries:[extra]}),/node|rotation/);
    for (const patch of [{si_unit:"mm"},{row:{...first.row,metadata:undefined}},
      {row:{...first.row,metadata:{...first.row.metadata!,sign_convention:"inverted"}}}]) {
      const overlay=show({...axis,entries:[{...first,...patch},axis.entries[1]]});
      assert.equal(overlay.readings.get("a")?.[0].signed,false);
    }
  }
  const enormous=Number.MAX_VALUE;
  const rotations=rotationInput([enormous,-enormous,enormous],[0,1,0]);
  const result=buildRotationOverlay(index,rotations);
  assert.deepEqual([...result.glyphs.keys()],["b"]);
  assert.match(buildDeformationOverlay(index,{...source,arrays:new Map()}).reason,/signed displacement/);
  const blank={...index,nodes:[]};
  assert.match(buildDeformationOverlay(blank,{...source,arrays:new Map()}).reason,/coordinates/);
  const distant={...index,nodes:index.nodes.map(node=>({...node,position:{x:1e42,y:0,z:0}}))};
  assert.match(buildDeformationOverlay(distant,source).reason,/outside the drawing range/);
});

test("a missing rotation leaves its node without a glyph while a signed one uses the original position",()=>{
  const data=rotationInput([0,0,0],[0,1,0]);
  const index=geometry(data.view);
  const rotations=buildRotationOverlay(index,data);
  const parts=drawResults(index,{x:1,y:0,z:0},new Map(),{rotations},new Set());
  const shaft=parts.find(item=>item.name==="viewport-rotation-glyph-shaft");
  assert.ok(shaft instanceof THREE.InstancedMesh);
  assert.equal(shaft.count,1);
  const matrix=new THREE.Matrix4();
  shaft.getMatrixAt(0,matrix);
  const position=new THREE.Vector3().setFromMatrixPosition(matrix);
  assert.equal(position.x,1);
  assert.ok(position.y>0);
  assert.equal(position.z,0);
});

test("small rotation directions remain normalized and an incorrect component label cannot produce a glyph",()=>{
  const source=rotationInput([0,0,0],[0,.125,0]);
  const index=geometry(source.view);
  assert.deepEqual(buildRotationOverlay(index,source).glyphs.get("b"),{axis:{x:0,y:1,z:0},displayLength:.5});
  const kind=rotationKinds[1];
  const array=source.arrays.get(kind)!;
  const entries=array.entries.map(item=>({...item,row:{...item.row,metadata:{...item.row.metadata!,component:"other"}}}));
  const changed={...source,arrays:new Map(source.arrays).set(kind,{...array,entries})};
  assert.equal(buildRotationOverlay(index,changed).glyphs.size,0);
  const duplicate={...source,arrays:new Map(source.arrays).set(kind,{...array,entries:[...entries,entries[1]]})};
  assert.throws(()=>buildRotationOverlay(index,duplicate),{message:"Ambiguous rotation at b"});
});
