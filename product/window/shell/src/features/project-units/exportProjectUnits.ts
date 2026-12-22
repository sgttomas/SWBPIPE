import type {TableRow} from "@swbpipe/tables";
import type {ProjectUnitKey} from "./projectUnitSelection.js";
import {storedProjectUnit} from "./projectUnitIntents.js";
import {projectUnitMissing} from "./missingProjectUnit.js";

/** The stored symbol for an output, or an empty string when the key is missing. */
export function storedExportProjectUnit(project: TableRow, key: ProjectUnitKey): string {
  const symbol = storedProjectUnit(project, key);
  return !projectUnitMissing(project,key) && typeof symbol === "string" ? symbol : "";
}
