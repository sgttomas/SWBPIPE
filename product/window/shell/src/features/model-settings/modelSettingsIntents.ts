import type {TableRow} from "@swbpipe/tables";
import type {Change} from "../entry/types.js";
import {numeric} from "../entry/encoding.js";
import {isShearModel} from "../pressure-authoring/pressureContract.js";

export const NODE_PROXIMITY_TOLERANCE_PATH = "near_node_distance";
export const SHEAR_MODEL_PATH = "shear_model";
export const PRESSURE_ELONGATION_PATH = "pressure_elongation";
export type SettingPath = typeof NODE_PROXIMITY_TOLERANCE_PATH | typeof SHEAR_MODEL_PATH |
  typeof PRESSURE_ELONGATION_PATH | "up" | "gravity";

function intent(model: TableRow, path: SettingPath, value?: unknown): Change {
  if (value === undefined) return {operation:"clear_model_setting",arguments:{target:model.id,field:path}};
  return {operation:"set_model_setting",arguments:{target:model.id,values:{[path]:value}}};
}

export function setNodeProximityToleranceIntent(model: TableRow, valueText: string, unit: string) {
  return intent(model, NODE_PROXIMITY_TOLERANCE_PATH, {value:numeric(valueText),unit});
}

export function clearNodeProximityToleranceIntent(model: TableRow) {
  return intent(model, NODE_PROXIMITY_TOLERANCE_PATH);
}

export function setShearModelIntent(model: TableRow, name: string) {
  if (!isShearModel(name)) throw Error("Choose a shear model.");
  return intent(model,SHEAR_MODEL_PATH,name);
}

export function clearShearModelIntent(model: TableRow) {
  return intent(model,SHEAR_MODEL_PATH);
}

export function pressurisedCasesNotIncluded(cases: readonly TableRow[]) {
  return cases.filter(row => {
    const regions = row.fields.pressure_regions?.entered?.value;
    return (Array.isArray(regions) && regions.length || row.fields.pressure_condition?.entered)
      && row.fields[PRESSURE_ELONGATION_PATH]?.entered?.value !== true;
  });
}

export function setPressureElongationIntent(cases: readonly TableRow[], active?: boolean) {
  if (!cases.length) throw Error("Choose at least one operating load case.");
  return cases.map(row => intent(row,PRESSURE_ELONGATION_PATH,active));
}

export const axes = ["+X","-X","+Y","-Y","+Z","-Z"];
export function setUp(model: TableRow, up: string) {
  if (!axes.includes(up)) throw Error("Choose a signed up axis.");
  return intent(model,"up",up);
}

export function affectedLoads(records: readonly TableRow[]) {
  return records.filter(row => row.kind === "weight_load" ||
    (row.kind === "wind_load" && row.fields.profile?.entered));
}

export const weightSources = [
  ["imported_weight","imported","Imported"],
  ["section_weight","from_section","From section and material density"],
  ["entered_weight","entered","Entered"],
] as const;

export function chooseWeight(row: TableRow, basis: string, gravity: unknown): Change {
  if (!weightSources.some(([key,id]) => basis === id && row.fields[key]?.entered)) {
    throw Error("Choose an available weight source.");
  }
  return {operation:"choose_bare_weight",arguments:{target:row.id,basis,gravity}};
}
