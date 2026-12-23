import * as THREE from "three";
import type { Vec3 } from "./geometry.js";
import type { ContourRing } from "./resultContour.js";
import type { ContourMeshMember } from "./resultContourMesh.js";
import { BEND_SYMBOL_RADIUS, BEND_TUBE_RADIUS, NODE_RADIUS, bendStubLength, fittingSymbols, symbolGeometry, symbolMatrix } from "./symbolGeometry.js";
import { viewFrame } from "./viewFrame.js";

const arc = BEND_SYMBOL_RADIUS * Math.PI / 2;

export function fittingPath(kind: string, from: Vec3, to: Vec3, up: Vec3, chord: number) {
  const direction = new THREE.Vector3().subVectors(to, from);
  const centre = new THREE.Vector3().lerpVectors(from, to, .5);
  const matrix = symbolMatrix(viewFrame(up), kind, centre, direction);
  const stub = kind === "bend" ? bendStubLength(chord) : 0;
  const length = kind === "bend" ? 2 * stub + arc : chord;
  return { kind, matrix, stub, length, chord };
}

/** Follow the node surface where a short station band would otherwise be hidden. */
export function visibleRadius(radius: number, distanceToEnd: number) {
  if (distanceToEnd >= NODE_RADIUS) return radius;
  return Math.max(radius, Math.sqrt(NODE_RADIUS ** 2 - distanceToEnd ** 2));
}

// Why: The nodes of a short bend can lie closer to its arc than to the arc's ends.
function clearRadius(radius: number, centre: THREE.Vector3, normal: THREE.Vector3, nodes: readonly Vec3[]) {
  return nodes.reduce((clear, node) => {
    const offset = new THREE.Vector3().subVectors(node, centre);
    const along = offset.dot(normal);
    const inside = NODE_RADIUS ** 2 - offset.lengthSq() + along ** 2;
    return inside > 0 ? Math.max(clear, along + Math.sqrt(inside)) : clear;
  }, radius);
}

// Why: Rings at the same fraction bound a hard colour change.
function at(a: ContourRing, b: ContourRing, fraction: number): ContourRing {
  if (fraction === a.fraction) return a;
  if (fraction === b.fraction) return b;
  const t = (fraction - a.fraction) / (b.fraction - a.fraction);
  return { fraction, kind: a.kind, position: a.position + (b.position - a.position) * t };
}

/** Only sleeve actual straight tube. The torus replaces the centre of a bend,
 * and the tube behind a cap ends at the symbol's origin. */
export function straightRuns(member: ContourMeshMember): ContourMeshMember[] {
  const path = member.fitting;
  if (!path) return [member];
  const { rings } = member;
  const { length, chord } = path;
  function run(start: number, end: number, offset: number): ContourMeshMember[] {
    const clipped: ContourRing[] = [];
    for (let i = 1; i < rings.length; i++) {
      const a = rings[i - 1], b = rings[i];
      const lo = Math.max(start, a.fraction), hi = Math.min(end, b.fraction);
      if (lo >= hi) continue;
      // Why: A long constant-colour interval should widen only where it meets a node.
      const cuts = [lo];
      for (const d of [NODE_RADIUS, length - NODE_RADIUS]) {
        const f = d / length;
        if (length > 2 * NODE_RADIUS && lo < f && f < hi) cuts.push(f);
      }
      cuts.push(hi);
      for (const f of cuts) {
        const ring = at(a, b, f);
        const fraction = (f * length + offset) / chord;
        const prev = clipped.at(-1);
        if (prev?.fraction !== fraction || prev.kind !== ring.kind || prev.position !== ring.position) {
          clipped.push({ ...ring, fraction });
        }
      }
    }
    return clipped.length ? [{ ...member, rings: clipped }] : [];
  }
  if (path.kind === "cap") return run(0, .5, 0);
  if (path.kind !== "bend") return run(0, 1, 0);
  const span = path.stub / path.length;
  return [...run(0, span, 0), ...run(1 - span, 1, path.chord - path.length)];
}

type Vertex = { point: THREE.Vector3; normal: THREE.Vector3; fraction: number };

// Why: Vertex colours alone lose stations inside a long face such as a flange neck.
function clip(face: Vertex[], boundary: number, above: boolean) {
  const result: Vertex[] = [];
  let a = face[face.length - 1];
  for (const b of face) {
    if ((a.fraction < boundary && b.fraction > boundary) || (a.fraction > boundary && b.fraction < boundary)) {
      const t = (boundary - a.fraction) / (b.fraction - a.fraction);
      result.push({ fraction: boundary, point: a.point.clone().lerp(b.point, t), normal: a.normal.clone().lerp(b.normal, t) });
    }
    if (above ? b.fraction >= boundary : b.fraction <= boundary) result.push(b);
    a = b;
  }
  return result;
}

export function fittingSurfaces(members: readonly ContourMeshMember[], factor: number) {
  const shapes = new Map<string, THREE.BufferGeometry>();
  const positions: number[] = [], normals: number[] = [], colours: ContourRing[] = [], indices: number[] = [];
  for (const { fitting, rings, from, to } of members) {
    if (!fitting) continue;
    const { kind, matrix, length, stub } = fitting;
    const shape = shapes.get(kind) ?? symbolGeometry(fittingSymbols[kind]);
    shapes.set(kind, shape);
    const points = shape.getAttribute("position"), normalsIn = shape.getAttribute("normal"), uv = shape.getAttribute("uv");
    function vertex(i: number): Vertex {
      const point = new THREE.Vector3().fromBufferAttribute(points, i);
      // Why: After rotating the bend symbol, the torus U coordinate increases from j to i.
      const fraction = kind === "bend" ? (stub + arc * (1 - uv.getX(i))) / length : .5 + point.x / length;
      const normal = new THREE.Vector3().fromBufferAttribute(normalsIn, i).transformDirection(matrix);
      point.applyMatrix4(matrix);
      if (kind === "bend") {
        const centre = point.clone().addScaledVector(normal, -BEND_TUBE_RADIUS);
        point.copy(centre).addScaledVector(normal, clearRadius(BEND_TUBE_RADIUS, centre, normal, [from, to]) * factor);
      }
      return { point, fraction, normal };
    }
    for (let i = 0; i < points.count; i += 3) {
      const face = [vertex(i), vertex(i + 1), vertex(i + 2)];
      const lo = Math.min(face[0].fraction, face[1].fraction, face[2].fraction);
      const hi = Math.max(face[0].fraction, face[1].fraction, face[2].fraction);
      for (let j = 1; j < rings.length; j++) {
        const a = rings[j - 1], b = rings[j];
        if (a.fraction > hi) break;
        if (b.fraction < lo || a.fraction === b.fraction) continue;
        let polygon = face;
        if (lo < a.fraction) polygon = clip(polygon, a.fraction, true);
        if (hi > b.fraction) polygon = clip(polygon, b.fraction, false);
        if (polygon.length < 3) continue;
        const first = colours.length;
        for (const { point, normal, fraction } of polygon) {
          positions.push(point.x, point.y, point.z);
          normals.push(normal.x, normal.y, normal.z);
          colours.push(at(a, b, fraction));
        }
        for (let k = 2; k < polygon.length; k++) indices.push(first, first + k - 1, first + k);
        if (hi <= b.fraction) break;
      }
    }
  }
  for (const shape of shapes.values()) shape.dispose();
  return { positions, normals, colours, indices };
}
