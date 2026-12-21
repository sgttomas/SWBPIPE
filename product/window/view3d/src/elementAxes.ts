// Why: The kernel uses metre coordinates and checks orthogonality after normalizing X twice.
import { coordinates, unitless, type GeometryIndex, type Vec3 } from "./geometry.js";
import type { NativeModelView, NativeRecord } from "@swbpipe/app";

export type ElementAxesFrame = "local" | "global";

export type ElementAxisTriad = Readonly<{
  pipeId: string;
  /** The member's midpoint in authored coordinates. */
  origin: Vec3;
  x: Vec3;
  y: Vec3;
  z: Vec3;
  /** The member's length in model length units. */
  length: number;
}>;

export type ElementAxesView = Readonly<{
  frame: ElementAxesFrame;
  triads: ReadonlyMap<string, ElementAxisTriad>;
  /** Members with no triad, and why. */
  withheld: ReadonlyMap<string, string>;
}>;

/** The kernel's `AXIS_TOLERANCE`. */
const AXIS_TOLERANCE = 1e-12;

export const WITHHELD_REASONS = Object.freeze({
  noYReference: "no y_reference entered; no default orientation is applied",
  parallelYReference: "y_reference is zero or parallel to the member axis",
  notOrthonormal: "the solver refuses these axes: with this y_reference they are not unit, orthogonal and right-handed to 1e-12",
  nonFinite: "a coordinate or the y_reference is not a finite number",
  zeroLength: "the member has zero length",
  noLengthUnit: "the model length unit does not convert to metres here, so the solver's frame cannot be formed",
  missingNode: "an end node is missing",
  curvedBend: "realized curved bend: its end rows are in end-tangent frames"
});

/** The kernel's local frame of a straight member, or the reason the kernel would refuse it.
 * `metresPerUnit` converts the authored coordinates to the metres the kernel works in. */
export function straightMemberLocalAxes(from: Vec3, to: Vec3, yReference: Vec3 | undefined, metresPerUnit = 1):
  { x: Vec3; y: Vec3; z: Vec3 } | { reason: string } {
  const i = scale(from, metresPerUnit);
  const j = scale(to, metresPerUnit);
  if (![i, j].every(finite)) return { reason: WITHHELD_REASONS.nonFinite };
  if (!yReference) return { reason: WITHHELD_REASONS.noYReference };
  if (!finite(yReference)) return { reason: WITHHELD_REASONS.nonFinite };
  // `FrameElement::local_x_axis` (and the element-length check): the member axis normalized once.
  const elementX = normalize(subtract(j, i));
  if (!elementX) return { reason: WITHHELD_REASONS.zeroLength };
  // `FrameOrientation::from_x_axis_and_y_reference` normalizes that axis again.
  const x = normalize(elementX);
  if (!x) return { reason: WITHHELD_REASONS.zeroLength };
  const y = normalize(subtract(yReference, scale(x, dot(yReference, x))));
  if (!y) return { reason: WITHHELD_REASONS.parallelYReference };
  const z = normalize(cross(x, y));
  if (!z) return { reason: WITHHELD_REASONS.parallelYReference };
  // `FrameOrientation::new`.
  const unit = (axis: Vec3) => Math.abs(norm(axis) - 1) <= AXIS_TOLERANCE;
  const orthogonal = Math.abs(dot(x, y)) <= AXIS_TOLERANCE && Math.abs(dot(x, z)) <= AXIS_TOLERANCE && Math.abs(dot(y, z)) <= AXIS_TOLERANCE;
  const handed = subtract(cross(x, y), z);
  const rightHanded = Math.max(Math.abs(handed.x), Math.abs(handed.y), Math.abs(handed.z)) <= AXIS_TOLERANCE;
  if (!unit(x) || !unit(y) || !unit(z) || !orthogonal || !rightHanded) return { reason: WITHHELD_REASONS.notOrthonormal };
  return { x, y, z };
}

const GLOBAL_AXES = Object.freeze({
  x: Object.freeze({ x: 1, y: 0, z: 0 }),
  y: Object.freeze({ x: 0, y: 1, z: 0 }),
  z: Object.freeze({ x: 0, y: 0, z: 1 })
});

export function buildElementAxesView(model: GeometryIndex, view: NativeModelView, frame: ElementAxesFrame): ElementAxesView {
  const nodes = new Map(model.nodes.map((node) => [node.id, node.position] as const));
  const records = new Map(view.document.records.map(row => [row.id, row]));
  const triads = new Map<string, ElementAxisTriad>();
  const withheld = new Map<string, string>();
  for (const pipe of model.members) {
    const from = nodes.get(pipe.from);
    const to = nodes.get(pipe.to);
    if (!from || !to) { withheld.set(pipe.id, WITHHELD_REASONS.missingNode); continue; }
    // A display length for the triad, in authored units. Every length unit converted here is at
    // most a metre, so this never withholds a member the kernel's metre check would accept.
    const length = Math.hypot(to.x - from.x, to.y - from.y, to.z - from.z);
    if (!(length > AXIS_TOLERANCE) || !Number.isFinite(length)) { withheld.set(pipe.id, WITHHELD_REASONS.zeroLength); continue; }
    const origin = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2, z: (from.z + to.z) / 2 };
    if (frame === "global") {
      triads.set(pipe.id, { pipeId: pipe.id, origin, ...GLOBAL_AXES, length });
      continue;
    }
    const axes = straightMemberLocalAxes(from, to, localY(records.get(pipe.id)));
    if ("reason" in axes) { withheld.set(pipe.id, axes.reason); continue; }
    triads.set(pipe.id, { pipeId: pipe.id, origin, ...axes, length });
  }
  return { frame, triads, withheld };
}

function localY(record?: NativeRecord): Vec3 | undefined {
  const values = ["local_y_x", "local_y_y", "local_y_z"].map(key => unitless(record,key));
  if (coordinates(values)) {
    const [x,y,z]=values;
    return {x,y,z};
  }
}

function subtract(a: Vec3, b: Vec3): Vec3 {
  return { x: a.x - b.x, y: a.y - b.y, z: a.z - b.z };
}

function scale(a: Vec3, factor: number): Vec3 {
  return { x: a.x * factor, y: a.y * factor, z: a.z * factor };
}

function dot(a: Vec3, b: Vec3): number {
  return a.x * b.x + a.y * b.y + a.z * b.z;
}

function cross(a: Vec3, b: Vec3): Vec3 {
  return { x: a.y * b.z - a.z * b.y, y: a.z * b.x - a.x * b.z, z: a.x * b.y - a.y * b.x };
}

function norm(a: Vec3): number {
  return Math.sqrt(dot(a, a));
}

function finite(a: Vec3): boolean {
  return Number.isFinite(a.x) && Number.isFinite(a.y) && Number.isFinite(a.z);
}

// The kernel's `normalize`: refused at or below the tolerance, then scaled by the reciprocal.
function normalize(a: Vec3): Vec3 | null {
  const magnitude = norm(a);
  if (!Number.isFinite(magnitude) || magnitude <= AXIS_TOLERANCE) return null;
  return scale(a, 1 / magnitude);
}
