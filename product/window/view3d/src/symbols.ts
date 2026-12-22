import * as THREE from "three";
import { endpoints, entityKey, type EntityKey, type GeometryIndex, type Vec3 } from "./geometry.js";
import { createFigureMaterial } from "./viewportFigureMaterial.js";
import { registerInstancedRolePresentation } from "./viewportResource.js";
import { viewFrame } from "./viewFrame.js";
import { fittingSymbols, supportSymbols, symbolGeometry, symbolMatrix } from "./symbolGeometry.js";
export { fittingSymbols, supportSymbols, symbolGeometry } from "./symbolGeometry.js";

export function instancedSymbols(index: GeometryIndex, nodes: ReadonlyMap<string, Vec3>) {
  type Placement = { key: EntityKey; matrix: THREE.Matrix4 };
  const groups = new Map<string, Placement[]>();
  const frame = viewFrame(index.up);
  function add(kind: string, key: EntityKey, point: Vec3, along?: THREE.Vector3) {
    const matrix = symbolMatrix(frame, kind, point, along);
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
