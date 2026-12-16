/** The results tables' order by value (DEL-07-05 REQ-010; the native query's `sort` in
 * `src-tauri/src/result_detail.rs` applies the same rule, `resultSort.test.ts` and
 * `result_detail_tests.rs` check both against `fixtures/results/result_sort_cases.json`).
 *
 * A view of the rows the filters admit, never a change to which rows they admit:
 * - A row is *ordered by value* when its `value` is a finite number and its `unit` a string.
 * - Those rows are kept apart by stored unit: values are compared only with values in the same
 *   stored unit, so a force is never ranked against a moment, nor mm against rad. The unit groups
 *   come in the order their first row was published (a reaction table: its forces, then its
 *   moments), and the table says so.
 * - Within a unit, rows are ordered by magnitude, |value|: largest first, or smallest first. A
 *   signed value's magnitude is its absolute value, so −4 155 kN and +4 155 kN are equal.
 * - Equal magnitudes (x and −x, 0 and −0 included) keep publication order, in both directions,
 *   so the order is deterministic and the same on every page.
 * - Rows with no finite number or no unit follow every unit group, in publication order.
 * Sorting forms no value, ranks nothing as governing and checks nothing against a limit. A CSV
 * export keeps publication order (DEL-08-04 REQ-010). */

export type ResultSortOrder = "publication" | "magnitude_descending" | "magnitude_ascending";

export const RESULT_SORT_OPTIONS: readonly Readonly<{ id: ResultSortOrder; label: string }>[] = Object.freeze([
  Object.freeze({ id: "publication", label: "Publication order" }),
  Object.freeze({ id: "magnitude_descending", label: "Largest magnitude first" }),
  Object.freeze({ id: "magnitude_ascending", label: "Smallest magnitude first" })
]);

/** What the table states while it is sorted by value. */
export const RESULT_SORT_RULE_TEXT =
  "Sorted by magnitude within each stored unit; units in the order first published; equal magnitudes in publication order; rows without a number last.";

type Sortable = Readonly<{ value?: unknown; unit?: unknown }>;

/** The row's magnitude and unit when it is ordered by value, else null. */
export function sortKeyOf(row: unknown): { unit: string; magnitude: number } | null {
  if (row === null || typeof row !== "object") return null;
  const { value, unit } = row as Sortable;
  // An empty unit is no stated unit: such a row is not ranked.
  if (typeof value !== "number" || !Number.isFinite(value) || typeof unit !== "string" || unit === "") return null;
  return { unit, magnitude: Math.abs(value) };
}

/** The rows' positions in the order `order` gives (publication order: the positions as given).
 * `rows` are in publication order. Pure. */
export function resultSortPermutation(rows: readonly unknown[], order: ResultSortOrder): number[] {
  const positions = rows.map((_, index) => index);
  if (order === "publication") return positions;
  const unitRank = new Map<string, number>();
  const keys = rows.map((row) => {
    const key = sortKeyOf(row);
    if (key && !unitRank.has(key.unit)) unitRank.set(key.unit, unitRank.size);
    return key;
  });
  const direction = order === "magnitude_descending" ? -1 : 1;
  return positions.sort((a, b) => {
    const ka = keys[a];
    const kb = keys[b];
    if (!ka || !kb) return ka ? -1 : kb ? 1 : a - b;
    const units = unitRank.get(ka.unit)! - unitRank.get(kb.unit)!;
    if (units !== 0) return units;
    if (ka.magnitude !== kb.magnitude) return (ka.magnitude - kb.magnitude) * direction;
    return a - b;
  });
}

/** The rows in the order `order` gives. */
export function sortResultRows<T>(rows: readonly T[], order: ResultSortOrder): T[] {
  return resultSortPermutation(rows, order).map((index) => rows[index]);
}

/** Within one page of a sorted query, the order the rule requires of consecutive rows, given each
 * row's publication ordinal: unit groups are not checked across rows of different units (their
 * order depends on rows outside the page), but rows of one unit must be in magnitude order with
 * ties by ordinal, and rows without a number must follow, by ordinal. The native response's
 * layout check (`decodeRowsPage`). */
export function pageFollowsSortRule(rows: readonly Readonly<{ ordinal: number; row: unknown }>[], order: Exclude<ResultSortOrder, "publication">): boolean {
  const direction = order === "magnitude_descending" ? -1 : 1;
  const lastByUnit = new Map<string, { magnitude: number; ordinal: number }>();
  const seenUnits: string[] = [];
  let unorderedOrdinal = -1;
  for (const { ordinal, row } of rows) {
    const key = sortKeyOf(row);
    if (!key) {
      if (ordinal <= unorderedOrdinal) return false;
      unorderedOrdinal = ordinal;
      continue;
    }
    if (unorderedOrdinal >= 0) return false;
    const last = lastByUnit.get(key.unit);
    if (last) {
      // A unit group is contiguous: once another unit has begun, this unit does not return.
      if (seenUnits[seenUnits.length - 1] !== key.unit) return false;
      const step = (key.magnitude - last.magnitude) * direction;
      if (step < 0 || (step === 0 && ordinal <= last.ordinal)) return false;
    } else seenUnits.push(key.unit);
    lastByUnit.set(key.unit, { magnitude: key.magnitude, ordinal });
  }
  return true;
}
