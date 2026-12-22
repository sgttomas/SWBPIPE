import type { TableRow } from "@swbpipe/tables";
import type { Change } from "../entry/types.js";
import { PROJECT_UNIT_KEYS, projectUnitChoices, type ProjectUnitKey, type ProjectUnitMap } from "./projectUnitSelection.js";

export const SET_PROJECT_UNIT = "set_project_unit";

export function projectUnitFieldPath(key: ProjectUnitKey): string {
  return `display_${key}`;
}

export function storedProjectUnit(project: TableRow, key: ProjectUnitKey): unknown {
  return project.fields[projectUnitFieldPath(key)]?.entered?.value;
}

export function missingProjectUnitKeys(project: TableRow): ProjectUnitKey[] {
  return PROJECT_UNIT_KEYS.filter((key) => storedProjectUnit(project, key) === undefined);
}

/** One native operation per display choice. No entered quantity is sent. */
export function setProjectUnitIntent(project: TableRow, key: ProjectUnitKey, symbol: string): Change {
  if (!projectUnitChoices(key).includes(symbol)) throw Error(`Choose a catalog symbol for ${key}.`);
  if (symbol === storedProjectUnit(project, key)) throw Error(`The project already uses ${symbol} for ${key}.`);
  return unitChange(project,key,symbol);
}

function unitChange(project: TableRow, key: ProjectUnitKey, symbol: string): Change {
  if (!symbol.trim()) throw Error(`Choose a ${key} unit.`);
  return {
    operation: SET_PROJECT_UNIT,
    arguments: {target: project.id, values: {[projectUnitFieldPath(key)]: symbol}},
  };
}

export function projectUnitChanges(project: TableRow, units: ProjectUnitMap): Change[] {
  const changes = PROJECT_UNIT_KEYS.filter(key => units[key] !== storedProjectUnit(project,key))
    // Why: Custom symbols are typed by the person and validated together by the native catalog.
    .map(key => unitChange(project,key,units[key]));
  if (!changes.length) throw Error("The project already uses these units.");
  return changes;
}
