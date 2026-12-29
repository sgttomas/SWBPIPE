import assert from "node:assert/strict";
import { columns } from "./page.js";
import type { ResultRow } from "../../result-export/csvTable.js";

type Reading = Pick<ResultRow, "value" | "cells">;
type Rows = readonly (readonly string[])[];
type Pages = readonly Rows[];

// Compare complete rendered pages, including the first row after every turn.
// Why: Adjacent equal keys can span a page break. A check on each page alone
// would accept both a repeated group and a row lost between pages.
export function checkOrders(published: readonly Reading[], column: string, ascending: Pages, descending: Pages) {
  const index = columns.findIndex(([, title]) => title === column);
  assert.ok(index >= 0, column);
  const byId = new Map(published.map(row => [row.cells[10], row]));
  assert.equal(byId.size, published.length);
  function collect(pages: Pages) {
    assert.equal(pages.length, Math.ceil(published.length / 8), "missing or extra pages");
    const remaining = new Map(byId);
    const rows = pages.flatMap((page, i) => {
      assert.equal(page.length, Math.min(8, published.length - 8 * i), "wrong page length");
      return page.map(cells => {
        const id = cells[10];
        const expected = remaining.get(id);
        assert.ok(expected, "unexpected or repeated row " + id);
        remaining.delete(id);
        assert.deepEqual(cells, expected.cells, id);
        return expected;
      });
    });
    assert.equal(remaining.size, 0, "missing rows");
    return rows;
  }

  const up = collect(ascending), down = collect(descending);
  if (column === "Value" || column === "Entered source") {
    const numbered = published.filter((row): row is Reading & {value: number} => row.value !== null);
    const units = [...new Set(numbered.map(row => row.cells[7]))];
    const missing = published.filter(row => row.value === null);
    for (const [rows, direction] of [[up, 1], [down, -1]] as const) {
      // Equal magnitudes keep publication order even when the direction changes.
      const ordered = units.flatMap(unit => numbered.filter(row => row.cells[7] === unit)
        .sort((a, b) => direction * (Math.abs(a.value) - Math.abs(b.value))));
      assert.deepEqual(rows.map(row => row.cells[10]), [...ordered, ...missing].map(row => row.cells[10]));
    }
    return;
  }

  function groups(rows: Reading[]) {
    const keys = rows.map(row => row.cells[index]);
    const runs = keys.filter((key, i) => !i || key !== keys[i - 1]);
    assert.equal(runs.length, new Set(keys).size, "split " + column + " group");
    return runs;
  }
  const keys = groups(up);
  assert.deepEqual(groups(down), [...keys].reverse());
  // Only these deliberately similar user labels have a specified collation.
  if (column === "Case" && keys.every(key => /^load_case:Run[A-C]$/.test(key))) {
    assert.deepEqual(keys, [...keys].sort());
  }
}
