// IF-08 takes a stable target and IF-22 guards the expected revision.
// Neither the rounded factor nor a browser-generated before-image is sent.
import type {TableRow} from "@swbpipe/tables";
import type {Change} from "../entry/types.js";

const UTF8 = new TextEncoder();
function byteOrder(left: string, right: string): number {
  const a = UTF8.encode(left);
  const b = UTF8.encode(right);
  for (let index = 0; index < Math.min(a.length, b.length); index += 1) if (a[index] !== b[index]) return a[index] - b[index];
  return a.length - b.length;
}

/** Include zero-factor references, and keep incoming references visible. */
export function combinationReferencePaths(model: readonly TableRow[], combinationId: string): string[] {
  const paths = new Set<string>();
  for (const row of model) {
    if (row.kind === "term" && row.fields.operand?.entered?.value === combinationId) {
      paths.add(String(row.fields.combination?.entered?.value) + " · " + row.id);
    }
    const ids = row.fields.operands?.entered?.value;
    if (row.kind === "envelope" && Array.isArray(ids) && ids.includes(combinationId)) paths.add(row.id);
  }
  return [...paths].sort(byteOrder);
}

export function buildDeleteCombinationIntent(row: TableRow): Change {
  if (row.kind !== "combination") throw Error("Choose a combination.");
  return {operation:"delete_combination",arguments:{target:row.id}};
}

export function buildDeleteCombinationTermIntent(row: TableRow): Change {
  if (row.kind !== "term") throw Error("Choose a term.");
  return {operation:"delete_combination_term",arguments:{target:row.id}};
}
