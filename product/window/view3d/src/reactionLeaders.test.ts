import assert from "node:assert/strict";
import { Group, LineDashedMaterial, Mesh, Vector3 } from "three";
import { LineSegments2 } from "three/addons/lines/LineSegments2.js";
import { HALO_SELECTION_RENDER_ORDER } from "./viewportHalo.js";
import { entityKey } from "./geometry.js";
import { reactionLeaders } from "./reactionLeaders.js";
import { testWithPalette as test } from "./renderer.test.js";
import { viewportRoleHex } from "./viewportPalette.js";
import { instancedReactionForceMeshes, instancedReactionMomentMeshes } from "./viewportReactionArrows.js";
import { applyPalettePresentation, disposeObjectChildren, relativeContrastRatio } from "./viewportResource.js";

const key=(id:string)=>entityKey({type:"support",id});
const anchor=new Vector3(3,4,5);
const placement=(id:string,direction:Vector3,displayLength=.8)=>({
  ownerKey:key(id), direction, displayLength, anchor:new Vector3(1,2,3),
});

test("the profile joins its support to the force tip and the moment tail in layer coordinates",()=>{
  const other=placement("other",new Vector3(1,0,0));
  for (const sign of [-1,1]) {
    const force=placement("chosen",new Vector3(0,sign,0));
    const moment=placement("chosen",new Vector3(0,0,-sign));
    const layer=new Group();
    layer.add(new Group(),...instancedReactionForceMeshes([[other],[other,force]]),
      ...instancedReactionMomentMeshes([[moment,other]]));
    for (const mesh of layer.children) {
      mesh.position.set(2,2,2);
      if (mesh.name.includes("moment")) mesh.position.z-=sign*.22;
      mesh.updateMatrix();
    }
    const marks=reactionLeaders(layer,key("chosen"),anchor);
    assert.equal(marks.length,1);
    const [line]=marks;
    layer.add(line);
    assert.equal(line.name,"support-attachment");
    const points=line.geometry.getAttribute("position");
    const expected=[anchor,new Vector3(3,4-sign*.11,5),anchor,new Vector3(3,4,5-sign*.22)];
    assert.equal(points.count,expected.length);
    expected.forEach((point,i)=>assert.ok(new Vector3().fromBufferAttribute(points,i).distanceTo(point)<1e-6));
    assert.ok(line.material instanceof LineDashedMaterial);
    assert.equal(line.material.depthWrite,false);
    assert.equal(line.material.transparent,true);
    assert.equal(line.material.dashSize,.05);
    assert.equal(line.material.gapSize,.035);
    const distance=line.geometry.getAttribute("lineDistance");
    assert.ok(Math.abs(distance.getX(1)-distance.getX(0)-.11)<1e-6);
    assert.ok(Math.abs(distance.getX(3)-distance.getX(2)-.22)<1e-6);
    assert.equal(line.userData.viewportPaletteRole,"reactionForce");
    const [rim,stroke,outer,inner]=line.children;
    assert.ok(rim instanceof LineSegments2 && rim.material.linewidth>1);
    assert.ok(stroke instanceof LineSegments2 && stroke.geometry===rim.geometry);
    assert.ok(stroke.material.dashed && stroke.material.linewidth>1 && stroke.material.linewidth<rim.material.linewidth);
    assert.equal(stroke.material.gapSize,line.material.gapSize);
    assert.equal(stroke.material.dashSize,line.material.dashSize);
    assert.ok(outer instanceof Mesh && inner instanceof Mesh);
    assert.ok(outer.position.equals(anchor) && inner.position.equals(anchor));
    assert.ok(outer.geometry.parameters.radius>inner.geometry.parameters.radius);
    let previous=HALO_SELECTION_RENDER_ORDER;
    for (const mark of [rim,stroke,line,outer,inner]) {
      assert.ok(mark.renderOrder>previous && mark.renderOrder<10_000);
      assert.ok(mark.material.transparent && !mark.material.depthTest && !mark.material.depthWrite);
      previous=mark.renderOrder;
    }
    for (const [i,point] of expected.entries()) {
      const positions=rim.geometry.getAttribute(i%2 ? "instanceEnd" : "instanceStart");
      assert.ok(new Vector3().fromBufferAttribute(positions,Math.floor(i/2)).distanceTo(point)<1e-6);
    }
    for (const theme of ["light","dark"] as const) {
      applyPalettePresentation([layer],theme);
      const ink=line.material.color.getHex(), ground=rim.material.color.getHex();
      assert.equal(ink,viewportRoleHex(theme,"reactionForce"));
      assert.ok(relativeContrastRatio(ink,ground)>4.5);
      assert.equal(stroke.material.color.getHex(),ink);
      assert.equal(outer.material.color.getHex(),ground);
      assert.equal(inner.material.color.getHex(),ink);
    }
    disposeObjectChildren(layer);
  }
});

test("no leader appears at a missing or zero reaction, even with a neighbouring arrow",()=>{
  const layer=new Group();
  const up=new Vector3(0,1,0);
  layer.add(...instancedReactionForceMeshes([[placement("other",up),placement("zero",up,0)]]),
    ...instancedReactionMomentMeshes([[placement("zero",new Vector3())]]));
  assert.deepEqual(reactionLeaders(layer,key("zero"),anchor),[]);
  assert.deepEqual(reactionLeaders(layer,key("missing"),anchor),[]);
  const [line]=reactionLeaders(layer,key("other"),anchor);
  assert.equal(line.geometry.getAttribute("position").count,2);
  layer.add(line);
  disposeObjectChildren(layer);
});
