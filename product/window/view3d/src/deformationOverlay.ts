import type { GeometryIndex, Vec3 } from "./geometry.js";
import { directions, displacementKinds, signedComponent, triple, type Sources, type VectorComponent } from "./arraySource.js";

/** Display scale for the largest signed displacement in a metre-based drawing. */
export const NORMALIZED_DEFORMATION_DISPLAY_OFFSET = 0.65;
export const MAX_DRAWN_DEFLECTION_OFFSET = 1e15;
export type DeformationOverlay = Readonly<{
  state:"available"|"unavailable";
  readings:ReadonlyMap<string,readonly VectorComponent[]>;
  nodePositions: ReadonlyMap<string,Vec3>;
  offsets: ReadonlyMap<string,Vec3>;
  factor:number;
  phase:number;
  reason:string;
}>;

export function buildDeformationOverlay(index:GeometryIndex,source:Sources,factor?:number):DeformationOverlay {
  const readings=new Map<string,VectorComponent[]>();
  const unavailable=(reason:string):DeformationOverlay=>({
    state:"unavailable",readings,nodePositions:new Map(),offsets:new Map(),factor:0,phase:1,reason,
  });
  const ids=new Set(index.nodes.map(node=>node.id));
  for (const [position,kind] of displacementKinds.entries()) {
    const array=source.arrays.get(kind);
    if (!array) continue;
    const axis=directions[position];
    if (array.place !== "node") throw Error("Expected nodal displacements.");
    const seen=new Set<string>();
    for (const entry of array.entries) {
      const row=entry.row;
      if (!ids.has(row.entity_ref) || seen.has(row.entity_ref)) {
        throw Error("A displacement must identify one solved node per component.");
      }
      seen.add(row.entity_ref);
      const group:VectorComponent[]=readings.get(row.entity_ref)??[];
      const signed=entry.si_unit==="m" && row.metadata?.component==="nodal_displacement_"+axis &&
        signedComponent(source,array,entry,"solved_from_global_linear_system",
          sign=>sign==="positive value follows the global cartesian "+axis.toUpperCase()+" axis displacement of the node");
      group.push({key:"U"+axis.toUpperCase(),reading:entry,signed});
      readings.set(row.entity_ref,group);
    }
  }
  if (!ids.size) return unavailable("No complete node coordinates");
  const vectors=new Map<string,Vec3>();
  let maximum=0;
  for(const id of ids) {
    const vector=triple(readings.get(id)??[]);
    if (!vector) return unavailable("No simultaneous signed displacement at "+id);
    maximum=Math.max(maximum,Math.hypot(vector.x,vector.y,vector.z));
    vectors.set(id,vector);
  }
  const scale=factor??(maximum ? roundFactor125(NORMALIZED_DEFORMATION_DISPLAY_OFFSET/maximum) : 1);
  if (!(scale>0) || !Number.isFinite(scale) || maximum*scale>MAX_DRAWN_DEFLECTION_OFFSET) {
    return unavailable("Choose a finite positive drawing factor within the display range");
  }
  const nodePositions=new Map<string,Vec3>();
  const offsets=new Map<string,Vec3>();
  for(const node of index.nodes) {
    const vector=vectors.get(node.id)!;
    const offset={x:vector.x*scale,y:vector.y*scale,z:vector.z*scale};
    const point={x:node.position.x+offset.x,y:node.position.y+offset.y,z:node.position.z+offset.z};
    if (!directions.every(axis=>Number.isFinite(Math.fround(point[axis])))) return unavailable("Position outside the drawing range");
    offsets.set(node.id,offset);
    nodePositions.set(node.id,point);
  }
  return {state:"available",nodePositions,offsets,readings,factor:scale,phase:1,reason:""};
}

export function deformationAtPhase(index:GeometryIndex,overlay:DeformationOverlay,phase:number):DeformationOverlay {
  const t = Number.isFinite(phase) ? Math.min(1, Math.max(0, phase)) : 1;
  if (overlay.state !== "available" || t===overlay.phase) return overlay;
  const nodePositions = new Map<string, Vec3>();
  for (const node of index.nodes) {
    const offset = overlay.offsets.get(node.id)!;
    nodePositions.set(node.id, { x: node.position.x + offset.x * t, y: node.position.y + offset.y * t, z: node.position.z + offset.z * t });
  }
  return { ...overlay, nodePositions, phase: t };
}
const FACTOR_MANTISSAS = [1, 2, 5] as const;

/** The 1-2-5 value (…, 0.5, 1, 2, 5, 10, 20, …) nearest to `value` on a log scale. */
export function roundFactor125(value: number): number {
  if (!Number.isFinite(value) || value <= 0) return 1;
  const exponent = Math.floor(Math.log10(value));
  let best = 1;
  let bestDistance = Infinity;
  for (const power of [exponent - 1, exponent, exponent + 1]) {
    for (const mantissa of FACTOR_MANTISSAS) {
      const candidate = cleanFactor(mantissa * 10 ** power);
      const distance = Math.abs(Math.log10(candidate) - Math.log10(value));
      if (distance < bestDistance) { best = candidate; bestDistance = distance; }
    }
  }
  return best;
}

/** The next 1-2-5 value above (`direction` 1) or below (-1) `value`. */
export function stepFactor125(value: number, direction: "larger" | "smaller"): number {
  if (!Number.isFinite(value) || value <= 0) return 1;
  const exponent = Math.floor(Math.log10(value));
  const candidates = [exponent - 1, exponent, exponent + 1, exponent + 2]
    .flatMap((power) => FACTOR_MANTISSAS.map((mantissa) => cleanFactor(mantissa * 10 ** power)));
  const relative = 1e-9;
  return direction === "larger"
    ? candidates.find((candidate) => candidate > value * (1 + relative)) ?? candidates.at(-1)!
    : [...candidates].reverse().find((candidate) => candidate < value * (1 - relative)) ?? candidates[0];
}

function cleanFactor(value: number): number {
  return Number(value.toPrecision(12));
}


export const ROTATION_GLYPH_MAX_DISPLAY_LENGTH = 0.5;
export type RotationOverlay = Readonly<{
  readings: ReadonlyMap<string,readonly VectorComponent[]>;
  glyphs: ReadonlyMap<string,{axis:Vec3;displayLength:number}>;
}>;

export function buildRotationOverlay(index:GeometryIndex,source:Sources):RotationOverlay {
  const readings = new Map<string,VectorComponent[]>();
  const known = new Set(index.nodes.map(node=>node.id));
  for (const axis of directions) {
    const array = source.arrays.get("global_nodal_rotation_"+axis);
    if (!array) continue;
    if (array.place !== "node") throw Error("Expected nodal rotations.");
    const seen = new Set<string>();
    for (const entry of array.entries) {
      const id = entry.row.entity_ref;
      if (!known.has(id) || seen.has(id)) throw Error("Ambiguous rotation at "+id);
      seen.add(id);
      const group:VectorComponent[] = readings.get(id) ?? [];
      const signed = entry.si_unit === "rad" && entry.row.metadata?.component === "nodal_rotation_"+axis &&
        signedComponent(source,array,entry,"solved_from_global_linear_system",
          sign=>sign==="positive value follows the right-hand-rule rotation about the global cartesian "+axis.toUpperCase()+" axis");
      group.push({key:"R"+axis.toUpperCase(),reading:entry,signed});
      readings.set(id,group);
    }
  }
  let maximum = 0;
  const nonzero = [];
  for (const [id,group] of readings) {
    const vector = triple(group);
    if (!vector) continue;
    const length = Math.hypot(vector.x,vector.y,vector.z);
    if (!length || !Number.isFinite(length)) continue;
    nonzero.push({id,length,vector});
    maximum = Math.max(maximum,length);
  }
  const glyphs = new Map<string,{axis:Vec3;displayLength:number}>();
  for (const {id,vector:{x,y,z},length} of nonzero) {
    glyphs.set(id,{axis:{x:x/length,y:y/length,z:z/length},displayLength:ROTATION_GLYPH_MAX_DISPLAY_LENGTH*(length/maximum)});
  }
  return {readings,glyphs};
}
