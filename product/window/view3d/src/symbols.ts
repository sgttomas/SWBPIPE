import * as THREE from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import { endpoints, entityKey, type EntityKey, type GeometryIndex, type Vec3 } from "./geometry.js";
import { createFigureMaterial } from "./viewportFigureMaterial.js";
import { registerInstancedRolePresentation } from "./viewportResource.js";
import { viewFrame } from "./viewFrame.js";

// Why: The glyphs share the local run direction +X and attach at their local origin.
const box = (x: number, y: number, z: number) => new THREE.BoxGeometry(x, y, z);
const cylinder = (r: number, h: number) => new THREE.CylinderGeometry(r, r, h, 16);
const disc = (r: number, w: number) => cylinder(r, w).rotateZ(-Math.PI / 2);
const ring = (r: number, w: number) => new THREE.TorusGeometry(r, w, 8, 24);
const pair = (part: () => THREE.BufferGeometry, dx: number) =>
  [-dx, dx].map(x => part().translate(x, 0, 0));
const post = () => cylinder(.027, .3).translate(0, -.15, 0);
const foot = () => box(.36, .045, .25).translate(0, -.35, 0);
const spring = (turns: number) => {
  const path = [];
  for (let i = 0; i <= 12 * turns; i++) {
    const phase = i * Math.PI / 6;
    path.push(new THREE.Vector3(.099 * Math.cos(phase), -.09 - .25 * i / (12 * turns), .099 * Math.sin(phase)));
  }
  return new THREE.TubeGeometry(new THREE.CatmullRomCurve3(path), turns * 12, .018, 7);
};

type Parts = () => THREE.BufferGeometry[];
export const fittingSymbols: Readonly<Record<string, Parts>> = {
  bend: () => [new THREE.TorusGeometry(.17, .071, 10, 20, Math.PI / 2).translate(-.09, -.09, 0)],
  tee: () => [disc(.094, .38), cylinder(.082, .23).translate(0, .11, 0)],
  branch: () => [disc(.085, .38), cylinder(.066, .29).translate(0, .13, 0).rotateZ(-Math.PI / 4)],
  olet: () => [new THREE.CylinderGeometry(.06, .14, .16, 16).translate(0, .08, 0),
    cylinder(.077, .056).translate(0, .19, 0)],
  reducer: () => [new THREE.CylinderGeometry(.06, .158, .38, 16).rotateZ(-Math.PI / 2)],
  valve: () => [new THREE.ConeGeometry(.14, .18, 16).rotateZ(-Math.PI / 2).translate(-.09, 0, 0),
    new THREE.ConeGeometry(.14, .18, 16).rotateZ(Math.PI / 2).translate(.09, 0, 0),
    cylinder(.025, .24).translate(0, .12, 0), ring(.115, .024).rotateX(Math.PI / 2).translate(0, .24, 0)],
  flange: () => [...pair(() => disc(.17, .055), .045), disc(.082, .28)],
  expansion_joint: () => [disc(.09, .4), ...[-2, -1, 0, 1, 2].map(i => disc(.148, .045).translate(.079 * i, 0, 0))],
  rigid: () => [box(.4, .195, .195), ...pair(() => box(.042, .255, .255), .17)],
  instrument: () => [cylinder(.027, .16).translate(0, .08, 0), ring(.107, .022).translate(0, .24, 0),
    box(.02, .101, .02).translate(0, .05, 0).rotateZ(-Math.PI / 4).translate(0, .24, 0)],
  cap: () => [new THREE.SphereGeometry(.141, 16, 8, 0, Math.PI * 2, 0, Math.PI / 2).rotateZ(-Math.PI / 2),
    disc(.147, .035)],
  unclassified: () => [new THREE.OctahedronGeometry(.2)],
};
export const supportSymbols: Readonly<Record<string, Parts>> = {
  anchor: () => [box(.28, .30, .25).translate(0, -.17, 0), foot()],
  guide: () => [...pair(() => box(.052, .38, .214), .136).map(part => part.translate(0, -.14, 0)), foot()],
  line_stop: () => [post(), ...pair(() => disc(.135, .042), .07), foot()],
  rest: () => [new THREE.ConeGeometry(.187, .29, 4).translate(0, -.193, 0), foot()],
  gap: () => [box(.23, .054, .19).translate(0, -.094, 0),
    box(.23, .054, .19).translate(0, -.237, 0), cylinder(.04, .08).translate(0, -.29, 0), foot()],
  friction: () => [box(.29, .1, .2).translate(0, -.09, 0),
    ...pair(() => cylinder(.075, .23).rotateX(Math.PI / 2), .085).map(part => part.translate(0, -.225, 0)), foot()],
  linear_spring: () => [spring(3), cylinder(.03, .1).translate(0, -.05, 0), foot()],
  variable_spring_hanger: () => [spring(4), post(), box(.28, .03, .17).translate(0, -.37, 0),
    ring(.067, .019).translate(0, -.44, 0)],
  spring_hanger: () => [spring(2), post(), ring(.075, .022).translate(0, -.395, 0)],
  constant_effort_support: () => [post(), ring(.161, .037).translate(0, -.238, 0),
    box(.36, .035, .061).rotateZ(Math.PI / 4).translate(0, -.238, 0)],
  snubber: () => [post(), cylinder(.085, .18).translate(0, -.24, 0),
    ...pair(() => box(.04, .18, .13), .102).map(part => part.translate(0, -.24, 0)), foot()],
  undefined: () => [new THREE.TetrahedronGeometry(.16).translate(0, -.22, 0), post()],
};

export function symbolGeometry(parts: Parts): THREE.BufferGeometry {
  const objects = parts();
  const unindexed = objects.map(part => part.index ? part.toNonIndexed() : part);
  const geometry = mergeGeometries(unindexed);
  for (const part of new Set([...objects, ...unindexed])) part.dispose();
  if (!geometry) throw Error("Cannot assemble the drawing symbol");
  return geometry;
}

export function instancedSymbols(index: GeometryIndex, nodes: ReadonlyMap<string, Vec3>) {
  type Placement = { key: EntityKey; matrix: THREE.Matrix4 };
  const groups = new Map<string, Placement[]>();
  const frame = viewFrame(index.up);
  function add(kind: string, key: EntityKey, point: Vec3, along?: THREE.Vector3) {
    const matrix = frame.clone();
    if (along?.lengthSq()) {
      const right = new THREE.Vector3().setFromMatrixColumn(frame,0);
      const turn = new THREE.Quaternion().setFromUnitVectors(right, along.normalize());
      matrix.premultiply(new THREE.Matrix4().makeRotationFromQuaternion(turn));
      if (kind === "bend") matrix.multiply(new THREE.Matrix4().makeRotationZ(Math.PI/4));
    }
    matrix.setPosition(point.x, point.y, point.z);
    const placements = groups.get(kind) ?? [];
    placements.push({ key, matrix });
    groups.set(kind, placements);
  }
  for (const { family, node, id } of index.supports) {
    const point = nodes.get(node);
    if (point) add(family, entityKey({ type: "support", id }), point);
  }
  for (const fitting of index.components) {
    const span=endpoints(nodes,fitting);
    if (!span) continue;
    const {from:a,to:b}=span;
    const {kind,id}=fitting;
    const point = { x: a.x / 2 + b.x / 2, y: a.y / 2 + b.y / 2, z: a.z / 2 + b.z / 2 };
    add(kind, entityKey({ type: "component", id }), point, new THREE.Vector3(b.x - a.x, b.y - a.y, b.z - a.z));
  }
  return [...groups].map(([kind, placements]) => {
    const support = Object.hasOwn(supportSymbols, kind);
    const symbols = support ? supportSymbols : fittingSymbols;
    if (!Object.hasOwn(symbols, kind)) throw Error("No symbol for " + kind);
    const mesh = new THREE.InstancedMesh(symbolGeometry(symbols[kind]), createFigureMaterial(), placements.length);
    placements.forEach(({ matrix }, i) => mesh.setMatrixAt(i, matrix));
    mesh.instanceMatrix.needsUpdate = true;
    mesh.name = "symbol-" + kind;
    registerInstancedRolePresentation(mesh, placements.map(p => p.key), support ? "support" : "componentRigid");
    return mesh;
  });
}
