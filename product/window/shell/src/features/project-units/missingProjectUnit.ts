import type {TableRow} from "@swbpipe/tables";
import {PROJECT_UNIT_KEYS, type ProjectUnitKey} from "./projectUnitSelection.js";
import {storedProjectUnit} from "./projectUnitIntents.js";

export function isProjectUnitKey(key: string): key is ProjectUnitKey {
  return (PROJECT_UNIT_KEYS as readonly string[]).includes(key);
}

export function projectUnitMissing(project: TableRow, key: ProjectUnitKey): boolean {
  const stored = storedProjectUnit(project, key);
  return typeof stored !== "string" || stored.trim() === "";
}

export function missingProjectUnitText(key: ProjectUnitKey): string {
  return `No project ${key} unit. Choose a unit here or keep the units entered on each quantity.`;
}
