import * as THREE from "three";
import { LineMaterial } from "three/addons/lines/LineMaterial.js";
import { LineSegments2 } from "three/addons/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/addons/lines/LineSegmentsGeometry.js";
import { HALO_SELECTION_RENDER_ORDER } from "./viewportHalo.js";
import type { EntityKey } from "./geometry.js";
import { registerPaletteRole, type ViewportResource } from "./viewportResource.js";

// Why: A force arrives at the pipe. A moment starts at the pipe and points away.
const nearEnd=new Map([
  ["viewport-reaction-force-head",.5],
  ["viewport-reaction-moment-shaft",-.5],
]);

/** Join the inspected support to its arrow tips and tails across the symbol clearance. */
export function reactionLeaders(layer:THREE.Group, key:EntityKey, anchor:THREE.Vector3) {
  const points:THREE.Vector3[]=[];
  for (const mesh of layer.children) if (mesh instanceof THREE.InstancedMesh) {
    const end=nearEnd.get(mesh.name);
    if (end===undefined) continue;
    const index=mesh.userData.instanceEntityKeys.indexOf(key);
    if (index<0) continue;
    const pose=new THREE.Matrix4();
    mesh.getMatrixAt(index,pose);
    points.push(anchor,new THREE.Vector3(0,end,0).applyMatrix4(pose).applyMatrix4(mesh.matrix));
  }
  if (!points.length) return [];
  // Why: A projected node or the support itself can hide the join. Give the dashes a
  // contrasting ground over the figure and halo, below the selection diamond.
  const overlay={depthTest:false,depthWrite:false,transparent:true,toneMapped:false};
  const rim=new LineSegments2(new LineSegmentsGeometry().setPositions(points.flatMap(p=>p.toArray())),
    new LineMaterial({...overlay,linewidth:3}));
  rim.renderOrder=HALO_SELECTION_RENDER_ORDER+1;
  registerPaletteRole(rim,"reactionRim");
  const lines=new THREE.LineSegments(new THREE.BufferGeometry().setFromPoints(points),
    new THREE.LineDashedMaterial({...overlay,dashSize:.05,gapSize:.035}));
  lines.name="support-attachment";
  lines.computeLineDistances();
  registerPaletteRole(lines,"reactionForce");
  // Why: WebGL draws the centre line one device pixel wide. A softer stroke underneath
  // keeps the same dashes legible on high-density displays.
  const stroke=new LineSegments2(rim.geometry,new LineMaterial({...overlay,linewidth:1.5,opacity:.7,dashed:true,
    dashSize:lines.material.dashSize,gapSize:lines.material.gapSize}));
  stroke.computeLineDistances();
  registerPaletteRole(stroke,"reactionForce");
  stroke.renderOrder=rim.renderOrder+1;
  lines.renderOrder=stroke.renderOrder+1;
  lines.add(rim,stroke);
  for (const [radius,role] of [[.056,"reactionRim"],[.032,"reactionForce"]] as const) {
    const dot=new THREE.Mesh(new THREE.SphereGeometry(radius,16,12),new THREE.MeshBasicMaterial(overlay));
    dot.position.copy(anchor);
    dot.renderOrder=lines.renderOrder+(role==="reactionRim"?1:2);
    registerPaletteRole(dot,role);
    lines.add(dot);
  }
  return [lines];
}

/** Reserve the fitted symbol, both arrows and the intervening leaders for the drawing. */
export function profileObstacle(resource:ViewportResource, key:EntityKey, width:number, height:number) {
  const {camera,modelLayer,resultLayer}=resource;
  const clip=new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse);
  const bounds=new THREE.Box3();
  const pose=new THREE.Matrix4();
  for (const layer of [modelLayer,resultLayer]) for (const mesh of layer.children) {
    if (!(mesh instanceof THREE.InstancedMesh)) continue;
    if (!mesh.name.startsWith("symbol-") && !mesh.name.startsWith("viewport-reaction-")) continue;
    const keys:EntityKey[]=mesh.userData.instanceEntityKeys;
    for (let i=0;i<mesh.count;i++) {
      if (keys[i]!==key) continue;
      mesh.getMatrixAt(i,pose);
      if (!mesh.geometry.boundingBox) mesh.geometry.computeBoundingBox();
      bounds.union(mesh.geometry.boundingBox!.clone().applyMatrix4(pose.premultiply(mesh.matrixWorld).premultiply(clip)));
    }
  }
  if (bounds.isEmpty()) return;
  // Why: The attachment is at the camera target. A hanger and both arrows can all lie below it.
  bounds.expandByPoint(new THREE.Vector3());
  return {left:(1+bounds.min.x)*width/2-6,top:(1-bounds.max.y)*height/2-6,
    right:(1+bounds.max.x)*width/2+6,bottom:(1-bounds.min.y)*height/2+6};
}
