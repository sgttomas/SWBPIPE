// The contour tube drawn over a member (survey item A4):
// a sleeve slightly wider than the member's own tube, from its first stated station to its last,
// with a ring of vertices at each of `contourRings` and a vertex colour per ring for each theme.
// The GPU blends colour linearly between two rings; the rings are close enough on the scale that
// the blend follows it. Fittings also carry these colours on their visible symbol faces.
// One merged mesh, built when the overlay, threshold,
// geometry or visibility changes and never per frame. Display only: it is not picked, not haloed
// and not registered for selection; the member's own tube stays underneath, unchanged.

import * as THREE from "three";
import { fittingPath, fittingSurfaces, straightRuns, visibleRadius } from "./componentContour.js";
import type { GeometryIndex, Member, Fitting, Vec3 } from "./geometry.js";
import { entityKey, type EntityKey } from "./geometry.js";
import { type ResultColourOverlay } from "./resultColourOverlay.js";
import { contourRings, type ContourRing } from "./resultContour.js";
import { createFigureMaterial } from "./viewportFigureMaterial.js";
import { resultNoValueHex, resultScaleHex, viewportRoleHex, type ViewportPaletteTheme } from "./viewportPalette.js";

/** The sleeve's radius over the member's tube radius: wide enough that its inscribed polygon
 * clears the tube's ten-sided circumcircle, so the sleeve hides the tube along its length. */
export const CONTOUR_RADIUS_FACTOR = 1.12;
export const CONTOUR_RADIAL_SEGMENTS = 8;

/** The most a station band reaches either side of its station, as a fraction of the member: a
 * sixteenth, so bands of the quarter-point grid never meet. */
export const CONTOUR_BAND_MAX_HALF_FRACTION = 1 / 16;

/**
 * A station band's half-length as a fraction of the member: the sleeve's radius (so the band is
 * one sleeve diameter long, a mark the size of the pipe it sits on), at most
 * `CONTOUR_BAND_MAX_HALF_FRACTION` of the member.
 */
export function contourBandHalfFraction(tubeRadius: number, memberLength: number): number {
  if (!(memberLength > 0) || !(tubeRadius > 0)) return 0;
  return Math.min(CONTOUR_BAND_MAX_HALF_FRACTION, (tubeRadius * CONTOUR_RADIUS_FACTOR) / memberLength);
}

export type ContourMeshMember = Readonly<{
  key: EntityKey;
  from: Readonly<Vec3>;
  to: Readonly<Vec3>;
  /** The member's own tube radius in the drawing. */
  radius: number;
  rings: readonly ContourRing[];
  fitting?: ReturnType<typeof fittingPath>;
}>;

/** The members drawn along their length: those with two or more stated stations and a drawable
 * axis, minus `excluded` (hidden or dimmed members, which keep their own tube's presentation). */
export function contourMeshMembers(
  model: GeometryIndex,
  overlay: ResultColourOverlay | null,
  options: {
    nodes: ReadonlyMap<string, Readonly<Vec3>>;
    radii: ReadonlyMap<EntityKey, number>;
    defaultRadius: number;
    threshold?: number | null;
    excluded?: ReadonlySet<EntityKey>;
  }
): Map<EntityKey, ContourMeshMember> {
  const members = new Map<EntityKey, ContourMeshMember>();
  if (!overlay || overlay.state !== "available" || overlay.resolution !== "station" || overlay.maximum === null) return members;
  const pipes: readonly (Member | Fitting)[] = [...model.members, ...model.components];
  for (const pipe of pipes) {
    const member = overlay.members.get(pipe.id);
    const key = entityKey({ type: "kind" in pipe ? "component" : "pipe", id: pipe.id });
    if (!member || member.stations.length < 2 || options.excluded?.has(key) || model.invalidGeometry.has(key)) continue;
    const from = options.nodes.get(pipe.from);
    const to = options.nodes.get(pipe.to);
    if (!from || !to) continue;
    const length = Math.hypot(to.x - from.x, to.y - from.y, to.z - from.z);
    if (!Number.isFinite(length) || length <= 0) continue;
    const radius = options.radii.get(key) ?? options.defaultRadius;
    const fitting = "kind" in pipe ? fittingPath(pipe.kind, from, to, model.up, length) : undefined;
    const rings = contourRings(member.stations, {
      maximum: overlay.maximum,
      threshold: options.threshold ?? null,
      bandHalfFraction: contourBandHalfFraction(radius, fitting?.length ?? length)
    });
    if (rings.length < 2) continue;
    members.set(key, Object.freeze({ key, from, to, radius, rings, fitting }));
  }
  return members;
}

/** A ring's colour in one theme: its position on the result scale, the plain pipe colour under the
 * threshold, or the no-value colour. */
export function contourRingHex(theme: ViewportPaletteTheme, ring: ContourRing): number {
  if (ring.kind === "value") return resultScaleHex(theme, ring.position);
  if (ring.kind === "below") return viewportRoleHex(theme, "pipe");
  return resultNoValueHex(theme);
}

type ContourColours = Readonly<Record<ViewportPaletteTheme, Float32Array>>;
const scratchColour = new THREE.Color();

/**
 * One merged sleeve mesh for a group of members, painted for `theme`. The mesh keeps both themes'
 * vertex colours, so a theme change rewrites the colour attribute in place (`paintResultContourTheme`).
 */
export function buildResultContourMesh(members: readonly ContourMeshMember[], theme: ViewportPaletteTheme): THREE.Mesh | null {
  const segments = CONTOUR_RADIAL_SEGMENTS;
  const tubes = members.flatMap(straightRuns);
  const surfaces = fittingSurfaces(members, CONTOUR_RADIUS_FACTOR);
  const ringCount = tubes.reduce((count, member) => count + member.rings.length, 0);
  const size = (ringCount * segments + surfaces.colours.length) * 3;
  if (!size) return null;
  const positions = new Float32Array(size);
  const normals = new Float32Array(size);
  const colours: ContourColours = { light: new Float32Array(size), dark: new Float32Array(size) };
  const indices: number[] = [];
  const axis = new THREE.Vector3();
  const u = new THREE.Vector3();
  const v = new THREE.Vector3();
  const helper = new THREE.Vector3();
  const radial = new THREE.Vector3();
  let vertex = 0;
  for (const member of tubes) {
    axis.set(member.to.x - member.from.x, member.to.y - member.from.y, member.to.z - member.from.z);
    const length = axis.length();
    axis.divideScalar(length);
    helper.set(Math.abs(axis.y) < 0.9 ? 0 : 1, Math.abs(axis.y) < 0.9 ? 1 : 0, 0);
    u.crossVectors(axis, helper).normalize();
    v.crossVectors(axis, u).normalize();
    const first = vertex;
    member.rings.forEach((ring) => {
      const distance = length * Math.min(ring.fraction, 1 - ring.fraction);
      const radius = (member.fitting ? visibleRadius(member.radius, distance) : member.radius) * CONTOUR_RADIUS_FACTOR;
      const light = scratchColour.setHex(contourRingHex("light", ring));
      const [lr, lg, lb] = [light.r, light.g, light.b];
      const dark = scratchColour.setHex(contourRingHex("dark", ring));
      const [dr, dg, db] = [dark.r, dark.g, dark.b];
      for (let segment = 0; segment < segments; segment += 1) {
        const angle = (segment / segments) * Math.PI * 2;
        radial.copy(u).multiplyScalar(Math.cos(angle)).addScaledVector(v, Math.sin(angle));
        const at = vertex * 3;
        positions[at] = member.from.x + axis.x * length * ring.fraction + radial.x * radius;
        positions[at + 1] = member.from.y + axis.y * length * ring.fraction + radial.y * radius;
        positions[at + 2] = member.from.z + axis.z * length * ring.fraction + radial.z * radius;
        normals[at] = radial.x;
        normals[at + 1] = radial.y;
        normals[at + 2] = radial.z;
        colours.light[at] = lr; colours.light[at + 1] = lg; colours.light[at + 2] = lb;
        colours.dark[at] = dr; colours.dark[at + 1] = dg; colours.dark[at + 2] = db;
        vertex += 1;
      }
    });
    for (let ring = 0; ring + 1 < member.rings.length; ring += 1) {
      for (let segment = 0; segment < segments; segment += 1) {
        const a = first + ring * segments + segment;
        const b = first + ring * segments + ((segment + 1) % segments);
        const c = a + segments;
        const d = b + segments;
        // Counter-clockwise seen from outside: (u, v, axis) is right-handed, so the faces point out.
        indices.push(a, b, c, b, d, c);
      }
    }
  }
  positions.set(surfaces.positions, vertex * 3);
  normals.set(surfaces.normals, vertex * 3);
  for (const index of surfaces.indices) indices.push(vertex + index);
  // Adjacent symbol faces repeat the same scale positions many times.
  const painted = new Map<number | string, number>();
  for (const ring of surfaces.colours) {
    const key = ring.kind === "value" ? ring.position : ring.kind;
    const previous = painted.get(key);
    const start = vertex++ * 3;
    if (previous === undefined) {
      painted.set(key, start);
      scratchColour.setHex(contourRingHex("light", ring)).toArray(colours.light, start);
      scratchColour.setHex(contourRingHex("dark", ring)).toArray(colours.dark, start);
    } else {
      colours.light.copyWithin(start, previous, previous + 3);
      colours.dark.copyWithin(start, previous, previous + 3);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("normal", new THREE.BufferAttribute(normals, 3));
  geometry.setAttribute("color", new THREE.BufferAttribute(colours[theme].slice(), 3));
  geometry.setIndex(indices);
  geometry.computeBoundingSphere();
  const material = createFigureMaterial();
  material.vertexColors = true;
  // Keep the overlay in front of coincident symbol faces while retaining depth testing.
  if (surfaces.indices.length) {
    material.polygonOffset = true;
    material.polygonOffsetFactor = -1;
    material.polygonOffsetUnits = -1;
  }
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = "viewport-result-contour";
  mesh.userData.viewportContourColours = colours;
  mesh.userData.viewportContourMembers = Object.freeze(members.map((member) => member.key));
  // The sleeve is a display of the members beneath it; it is never a pick target.
  mesh.raycast = () => {};
  return mesh;
}

/** Rewrites a contour sleeve's vertex colours for a theme, in place. Any other object is untouched. */
export function paintResultContourTheme(object: THREE.Object3D, theme: ViewportPaletteTheme): void {
  const colours = object.userData.viewportContourColours as ContourColours | undefined;
  if (!colours || !(object instanceof THREE.Mesh)) return;
  const attribute = object.geometry.getAttribute("color") as THREE.BufferAttribute | undefined;
  if (!attribute) return;
  (attribute.array as Float32Array).set(colours[theme]);
  attribute.needsUpdate = true;
}
