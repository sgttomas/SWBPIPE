// Every edit is one operation. IF-02 represents an operating condition by
// identity, with each member's values on its own assignment. Unedited
// members and their sources stay on the native side.
import type {TableRow} from "@swbpipe/tables";
import {quantity, text} from "../entry/controls.js";
import type {Change} from "../entry/types.js";

export const NOT_STATED = "not stated";
export const TEMPERATURE = ["C", "degC", "degF", "K", "degR"];
export const PRESSURE = ["Pa", "kPa", "MPa", "bar", "psi", "ksi"];
export const DENSITY = ["kg/m^3", "lb/in^3"];

type Values = Record<string, unknown>;

export function createConditionSetIntent(data: FormData, position: number): Change {
  return {operation: "create_condition_set", arguments: {
    target: text(data, "id"), position, values: {name: text(data, "name")}
  }};
}

export function updateConditionSetIntent(set: TableRow, data: FormData): Change {
  const name = text(data, "name");
  if (name === set.fields.name?.entered?.value) throw Error("Enter a different label.");
  return {operation: "update_condition_set", arguments: {target: set.id, values: {name}}};
}

export function deleteConditionSetIntent(set: TableRow): Change {
  return {operation: "delete_condition_set", arguments: {target: set.id}};
}

export function conditionKeys(records: readonly TableRow[]) {
  return records.filter(row => row.kind === "condition").map(row => row.id);
}

export function pipesUsingSet(records: readonly TableRow[], id: string) {
  return records.filter(row => row.kind === "operating_values" && row.fields.condition?.entered?.value === id)
    .map(row => String(row.fields.element?.entered?.value));
}

// A half-entered quantity must never become an implicit removal or default.
export function assignmentValues(data: FormData): Values {
  const values: Values = {};
  for (const field of ["temperature", "pressure", "contents_density"]) {
    if (data.get(field) || data.get(field + "Unit")) values[field] = quantity(data, field);
  }
  if (data.get("contents_name")) values.contents_name = text(data, "contents_name");
  return values;
}

export function assignConditionSetIntent(data: FormData, position: number): Change {
  const values = assignmentValues(data);
  if (!Object.keys(values).length) throw Error("Enter operating values for the pipe.");
  return {operation: "assign_condition_set", arguments: {
    target: text(data, "assignment"), position,
    values: {condition: text(data, "condition"), element: text(data, "element"), ...values}
  }};
}

export function editAssignment(target: string, data: FormData): Change {
  const values = assignmentValues(data);
  const remove = data.getAll("remove").map(String);
  if (remove.some(key => Object.hasOwn(values, key))) throw Error("Enter or remove a value, not both.");
  if (!remove.length && !Object.keys(values).length) throw Error("Change at least one operating value.");
  return {operation: "update_condition_set", arguments: {target, record: "operating_values", values, remove}};
}

export const choices = ["temperature_condition", "pressure_condition", "contents_condition"] as const;
export const marks = ["use_added_weight", "use_wind_exposure"] as const;

export function conditionUseIntent(target: string, data: FormData | null): Change {
  if (!data) return {operation: "clear_load_case_condition_use", arguments: {target}};
  const values: Values = {};
  for (const key of choices) if (data.get(key)) values[key] = text(data, key);
  for (const key of marks) {
    const choice = data.get(key);
    if (choice === "Yes" || choice === "No") values[key] = choice === "Yes";
  }
  if (!Object.keys(values).length) throw Error("Choose at least one condition or exposure setting.");
  return {operation: "set_load_case_condition_use", arguments: {target, values}};
}
