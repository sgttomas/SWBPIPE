import type { Send } from "@swbpipe/app";

export type Vec3 = { x: number; y: number; z: number };
export type Quantity = { value: number; unit: string };

export type PipeNumberFrom = "end" | "start";
export type RunSheetNumbering = {
  nodePrefix: string; pipePrefix: string; start: number; step: number;
  /** Zero-pad numbers to this many digits; absent is no padding. */
  pad?: number;
  pipeNumber?: PipeNumberFrom;
};
export const DEFAULT_NUMBERING: RunSheetNumbering = { nodePrefix: "node:N", pipePrefix: "pipe:P", start: 10, step: 10 };
/** The most digits a padded number takes: the exact-integer range has 16. */
export const MAX_PAD_DIGITS = 16;

export type BendIds = { start: string; end: string; arc: string; component: string };

export const MESSAGES = {
  numberingInvalid: "Numbering needs a whole start and a whole step of at least 1, within the exact-integer range.",
  numberingExhausted: "Numbering has run past the exact-integer range; choose a smaller start.",
  numberingPad: `Pad numbers to a whole number of digits from 1 to ${MAX_PAD_DIGITS}, or leave it blank.`,
  numberingPipe: "Choose whether a pipe takes its number from its end node or its start node.",
};

const NUMBER = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/;
/** A typed number, or null for anything else (no hex, no Infinity, no unit text). */
export function parseNumber(raw: string | undefined): number | null {
  if (raw===undefined) return null;
  const value = raw.trim();
  if (!NUMBER.test(value)) return null;
  const parsed = Number(value);
  // Why: Once a nonzero mantissa has rounded to zero, the native reader cannot detect the loss.
  if (parsed===0 && /[1-9]/.test(value.split(/[eE]/,1)[0])) return null;
  return Number.isFinite(parsed) ? parsed : null;
}

export function numberText(numbering: RunSheetNumbering, n: number): string {
  const digits = String(Math.abs(n));
  const padded = numbering.pad ? digits.padStart(numbering.pad, "0") : digits;
  return n < 0 ? `-${padded}` : padded;
}

export function idsForNumber(numbering: RunSheetNumbering, n: number): { node: string; pipe: string; support: string; bend: BendIds } {
  const node = `${numbering.nodePrefix}${numberText(numbering, n)}`;
  return { node, pipe: `${numbering.pipePrefix}${numberText(numbering, n)}`, support: supportIdFor(node), bend: bendIdsFor(node) };
}
const idToken = (id: string) => id.replace(/^[^:]*:/, "");
export const supportIdFor = (node: string) => `support:${idToken(node)}`;
function bendIdsFor(corner: string): BendIds {
  const token = idToken(corner);
  return { start: `node:${token}-T1`, end: `node:${token}-T2`, arc: `pipe:${token}-bend`, component: `component:${token}-bend` };
}

export function numberingProblem(numbering: RunSheetNumbering): string | null {
  if (!(Number.isSafeInteger(numbering.start) && Number.isSafeInteger(numbering.step) && numbering.step >= 1)) return MESSAGES.numberingInvalid;
  if (numbering.pad !== undefined && !(Number.isInteger(numbering.pad) && numbering.pad >= 1 && numbering.pad <= MAX_PAD_DIGITS)) return MESSAGES.numberingPad;
  if (![undefined,"end","start"].includes(numbering.pipeNumber)) return MESSAGES.numberingPipe;
  return null;
}

export type Key = Readonly<{id: string; kind: string}>;
export type Origin = Readonly<{kind: string; record?: string; field?: string}>;
export type Source = Readonly<{author: string; origin: Origin; pending: boolean}>;
export type Value = string | boolean | Quantity | string[];
export type Entry = Readonly<{value: Value; source: Source}>;
export type Row = Key & Readonly<{fields: Record<string, {entered?: Entry}>}>;
export type Sheet = Readonly<{
  revision: number;
  state: string;
  document: {project: Row; records: Row[]};
  geometry: {
    revision: number;
    points: readonly {id: string; metres: readonly (number | null)[]}[];
    connections: readonly {id: string; kind: string; nodes: Readonly<Record<string, string>>}[];
  };
}>;

export type RunSheetHost = {
  offered: ReadonlyMap<string, {operation?: object}>;
  send(name: string, args: string, expected: {model: number}): ReturnType<Send>;
};

export const kinds = new Map([
  ["pipe", "Straight pipe"], ["bend", "Bend"], ["tee", "Tee"], ["branch", "Branch"],
  ["reducer", "Reducer"], ["valve", "Valve"], ["flange", "Flange"],
  ["expansion_joint", "Expansion joint"], ["rigid", "Rigid element"],
]);
export const elements = new Map([
  ...kinds, ["olet","Olet"], ["instrument","Instrument"], ["cap","Cap"], ["unclassified","Unclassified"],
]);
export const axes: (keyof Vec3)[] = ["x", "y", "z"];

export const entered = (row: Row, field: string):Entry|undefined => row.fields[field]?.entered;
export const value = (row: Row, field: string):Value|undefined => entered(row, field)?.value;

export function isQuantity(datum:Value):datum is Quantity {
  return typeof datum==="object" && !Array.isArray(datum);
}

export function display(datum: Value | undefined): string {
  if (datum === undefined) return "";
  if (Array.isArray(datum)) return datum.join(", ");
  if (isQuantity(datum)) {
    const number = Object.is(datum.value, -0) ? "-0" : String(datum.value);
    return number + " " + datum.unit;
  }
  return String(datum);
}

export function number(raw: string, name: string) {
  const parsed = parseNumber(raw);
  if (parsed === null) throw Error("Enter a finite number for " + name + ".");
  return parsed;
}

export function quantity(raw: string, label: string): Quantity {
  const [numeric, unit, extra] = raw.trim().split(/\s+/);
  if (!unit || extra) throw Error("Enter a value and unit for " + label + ".");
  return {value: number(numeric, label), unit};
}

export function nodePosition(sheet: Sheet, id: string): Vec3 {
  const point = sheet.geometry.points.find(item => item.id === id);
  if (!point) throw Error("Unknown start node " + id);
  return coordinatesOf(point);
}

export function coordinatesOf(point: Sheet["geometry"]["points"][number]): Vec3 {
  const [x,y,z] = point.metres.map(component=>{
    if (component===null) throw Error("Complete all coordinates of " + point.id + ".");
    return component;
  });
  return {x, y, z};
}

export async function convertComponents(host: RunSheetHost, revision: number,
  input: {id:keyof Vec3;value:number}[], unit:string) {
  const items = input.map(({id,value}) => ({id, value, from_unit:unit, to_unit:"m", dimension_id:"length"}));
  const result = await host.send("convert_quantities", JSON.stringify({items}), {model:revision}) as {
    items: {id:string; status:string; value:number; unit:string}[];
  };
  if (result.items.length !== items.length) throw Error("Expected one converted length per requested axis.");
  return result.items.map((item,i) => {
    const axis = items[i].id;
    if (item.id !== axis || item.status !== "converted" || item.unit !== "m" || !Number.isFinite(item.value)
        || (item.value===0 && items[i].value!==0)) {
      throw Error("Cannot express " + axis + " in metres.");
    }
    return {axis, value:item.value};
  });
}

export async function convertLengths(host: RunSheetHost, revision: number, input: Vec3, unit: string): Promise<Vec3> {
  const [x,y,z] = await convertComponents(host,revision,axes.map(id=>({id,value:input[id]})),unit);
  return {x:x.value, y:y.value, z:z.value};
}

export function endpoint(start: Vec3, offset: Vec3) {
  const out = {x:start.x + offset.x, y:start.y + offset.y, z:start.z + offset.z};
  if (!axes.every(axis => Number.isFinite(out[axis]))) throw Error("The end point is outside the numeric range.");
  for (const axis of axes) {
    if (offset[axis]!==0 && out[axis]===start[axis]) {
      throw Error("Offset " + axis.toUpperCase() + " is below coordinate precision at the start node.");
    }
  }
  if (axes.every(axis => out[axis] === start[axis])) throw Error("The offset must reach a distinct end point.");
  return out;
}

export function assignRowNumber(rows: Row[], numbering: RunSheetNumbering, last?: number) {
  const problem = numberingProblem(numbering);
  if (problem) throw Error(problem);
  const reserved = new Set<string | number>();
  for (const row of rows) {
    reserved.add(row.id);
    if (row.kind==="node") reserved.add(Number(value(row,"number")));
  }
  let n = last === undefined ? numbering.start : last + numbering.step;
  while (Number.isSafeInteger(n)) {
    const ids = idsForNumber(numbering, n);
    const proposed = [n, ids.node, ids.pipe, ids.support, ...Object.values(ids.bend)];
    if (proposed.some(key => reserved.has(key))) {
      n += numbering.step;
      continue;
    }
    return n;
  }
  throw Error(MESSAGES.numberingExhausted);
}
