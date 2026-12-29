import type { SelectionKey } from "@swbpipe/app";
import type { Datum, TableRow } from "./tableState.js";
import { isQuantity } from "./quantitySortProjection.js";

type Operation =
  | {action: "modify"; records: Record<string, readonly string[]>}
  | {action: "enter"; record: string; fields: readonly string[]}
  | {action: "setting" | "display_unit" | "assign_section" | "confirm" | "note" | "remove_note" | "offer"};

export type Route = {command: string; action: Operation["action"]};
type Offers = ReadonlyMap<string, {operation?: object}>;
const settings = ["up", "gravity", "near_node_distance", "short_element_length",
  "shear_model", "pressure_treatment", "moment_reference"];

function fieldsFor(kind: string, operation: Operation) {
  switch (operation.action) {
    case "enter": return operation.record === kind ? operation.fields : [];
    case "modify": return operation.records[kind] ?? [];
    case "assign_section": return kind === "pipe" ? ["section"] : [];
    case "display_unit": return kind === "project" ? [...display.keys()] : [];
    case "setting": return kind === "project" ? settings : kind === "case" ? ["pressure_elongation"] : [];
    default: return [];
  }
}

export function routes(offered: Offers, kind: string) {
  const fields = new Map<string, Route>();
  let confirm: string | undefined;
  let note: string | undefined;
  let removeNote: string | undefined;
  let offer: string | undefined;
  for (const [command, info] of offered) {
    const operation = info.operation as Operation | undefined;
    if (!operation) continue;
    if (operation.action === "confirm") confirm = command;
    if (operation.action === "note") note = command;
    if (operation.action === "remove_note") removeNote = command;
    if (operation.action === "offer") offer = command;
    for (const field of fieldsFor(kind,operation)) {
      if (field === "kept" || field === "source" || field === "id") continue;
      // Why: A single-field edit can also match a narrower rename command.
      const prior = fields.get(field);
      if (!prior || operation.action === "modify") fields.set(field, {action:operation.action, command});
    }
  }
  return {fields, confirm, note, removeNote, offer};
}

const length = ["mm","m","in","ft"];
const pressure = ["Pa","kPa","MPa","GPa","bar","psi","ksi"];
const temperature = ["C","K","degC","degF","degR"];
const force = ["N","kN","lbf"];
const moment = ["N*m","kN*m","lbf*in","lbf*ft"];
const perLength = ["N/m","N/mm","kN/m","kN/mm","lbf/ft","lbf/in"];
const angle = ["deg","rad"];
export const display = new Map([
  ["display_length",length], ["display_pressure",pressure], ["display_stress",pressure],
  ["display_temperature",temperature.filter(symbol => symbol !== "C")], ["display_force",force],
  ["display_moment",moment], ["display_angle",angle],
]);

const quantities = new Map<string, string[]>();
function register(units: string[], fields: string) {
  for (const field of fields.split(" ")) quantities.set(field, units);
}
register(length, "near_node_distance short_element_length coating_thickness corrosion_allowance distance end gap header_size");
register(length, "insulation_thickness lining_thickness movement_limit outlet_outside_diameter outlet_wall_thickness");
register(length, "outside_diameter radius reference_extension rigid_body_length run_size start translation_scale travel wall_thickness");
register(length, "end_a_size end_b_size x y z");
register([...length,"1"], "mill_tolerance");
register(["kg/m^3","lb/in^3"], "coating_density contents_density density insulation_density lining_density");
register(pressure, "pressure uniform_pressure elastic_modulus shear_modulus");
register(temperature, "modulus_basis_temperature datum_temperature installation_temperature installed_reference_temperature temperature interval");
register(["1/K","1/degC","1/degF"], "expansion_coefficient");
register(angle, "angle connection_angle rotation_scale");
register(["m/s^2"], "gravity");
register(force, "cold_load constant_load hot_load installed_load reference_load");
register([...force,"kg","lb"], "component_weight");
register(perLength, "added_weight linear_stiffness snubber_stiffness spring_stiffness stiffness");
register([...perLength,"kg/m","lb/ft"], "entered_weight");
register(["N*m/rad"], "rotational_stiffness");
register(["in^2","m^2","mm^2"], "area effective_area reinforcement_area");
register(["in^4","m^4","mm^4"], "second_moment_y second_moment_z torsion_constant");
register(["in^3","m^3","mm^3"], "modulus_y modulus_z");
register(["1"], "end_fraction flexibility_factor flexibility_in_plane flexibility_out_of_plane friction_coefficient");
register(["1"], "in_plane out_of_plane poisson_ratio shape_factor start_fraction stiffness_scale xx xy xz yx yy yz zx zy zz");

function quantityUnits(kind: string, field: string) {
  if (kind === "distributed_load" && /^[xyz]$/.test(field)) return perLength;
  if (/^(centre_of_gravity|eccentric_offset|eccentricity|end_[ij]_offset|movement|offset(_[ij])?|reference_translation)_[xyz]$/.test(field)) return length;
  if (/^(reference_rotation|rotation)_[xyz]$/.test(field)) return angle;
  if (/^(direction|local_y|g)_[xyz]$/.test(field)) return ["1"];
  if (/^acceleration_[xyz]$/.test(field)) return ["m/s^2"];
  if (/^force_[xyz]$/.test(field)) return force;
  if (/^moment_[xyz]$|^work_[rt][xyz]_[rt][xyz]$/.test(field)) return moment;
  return quantities.get(field);
}

const switches = new Set(["exposed_to_wind","friction_active","friction_override","hydrostatic","includes_pressure_dependent_tangent","is_weight",
  "use_added_weight","use_pipe_section","use_wind_exposure","pressure_elongation"]);
const lists = new Set(["elements","parts","restraints","rods","spans","tags"]);

export function fieldType(row: Pick<TableRow,"kind"|"fields">, field: string) {
  const cell = row.fields[field];
  const value = cell?.entered?.value ?? cell?.offered;
  const units = quantityUnits(row.kind,field) ?? (isQuantity(value) ? [value.unit] : undefined);
  if (units) return {type:"quantity", units} as const;
  if (typeof value === "boolean" || switches.has(field)) return {type:"switch"} as const;
  if (Array.isArray(value) || lists.has(field)) return {type:"list"} as const;
  return {type:"text"} as const;
}

const numeric = /^([+-]?)(\d+(?:\.\d*)?|\.\d+)([eE][+-]?\d+)?$/;

/** For integer controls whose declared range fits exactly in a JS number. */
export function exactInteger(input: string, min: number, max: number, field?: string): number {
  const match = numeric.exec(input.trim());
  if (!match) throw Error("Enter a finite number" + (field ? " for " + field : "") + ".");
  if (!Number.isSafeInteger(min) || !Number.isSafeInteger(max) || min > max) {
    throw Error("Invalid integer range.");
  }
  // Why: A fractional digit beyond binary64 precision must still refuse the entry.
  const [,sign,mantissa,exponent] = match;
  const [whole, fraction = ""] = mantissa.split(".");
  const digits = (whole + fraction).replace(/^0+/, "");
  const places = digits.length - fraction.length + Number(exponent?.slice(1) ?? 0);
  if (!digits || (places > 0 && places <= 16 && !/[1-9]/.test(digits.slice(places)))) {
    const value = !digits ? 0 : Number(sign + digits.slice(0,places).padEnd(places, "0"));
    if (value >= min && value <= max) return value;
  }
  throw Error("Enter a whole number from " + min + " to " + max + ".");
}

export function decimal(input: string) {
  const match = numeric.exec(input.trim());
  const value = Number(input);
  if (!match || !Number.isFinite(value) || (value === 0 && /[1-9]/.test(match[2]))) {
    throw Error("Enter a finite number in the selected unit.");
  }
  // Why: Send the original digits and signed zero through native validation.
  const digits = match[2].replace(/^0+(?=\d)/,"").replace(/^\./,"0.").replace(/\.$/,"");
  return (match[1] === "-" ? "-" : "") + digits + (match[3] ?? "");
}

function entered(row: TableRow, field: string, text: string, unit: string) {
  const spec = fieldType(row,field);
  switch (spec.type) {
    case "quantity":
      if (!spec.units.includes(unit)) throw Error("Choose a unit.");
      return '{"value":' + decimal(text) + ',"unit":' + JSON.stringify(unit) + "}";
    case "switch":
      if (text !== "true" && text !== "false") throw Error("Choose Yes or No.");
      return text;
    case "list": return JSON.stringify(text ? text.split("\n") : []);
    case "text": return JSON.stringify(text);
  }
}

export function fieldEdit(row: TableRow, field: string, route: Route, text: string, unit: string) {
  const target = row.id;
  if (route.action === "assign_section") return JSON.stringify({target,section:text});
  const record = route.action === "modify" ? row.kind : undefined;
  const prefix = JSON.stringify({target,record}).slice(0,-1);
  return prefix + ',"values":{' + JSON.stringify(field) + ":" + entered(row,field,text,unit) + "}}";
}

export function initialText(value?: Datum) {
  if (value === undefined) return "";
  if (isQuantity(value)) return Object.is(value.value,-0) ? "-0" : String(value.value);
  return Array.isArray(value) ? value.join("\n") : String(value);
}

export function keyOf({kind,id}: SelectionKey) {
  return {kind,id};
}
