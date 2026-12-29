import assert from "node:assert/strict";
import { test } from "node:test";
import { frameOrder, frameRows } from "../frameOracle.testData.js";
import { columns } from "./page.js";
import type { ResultRow } from "../../result-export/csvTable.js";

type Reading = Pick<ResultRow, "value" | "cells">;
type Rows = readonly (readonly string[])[];
type Pages = readonly Rows[];

// Why: Checking each page alone can miss a split group or repeated row at a page break.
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
      // Why: Reversing the entire sequence would reverse equal magnitudes within a unit.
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
  // Why: Only the chosen case labels differing by one capital have a specified collation.
  if (column === "Case" && keys.every(key => /^load_case:Run[A-C]$/.test(key))) {
    assert.deepEqual(keys, [...keys].sort());
  }
}

const pages = (indices: readonly number[]) => [0, 8, 16].map(start =>
  indices.slice(start, start + 8).map(i => frameRows[i].cells));

if (import.meta.main) test("the whole-table comparison rejects a false match, repetition, omission, a split group and a reordered tie", () => {
  const {ascending, descending} = frameOrder.all;
  const up = pages(ascending), down = pages(descending);
  checkOrders(frameRows, "Value", up, down);
  const foreign = pages(descending);
  foreign[0][0] = foreign[0][0].map((cell, i) => i === 10 ? "outside-the-selection" : cell);
  assert.throws(() => checkOrders(frameRows, "Value", up, foreign), /unexpected or repeated row/);
  const repeated = pages(descending);
  repeated[1][0] = repeated[0][7];
  assert.throws(() => checkOrders(frameRows, "Value", up, repeated), /repeated row/);
  assert.throws(() => checkOrders(frameRows, "Value", up, down.slice(0, 2)), /missing or extra pages/);
  assert.throws(() => checkOrders(frameRows, "Frame", up, down), /split Frame group/);
  const swapped = [...descending];
  [swapped[6], swapped[7]] = [swapped[7], swapped[6]];
  assert.throws(() => checkOrders(frameRows, "Value", up, pages(swapped)), assert.AssertionError);
});
