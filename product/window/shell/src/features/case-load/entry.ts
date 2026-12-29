import type { Session, Snapshot } from "../../session.js";
import {identityLabel, identityValue, listIdentityLabel} from "../entry/recordOptions.js";

export const components = ["X", "Y", "Z"];
export const units = new Map([
  ["Force", ["N", "kN", "lbf"]],
  ["Moment", ["N*m", "kN*m", "lbf*in", "lbf*ft"]],
]);

export type View = NonNullable<Snapshot["view"]>;
type Row = {id: string; kind: string; fields: Record<string, {entered?: {value: unknown; source: {pending: boolean}}}>};
type Model = {revision: number; state: string; document: {records: Row[]}};
export type Reading = {
  load: string;
  label: string;
  key: string;
  shown: string;
  pending: boolean;
  choices: string[];
  command?: string;
};
type Point = {place: string; id: string; readings: Reading[]};
export type Inventory = {
  revision: number;
  position: number;
  loadKinds: ReadonlyMap<string,string>;
  cases: {id: string; loads?: string[]; points: Point[]}[];
  nodes: string[];
};

// Why: A single name can look like a list, an empty case or another "Select … in …" action.
export function loadLabel(id: string) {
  const label = listIdentityLabel(id);
  if (label !== id) return label;
  return id === "No loads" || id === "Loads not entered" ||
    / in(?: |$)|^load case(?: |$)/.test(id) ? JSON.stringify(id) : id;
}

function pointLoads(session: Session, rows: Row[]) {
  const points = new Map<string, Point>();
  const modifiers = [...session.offered].flatMap(([name, info]) => {
    const {action, default_record, records} = (info.operation || {}) as {
      action?: string; default_record?: string; records?: {point_load?: string[]};
    };
    if (action !== "modify" || default_record !== "point_load") return [];
    return [{name, keys: records?.point_load ?? []}];
  });
  for (const row of rows) {
    if (row.kind !== "point_load" || row.fields.element?.entered || row.fields.distance?.entered) continue;
    if (["eccentricity_x","eccentricity_y","eccentricity_z"].some(name => row.fields[name]?.entered)) continue;
    const node = row.fields.node?.entered?.value;
    if (typeof node !== "string" || row.fields.axes?.entered?.value !== "model") continue;
    const readings: Reading[] = [];
    for (const [action, choices] of units) for (const axis of components) {
      const key = (action + "_" + axis).toLowerCase();
      const current = row.fields[key]?.entered;
      if (!current) continue;
      const {value, unit} = current.value as {value: number; unit: string};
      const number = Object.is(value, -0) ? "-0" : String(value);
      const matches = modifiers.filter(m => m.keys.includes(key));
      readings.push({load: row.id, label: loadLabel(row.id) + " · " + action + " " + axis, key, choices,
        shown: number + " " + unit, pending: current.source.pending,
        command: matches.length === 1 ? matches[0].name : undefined});
    }
    if (readings.length) points.set(row.id, {id: row.id, place: "Node " + identityLabel(node) + " · Model axes", readings});
  }
  return points;
}

export async function inventory(session: Session, view: View): Promise<Inventory> {
  const read = await session.send("read_model", "{}", {model: view.revision}) as Model;
  if (read.revision !== view.revision || read.state !== view.state) {
    throw Error("The model changed while reading cases.");
  }
  const rows = read.document.records;
  const points = pointLoads(session, rows);
  const cases = rows.filter(row => row.kind === "case").map(row => {
    const loads = row.fields.loads?.entered?.value as string[] | undefined;
    const members = (loads ?? []).flatMap(id => points.get(id) ?? []);
    return {id: row.id, loads, points: members};
  });
  const assigned = new Set(cases.flatMap(item=>item.loads ?? []));
  const loadKinds = new Map(rows.filter(row=>assigned.has(row.id)).map(row=>[row.id,row.kind]));
  return {revision: read.revision, position: rows.length, cases, loadKinds, nodes: view.geometry.points.map(node => node.id)};
}

function creator(session: Session, kind: string) {
  const matches = [...session.offered].filter(([, info]) => {
    const {action, record} = (info.operation || {}) as {action?: string; record?: unknown};
    if (action !== "create") return false;
    return record === kind || (record as {default?: string} | undefined)?.default === kind;
  });
  if (matches.length !== 1) throw Error("A unique creation command is unavailable for " + kind + ".");
  const [[name]] = matches;
  return name;
}

type Read = (name: string) => string;

function required(read: Read, name: string) {
  const value = read(name);
  if (!value.trim()) throw Error("Complete " + name + ".");
  return value;
}

function newCase(read: Read, position: number) {
  const target = required(read, "Case ID");
  const category = required(read, "Category");
  if (read("Initial loads") !== "Start empty") throw Error("Choose the initial loads.");
  if (read("Pressure regions") !== "No pressure regions") throw Error("State whether there are pressure regions.");
  return JSON.stringify({target, position, values: {category, loads: [], pressure_regions: []}});
}

function decimal(input: string, axis: string) {
  // Why: Preserve every digit and the sign of zero until the native quantity reader sees them.
  const match = /^([+-]?)([0-9]+(?:\.[0-9]*)?|\.[0-9]+)([eE][+-]?[0-9]+)?$/.exec(input.trim());
  if (!match) throw Error("Enter a number for " + axis + ".");
  const mantissa = match[2].replace(/^0+(?=[0-9])/, "").replace(/^\./, "0.").replace(/\.$/, "");
  return (match[1] === "-" ? "-" : "") + mantissa + (match[3] || "");
}

function selection(read: Read, name: string) {
  const id = read(name);
  if (!id) throw Error("Complete " + name + ".");
  return identityValue(id);
}

function point(read: Read, position: number) {
  const target = required(read, "Load ID");
  const chosen = selection(read, "Load case");
  const node = selection(read, "Target node");
  const action = required(read, "Action");
  const axes = required(read, "Axes").toLowerCase();
  const allowed = units.get(action);
  if (!allowed) throw Error("Choose a force or moment.");
  const fields: string[] = [];
  for (const axis of components) {
    const magnitude = read(axis);
    const unit = read(axis + " unit");
    if (!magnitude && !unit) continue;
    if (!magnitude || !unit) throw Error("Enter both the value and unit for " + axis + ".");
    if (!allowed.includes(unit)) throw Error("Choose a " + action.toLowerCase() + " unit for " + axis + ".");
    const key = (action + "_" + axis).toLowerCase();
    fields.push(JSON.stringify(key) + ':{"value":' + decimal(magnitude, axis) + ',"unit":' + JSON.stringify(unit) + "}");
  }
  if (!fields.length) throw Error("Enter at least one component with its unit.");
  return JSON.stringify({target, position, case: chosen}).slice(0, -1) +
    ',"values":' + JSON.stringify({node, axes}).slice(0, -1) + "," + fields.join(",") + "}}";
}

export async function apply(session: Session, model: Inventory, load: boolean, read: Read, edit?: Reading) {
  if (edit) {
    if (!edit.command) throw Error("This component is read only.");
    const unit = required(read, "New unit");
    if (!edit.choices.includes(unit)) throw Error("Choose a unit for " + edit.label + ".");
    const value = decimal(required(read, "New value"), edit.label);
    // Why: Only the selected component travels back. Other readings keep their original units and sources.
    const args = '{"target":' + JSON.stringify(edit.load) + ',"values":{' + JSON.stringify(edit.key)
      + ':{"value":' + value + ',"unit":' + JSON.stringify(unit) + "}}}";
    await session.send(edit.command, args, {model: model.revision});
    return;
  }
  const name = creator(session, load ? "point_load" : "case");
  const args = (load ? point : newCase)(read, model.position);
  await session.send(name, args, {model: model.revision});
}
