import { resultPlace, type ResultNames, type ViewArray, type ViewReading } from "@swbpipe/app";
import { stateSlot, statesFor, type StateName } from "./supportState.js";
import type { EntityKey, GeometryIndex } from "./geometry.js";
import { viewportTokenColour, resultNoValueHex, resultScaleHex, type ViewportPaletteTheme } from "./viewportPalette.js";

export type ResultColourResolution = "member" | "station";
export type ColourScale = "absolute" | "maximum" | "minimum";

/**
 * The product's fixed result-station grid: the `metadata.location` tokens the solve routes state
 * for a member's stations, as fractions of the member from its From node (end_i) to its To node
 * (end_j). Any other location (a governing station, a node, a summary) states no position.
 */
export const RESULT_STATION_FRACTIONS: Readonly<Record<string, number>> = Object.freeze({
  end_i: 0,
  quarter_1: 0.25,
  midspan: 0.5,
  quarter_3: 0.75,
  end_j: 1
});

export function stationFraction(location: string | null | undefined): number | null {
  return typeof location === "string" && Object.hasOwn(RESULT_STATION_FRACTIONS, location) ? RESULT_STATION_FRACTIONS[location] : null;
}

export function stationName(station:string) {
  if (station==="end_i") return "End i";
  if (station==="end_j") return "End j";
  return station.replaceAll("_"," ");
}

/** The producer's statement that an end row is the node-on-element action at its end. */
const I_END_FORCE_SIGN = "positive value follows the element-local DOF at the i-end force vector";
const J_END_FORCE_SIGN = "positive value follows the element-local DOF at the j-end force vector";
/** The curved-bend section convention, stated without the words "j-side"; the producer forms its
 * section resultants as the j-side cut action (`core/product_physics/src/lib.rs`, curved station
 * resultants: "Negate all components together to express the j-side cut action"). */
const CURVED_BEND_SECTION_SIGN =
  "local x is endpoint arc tangent toward j; local z is bend-plane normal; local y is z cross x toward arc center; resultants come from section equilibrium over assembled end actions";

/**
 * The factor that expresses a signed row's value in the section convention (the j-side section
 * action), from the sign convention and location the row states, or null when it cannot be
 * converted exactly. Force and moment end rows are node-on-element end actions: the i-end value is
 * negated and the j-end value kept. A row that already states the j-side section action (the
 * station rows, and the endpoint torsional shear stress) is kept. Anything else is not converted.
 */
export function sectionSignFactor(signConvention: string | null | undefined, location: string | null | undefined): 1 | -1 | null {
  if (typeof signConvention !== "string") return null;
  if (signConvention.startsWith(I_END_FORCE_SIGN)) return location === "end_i" ? -1 : null;
  if (signConvention.startsWith(J_END_FORCE_SIGN)) return location === "end_j" ? 1 : null;
  if (signConvention === CURVED_BEND_SECTION_SIGN) return 1;
  if (signConvention.includes("j-side section action") && !signConvention.includes("minus")) return 1;
  return null;
}

/**
 * Whether the contour must not blend between two adjacent stated stations: for a signed quantity,
 * when their section signs are opposite (both non-zero), or when either station's section sign
 * cannot be established. An unsigned quantity always blends.
 */
export function signBreak(
  a: Readonly<{ signed?: boolean; sign?: number | null }>,
  b: Readonly<{ signed?: boolean; sign?: number | null }>
): boolean {
  if (!a.signed && !b.signed) return false;
  if (typeof a.sign !== "number" || typeof b.sign !== "number") return true;
  return a.sign * b.sign < 0;
}

export type ResultColourStation = Readonly<{
  fraction: number;
  value: number | null;
  /** The row that gives the station's value (its largest magnitude), or null without a value. */
  rowId: string | null;
  rowIds: readonly string[];
  signed: boolean;
  /** For a signed quantity: the section sign (`sectionSignFactor`) its non-zero rows share, 0 when
   * every row is zero, and null when the non-zero rows disagree or any row's convention cannot be
   * converted. Null for an unsigned quantity. */
  sign: -1 | 0 | 1 | null;
}>;

/** A signed extreme or peak magnitude with its source row and position on the displayed scale. */
export type ResultColourMember = Readonly<{
  value: number;
  rowId: string;
  position: number;
  /** Along members: the member's stated stations in order, two or more. Empty for one value per
   * member, and for a member with fewer than two stated stations (it is shown as one value). */
  stations: readonly ResultColourStation[];
}>;

export type ResultColourOverlay = Readonly<{
  state: "available" | "unavailable";
  resolution: ResultColourResolution;
  maximum: number | null;
  members: ReadonlyMap<string,ResultColourMember>;
  unit: string;
  label: string;
}>;

export function aboveThreshold(value: number, threshold: number | null | undefined): boolean {
  return threshold == null || value > threshold;
}

/** Short menu labels retained for existing controls and hosts without a publication list. */
export const quantities = [
  ...["x", "y", "z"].map(axis => ["global_nodal_displacement_" + axis, "Displacement " + axis.toUpperCase()]),
  ...["x", "y", "z"].map(axis => ["global_nodal_rotation_" + axis, "Rotation " + axis.toUpperCase()]),
  ["element_local_axial_force", "Axial force"],
  ["element_local_shear_force_y", "Shear force Y"],
  ["element_local_shear_force_z", "Shear force Z"],
  ["element_local_bending_moment_y", "Bending moment Y"],
  ["element_local_bending_moment_z", "Bending moment Z"],
  ["element_local_torsional_moment", "Torsional moment"],
  ["element_local_normal_stress_extreme", "Extreme normal stress"],
  ["element_local_axial_normal_stress", "Axial stress"],
  ["element_local_bending_normal_stress_y", "Bending stress Y"],
  ["element_local_bending_normal_stress_z", "Bending stress Z"],
  ["element_local_torsional_shear_stress", "Torsional shear stress"],
];

const rank: Record<ColourScale, (value: number) => number> = {
  absolute: Math.abs,
  maximum: value => value,
  minimum: value => -value,
};

function extreme(rows: Iterable<ViewReading>, score: (value: number) => number) {
  let best: ViewReading | undefined;
  for (const entry of rows) {
    const value = entry.row.value;
    if (value === null) continue;
    if (best && score(best.row.value!) >= score(value)) continue;
    best = entry;
  }
  return best;
}

function position(value: number, low: number, high: number) {
  if (low === high) return 0;
  const width = high - low;
  if (Number.isFinite(width)) return (value - low) / width;
  // Why: Two finite extremes of opposite sign can exceed the largest finite span.
  return (value / 2 - low / 2) / (high / 2 - low / 2);
}

/** An action needs its end converted to one sense along the member. A stress is already tension or compression. */
function stationsFor(rows: readonly ViewReading[], sense?: "section" | "value"): ResultColourStation[] {
  const signed = sense !== undefined;
  const groups = new Map<number, {list: ViewReading[]; signs: Set<number | null>}>();
  for (const entry of rows) {
    const {metadata, value} = entry.row;
    if (!metadata) return [];
    const fraction = stationFraction(metadata.location);
    if (fraction === null) return [];
    const group = groups.get(fraction) ?? {list: [], signs: new Set<number | null>()};
    group.list.push(entry);
    if (value && signed) {
      const factor = sense === "value" ? 1 : sectionSignFactor(metadata.sign_convention, metadata.location);
      group.signs.add(factor===null ? null : Math.sign(value)===factor ? 1 : -1);
    }
    groups.set(fraction, group);
  }
  return [...groups.entries()].sort(([a], [b]) => a - b).map(([fraction, {list, signs}]) => {
    const best = extreme(list,Math.abs);
    const sign = !signed || signs.size > 1 || signs.has(null) ? null : signs.has(1) ? 1 : signs.has(-1) ? -1 : 0;
    const peak=best ? { value: Math.abs(best.row.value!), rowId: best.row.id } : {value:null,rowId:null};
    return { fraction, signed, sign, rowIds: list.map(entry => entry.row.id), ...peak };
  });
}

export type Colours = ResultColourOverlay & Readonly<{
  scale: ColourScale;
  readings: ReadonlyMap<string,ViewReading>;
  signGapIntervalCount: number;
  highest?: ViewReading;
  lowest?: ViewReading;
  keys: ReadonlyMap<EntityKey,string>;
  states?:ReadonlyMap<string,StateName>;
  support?:boolean;
}>;

export function drawingPlace(entry:ViewReading, names?:ResultNames) {
  return resultPlace(names,entry.row.entity_ref,entry.row.kind,entry.row.metadata?.location);
}

/** An extreme recovered at each station is signed too, although its operands do not add. */
export const hasSignedScale=(array:ViewArray)=>["signed_component","separate"].includes(array.combine) ||
  (array.combine==="recover_at_station" && array.entries.some(entry=>entry.row.value!==null && entry.row.value<0));

export function buildResultColourOverlay(model: GeometryIndex, array: ViewArray, resolution: ResultColourResolution,
  requested: ColourScale = "absolute"): Colours {
  const members = new Map<string, ResultColourMember>();
  const readings = new Map<string, ViewReading>();
  const keys = new Map<EntityKey,string>();
  const groups = new Map<string,ViewReading[]>();
  const units = new Set<string>();
  const support=array.place==="support";
  const member=array.place==="member" || array.place==="connector";
  if (!support && !member && array.place!=="node") throw Error("Select a spatial quantity.");
  const nodal = array.place === "node";
  for (const [key, { ref }] of model.entities) {
    if (member ? ref.type==="component" || (array.place==="member" && ref.type==="pipe") : ref.type===array.place) {
      keys.set(key, ref.id);
      groups.set(ref.id, []);
    }
  }
  for (const entry of array.entries) {
    const id=drawingPlace(entry,array.names);
    const group=id && groups.get(id);
    if (!group) throw Error("Unknown drawing position for " + entry.row.id +
      (support ? " · Expected a support, not a node or member." : ""));
    if (support && group.length) throw Error("Ambiguous support colour at "+id);
    if (nodal && group.length) throw Error("Ambiguous nodal colour at " + entry.row.entity_ref);
    units.add(entry.row.unit);
    group.push(entry);
  }
  if (units.size > 1) throw Error("Colour requires a common unit.");
  const states=support && array.combine==="state" ? statesFor(model,array.entries) : undefined;
  const scale: ColourScale = !hasSignedScale(array) ? "absolute"
    : !member && requested === "minimum" ? "maximum" : requested;
  const absolute = scale === "absolute";
  if (!member || !absolute) resolution = "member";
  for (const [id, rows] of groups) {
    const entry = extreme(rows,rank[scale]);
    if (entry) readings.set(id, entry);
  }
  const shownValue = absolute ? rank.absolute : rank.maximum;
  const highest = extreme(absolute ? array.entries : readings.values(),shownValue);
  const lowest = extreme(readings.values(),value => -shownValue(value));
  const maximum = highest ? shownValue(highest.row.value!) : null;
  const minimum = absolute ? 0 : lowest?.row.value;
  let signGapIntervalCount = 0;
  for (const [id, entry] of readings) {
    const value = shownValue(entry.row.value!);
    const stations = resolution === "member" ? [] : stationsFor(groups.get(id)!,
      array.combine === "signed_component" ? "section" : hasSignedScale(array) ? "value" : undefined);
    for (let i = 1; i < stations.length; i++) {
      if (signBreak(stations[i - 1], stations[i])) signGapIntervalCount++;
    }
    members.set(id, { value, position: position(value,minimum!,maximum!), rowId: entry.row.id, stations });
  }
  return { support,states,state: highest ? "available" : "unavailable", label: array.quantity,
    scale, resolution, members, keys, unit: highest?.row.unit ?? "",
    maximum, highest, lowest, readings, signGapIntervalCount };
}

export function colourTable(overlay: Colours) {
  const colours = new Map<EntityKey, Readonly<Record<ViewportPaletteTheme, number>>>();
  for (const [key, id] of overlay.keys) {
    const value = overlay.members.get(id);
    const state=overlay.states?.get(id);
    const hex = (theme: ViewportPaletteTheme) => state ? viewportTokenColour(theme,`cat.${stateSlot(state)}`).hex
      : value ? resultScaleHex(theme, value.position) : resultNoValueHex(theme);
    colours.set(key, { light: hex("light"), dark: hex("dark") });
  }
  return colours;
}
