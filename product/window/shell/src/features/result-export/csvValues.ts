import type { ResultRow, ResultTable } from "./csvTable.js";

export function cell(page: ResultTable, row: ResultRow, key: string) {
  const index = page.columns.findIndex(([column]) => column === key);
  return index < 0 ? "" : row.cells[index];
}

/** A literal leading apostrophe is itself prefixed, so removing one restores the original key. */
export function filterKey(page: ResultTable, row: ResultRow, key: "case" | "entity" | "kind" | "id" | "component" | "station" | "frame") {
  return cell(page, row, key).replace(/^'/, "");
}

export function displayed(page: ResultTable, row: ResultRow) {
  if (row.value === null) return "No numeric value";
  const unit = cell(page, row, "si_unit") || cell(page, row, "unit");
  return cell(page, row, "value") + " " + unit;
}
