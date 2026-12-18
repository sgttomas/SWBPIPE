import type { ResultRow, ResultTable } from "./csvTable.js";

/** A local result id can recur under another case. The ordinal belongs to one solve. */
export function selectedRow(page: ResultTable | undefined, ordinal?: number): ResultRow | undefined {
  return page?.rows.find(row => row.ordinal === ordinal) || page?.rows[0];
}

export function requireRows(page: ResultTable) {
  const seen = new Set<number>();
  for (const row of page.rows) {
    if (!Number.isSafeInteger(row.ordinal) || row.ordinal < 0 || seen.has(row.ordinal)) {
      throw Error("Missing or repeated result position");
    }
    seen.add(row.ordinal);
    if (row.cells.length !== page.columns.length || row.cells.some(text => typeof text !== "string")
      || (row.value !== null && !Number.isFinite(row.value))) {
      throw Error("Incomplete result row");
    }
  }
}
