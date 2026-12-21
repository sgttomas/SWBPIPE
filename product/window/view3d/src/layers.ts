import * as THREE from "three";
import { endpoints, entityKey, initialUp, type Bounds3, type EntityKey, type GeometryIndex, type Member, type Vec3 } from "./geometry.js";
import { viewBounds, viewFrame } from "./viewFrame.js";
import { authoredToLocal } from "./viewportSelection.js";
import { registerGridPaletteRoles, registerInstancedRolePresentation } from "./viewportResource.js";
import { createFigureMaterial, figureEdgeOutlineFor } from "./viewportFigureMaterial.js";
import { instancedSymbols } from "./symbols.js";
import { instancedReactionForceMeshes, instancedReactionMomentMeshes, type ReactionArrowPlacement } from "./viewportReactionArrows.js";
import type { ReactionOverlay } from "./reactionOverlay.js";
import type { DeformationOverlay, RotationOverlay } from "./deformationOverlay.js";
import { instancedRotationGlyphMeshes, type RotationGlyphPlacement } from "./viewportRotationGlyph.js";
import type { ElementAxesView } from "./elementAxes.js";
import { instancedElementAxisMeshes, elementAxisDisplayLength, type ElementAxisPlacement } from "./viewportElementAxes.js";
import { buildResultContourMesh, contourMeshMembers } from "./resultContourMesh.js";
import type { Colours } from "./resultColourOverlay.js";

function spatialGroups<T>(index: GeometryIndex, entries: ReadonlyMap<EntityKey, T>): T[][] {
  const groups: T[][] = [];
  for (const chunkKeys of index.spatialChunks.map((chunk) => chunk.entityKeys)) {
    const group = chunkKeys.flatMap((key) => {
      const entry = entries.get(key);
      return entry === undefined ? [] : [entry];
    });
    if (group.length > 0) groups.push(group);
  }
  return groups;
}

function instancedPipeMeshes(
  nodes: ReadonlyMap<string, Vec3>,
  modelIndex: GeometryIndex,
  actualRadii: ReadonlyMap<EntityKey, number>,
  displaced = false
): THREE.InstancedMesh[] {
  const pipes: readonly (Member & {kind?:string})[] = [...modelIndex.members, ...modelIndex.components];
  type Span = {key:EntityKey; from:Vec3; to:Vec3; direction:THREE.Vector3; length:number};
  const validByKey = new Map<EntityKey,Span[]>();
  for (const pipe of pipes) {
    const key = entityKey({ type: "kind" in pipe ? "component" : "pipe", id: pipe.id });
    if (modelIndex.invalidGeometry.has(key)) continue;
    const positions=endpoints(nodes,pipe);
    if (!positions) continue;
    const {from,to}=positions;
    const direction = new THREE.Vector3(to.x - from.x, to.y - from.y, to.z - from.z);
    const length = direction.length();
    if (!Number.isFinite(length) || length <= 0) continue;
    const span = { key, from, to, direction, length };
    // Why: The displaced line joins nodes directly. The original line leaves room for the fitting.
    switch (displaced ? undefined : pipe.kind) {
      case "cap": {
        const end = new THREE.Vector3().lerpVectors(from,to,.5);
        validByKey.set(key,[{...span, to:end, length:length/2}]);
        break;
      }
      case "bend": {
        // Why: The quarter-circle symbol has a chord of 0.17 times the square root of two.
        const stub = length/2 - .17 / Math.SQRT2;
        if (stub <= 0) continue;
        const offset = direction.clone().multiplyScalar(stub / length);
        validByKey.set(key,[
          {...span, to:new THREE.Vector3().copy(from).add(offset), length:stub},
          {...span, from:new THREE.Vector3().copy(to).sub(offset), length:stub},
        ]);
        break;
      }
      default: validByKey.set(key,[span]);
    }
  }
  if (validByKey.size === 0) return [];
  const geometry = new THREE.CylinderGeometry(1, 1, 1, 10, 1, false);
  const material = createFigureMaterial({ edge: figureEdgeOutlineFor(geometry) });
  return spatialGroups(modelIndex, validByKey).map((group) => {
    const valid = group.flat();
    const mesh = new THREE.InstancedMesh(geometry, material, valid.length);
    const matrix = new THREE.Matrix4();
    const quaternion = new THREE.Quaternion();
    const up = new THREE.Vector3(0, 1, 0);
    const scale = new THREE.Vector3();
    const center = new THREE.Vector3();
    valid.forEach(({ key, from, to, direction, length }, instance) => {
      quaternion.setFromUnitVectors(up, direction.normalize());
      center.set(from.x / 2 + to.x / 2, from.y / 2 + to.y / 2, from.z / 2 + to.z / 2);
      const radius = actualRadii.get(key) ?? (displaced ? 0.032 : 0.052);
      scale.set(radius, length, radius);
      matrix.compose(center, quaternion, scale);
      mesh.setMatrixAt(instance, matrix);
    });
    mesh.instanceMatrix.needsUpdate = true;
    registerInstancedRolePresentation(
      mesh,
      valid.map(({ key }) => key),
      displaced ? "deformedShape" : "pipe"
    );
    return mesh;
  });
}

function instancedNodeMeshes(
  nodes: ReadonlyMap<string, Vec3>,
  index: GeometryIndex,
  displaced = false
): THREE.InstancedMesh[] {
  const validByKey = new Map(index.nodes.flatMap((node) => {
    const key = entityKey({ type: "node", id: node.id });
    return nodes.has(node.id) && !index.invalidGeometry.has(key) ? [[key, node] as const] : [];
  }));
  if (validByKey.size === 0) return [];
  const geometry = new THREE.SphereGeometry(displaced ? 0.059 : 0.095, 12, 8);
  const material = createFigureMaterial();
  return spatialGroups(index, validByKey).map((valid) => {
    const mesh = new THREE.InstancedMesh(geometry, material, valid.length);
    const matrix = new THREE.Matrix4();
    valid.forEach((node, instance) => {
      const position = nodes.get(node.id)!;
      matrix.makeTranslation(position.x, position.y, position.z);
      mesh.setMatrixAt(instance, matrix);
    });
    mesh.instanceMatrix.needsUpdate = true;
    registerInstancedRolePresentation(mesh, valid.map((node) => entityKey({ type: "node", id: node.id })), displaced ? "deformedShape" : "node");
    return mesh;
  });
}

function elementAxisGroups(view: ElementAxesView, origin: Readonly<Vec3>, index: GeometryIndex): ElementAxisPlacement[][] {
  const placements = new Map<EntityKey, ElementAxisPlacement>();
  for (const triad of view.triads.values()) {
    const key = entityKey({ type: "pipe", id: triad.pipeId });
    if (index.invalidGeometry.has(key)) continue;
    placements.set(key, { ownerKey: key, anchor: authoredToLocal(triad.origin, origin), axes: [triad.x, triad.y, triad.z], displayLength: elementAxisDisplayLength(triad.length) });
  }
  return spatialGroups(index, placements);
}

function reactionArrowGroups(
  reactions: ReactionOverlay,
  origin: Readonly<Vec3>,
  index: GeometryIndex,
  moment: boolean
): ReactionArrowPlacement[][] {
  const vectors = moment ? reactions.moments : reactions.forces;
  const nodes = new Map(index.nodes.map((node) => [node.id, node.position] as const));
  const placements = new Map<EntityKey, ReactionArrowPlacement>();
  for (const vector of vectors.values()) {
    const key = entityKey({ type: "support", id: vector.supportId });
    const position = nodes.get(vector.nodeId);
    if (!position) continue;
    if (index.invalidGeometry.has(key) || index.invalidGeometry.has(entityKey({ type: "node", id: vector.nodeId }))) continue;
    // Why: Sliding along the line of action clears the longest hanger without changing the vector.
    const anchor = new THREE.Vector3().copy(authoredToLocal(position, origin));
    const away = new THREE.Vector3().copy(vector.direction);
    if (!moment) away.negate();
    const clearance = .55 * Math.max(0, -away.dot(index.up));
    anchor.addScaledVector(away, clearance + (moment ? .22 : .11));
    placements.set(key, { ownerKey: key, anchor, direction: vector.direction, displayLength: vector.displayLength });
  }
  return spatialGroups(index, placements);
}

export function referenceGroundFromBounds(bounds: Bounds3 | null, up: Vec3 = initialUp): THREE.GridHelper {
  const frame = viewFrame(up);
  const {min:{x:minX,y:minY,z:minZ},max:{x:maxX,z:maxZ}} =
    bounds ? viewBounds(bounds,frame) : {min:{x:0,y:0,z:0},max:{x:1,z:1}};
  const size = Math.max(maxX - minX, maxZ - minZ, 1) * 1.6;
  const divisions = Math.max(4, Math.min(20, Math.round(size)));
  const helper = new THREE.GridHelper(size, divisions);
  registerGridPaletteRoles(helper, "groundGridMajor", "groundGridMinor");
  helper.position.set((minX + maxX) / 2, minY - 0.02, (minZ + maxZ) / 2);
  helper.applyMatrix4(frame);
  const material = helper.material as THREE.Material & { opacity: number };
  // Why: The transparent pass preserves the grid's draw order at full opacity.
  material.transparent = true;
  return helper;
}

function localNodes(model: GeometryIndex, origin: Vec3) {
  return new Map(model.nodes.map(node => [node.id, authoredToLocal(node.position, origin)]));
}

export function drawModel(model: GeometryIndex, origin: Vec3, radii: ReadonlyMap<EntityKey,number>) {
  const nodes = localNodes(model, origin);
  return [
    ...instancedPipeMeshes(nodes, model, radii),
    ...instancedNodeMeshes(nodes, model),
    ...instancedSymbols(model, nodes),
  ];
}

export type Overlays = Readonly<{
  deformation?: DeformationOverlay;
  rotations?: RotationOverlay;
  reactions?: ReactionOverlay;
  colours?: Colours;
  axes?: ElementAxesView;
}>;

export function drawResults(model: GeometryIndex, origin: Vec3, radii: ReadonlyMap<EntityKey,number>,
  { deformation, rotations, reactions, colours, axes }: Overlays, excluded: ReadonlySet<EntityKey>) {
  const objects: THREE.Object3D[] = [];
  if (deformation && deformation.state === "available") {
    const displaced = new Map([...deformation.nodePositions].map(([id, p]) => [id, authoredToLocal(p, origin)]));
    objects.push(...instancedPipeMeshes(displaced, model, new Map(), true), ...instancedNodeMeshes(displaced, model, true));
  }
  if (rotations) {
    const marks = new Map<EntityKey,RotationGlyphPlacement>();
    for (const node of model.nodes) {
      const vector = rotations.glyphs.get(node.id);
      if (!vector) continue;
      const ownerKey = entityKey({type:"node",id:node.id});
      const point = deformation?.nodePositions.get(node.id) ?? node.position;
      marks.set(ownerKey,{ownerKey,anchor:authoredToLocal(point,origin),...vector});
    }
    objects.push(...instancedRotationGlyphMeshes(spatialGroups(model,marks)));
  }
  if (reactions) {
    objects.push(...instancedReactionForceMeshes(reactionArrowGroups(reactions, origin, model, false)));
    objects.push(...instancedReactionMomentMeshes(reactionArrowGroups(reactions, origin, model, true)));
  }
  if (axes) objects.push(...instancedElementAxisMeshes(elementAxisGroups(axes, origin, model)));
  if (colours && colours.resolution === "station") {
    const nodes = localNodes(model, origin);
    const sleeves = contourMeshMembers(model, colours, { nodes, radii, defaultRadius: .052, excluded });
    const mesh = buildResultContourMesh([...sleeves.values()], "light");
    if (mesh) objects.push(mesh);
  }
  return objects;
}
