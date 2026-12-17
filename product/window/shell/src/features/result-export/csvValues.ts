import type { ResultRow, ResultTable } from "./csvTable.js";

export function cell(page: ResultTable, row: ResultRow, key: string) {
  const index = page.columns.findIndex(([column]) => column === key);
  return index < 0 ? "" : row.cells[index];
}

export function displayed(page: ResultTable, row: ResultRow) {
  if (row.value === null) return "No numeric value";
  const unit = cell(page, row, "si_unit") || cell(page, row, "unit");
  return cell(page, row, "value") + " " + unit;
}
