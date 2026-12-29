import assert from "node:assert/strict";
import { test } from "node:test";
import { frameOrder, frameRows } from "../frameOracle.testData.js";
import { columns } from "./page.js";
import type { ResultRow } from "../../result-export/csvTable.js";

type Reading = Pick<ResultRow, "value" | "cells"> & { unit: string };
type Rows = readonly (readonly string[])[];
type Pages = readonly Rows[];

// Why: Checking each page alone can miss a split group or repeated row at a page break.
export function checkOrders(published: readonly Reading[], column: string, ascending: Pages, descending: Pages,
  mode: "order" | "single case" = "order") {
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
  const numeric = column === "Value" || column === "Entered source";
  const distinct = new Set(published.map(row => numeric ? JSON.stringify([row.unit, row.value]) : row.cells[index])).size;
  if (mode === "single case") {
    assert.ok(column === "Case" && distinct === 1 && published[0].cells[index].startsWith("load_case:"));
    return "preserved";
  }
  assert.ok(distinct > 1, "constant " + column);
  if (numeric) {
    assert.ok(published.every(row => typeof row.unit === "string" &&
      (row.value === null || Number.isFinite(row.value))), "missing stored unit or invalid number");
    // Why: Different stored units can have the same SI display unit.
    const hasNumber = (row: Reading): row is Reading & {value: number} =>
      row.value !== null && row.unit !== "";
    const numbered = published.filter(hasNumber);
    const units = [...new Set(numbered.map(row => row.unit))];
    const missing = published.filter(row => !hasNumber(row));
    for (const [rows, direction] of [[up, 1], [down, -1]] as const) {
      // Why: Reversing the entire sequence would reverse equal magnitudes within a unit.
      const ordered = units.flatMap(unit => numbered.filter(row => row.unit === unit)
        .sort((a, b) => direction * (Math.abs(a.value) - Math.abs(b.value))));
      assert.deepEqual(rows.map(row => row.cells[10]), [...ordered, ...missing].map(row => row.cells[10]));
    }
    return "ordered";
  }

  function groups(rows: Reading[]) {
    const keys = rows.map(row => row.cells[index]);
    const runs = keys.filter((key, i) => !i || key !== keys[i - 1]);
    assert.equal(runs.length, new Set(keys).size, "split " + column + " group");
    return runs;
  }
  const keys = groups(up);
  assert.deepEqual(groups(down), [...keys].reverse());
  // Why: Labels that differ outside a single capital have no prescribed collation.
  const letters = new Map<string, string>();
  for (const label of keys) {
    for (const { index: i } of label.matchAll(/[A-Z]/g)) {
      const pattern = i + ":" + label.slice(0, i) + label.slice(i + 1);
      const prior = letters.get(pattern);
      assert.ok(!prior || prior < label[i], column + " is not alphabetical at " + label);
      letters.set(pattern, label[i]);
    }
  }
  return "ordered";
}

const published = frameRows.map(row => ({ ...row, unit: row.cells[7] }));
const pages = (indices: readonly number[]) => [0, 8, 16].map(start =>
  indices.slice(start, start + 8).map(i => frameRows[i].cells));

if (import.meta.main) test("the whole-table comparison rejects a false match, repetition, omission, a split group and a reordered tie", () => {
  const {ascending, descending} = frameOrder.all;
  const unchanged = pages(frameOrder.all.publication);
  for (const [, title] of columns) {
    assert.throws(() => checkOrders(published, title, unchanged, unchanged), assert.AssertionError);
  }
  const up = pages(ascending), down = pages(descending);
  checkOrders(published, "Value", up, down);
  const foreign = pages(descending);
  foreign[0][0] = foreign[0][0].map((cell, i) => i === 10 ? "outside-the-selection" : cell);
  assert.throws(() => checkOrders(published, "Value", up, foreign), /unexpected or repeated row/);
  const repeated = pages(descending);
  repeated[1][0] = repeated[0][7];
  assert.throws(() => checkOrders(published, "Value", up, repeated), /repeated row/);
  assert.throws(() => checkOrders(published, "Value", up, down.slice(0, 2)), /missing or extra pages/);
  assert.throws(() => checkOrders(published, "Frame", up, down), /split Frame group/);
  const swapped = [...descending];
  [swapped[6], swapped[7]] = [swapped[7], swapped[6]];
  assert.throws(() => checkOrders(published, "Value", up, pages(swapped)), assert.AssertionError);
});

if (import.meta.main) test("one capital letter determines order within otherwise identical labels", () => {
  for (const [title, i, prefix] of [["Case", 2, "load_case:Case"], ["Entity", 1, "Node"]] as const) {
    const rows = ["B", "A", "C"].map((letter, j) => {
      const cells = [...frameRows[j].cells];
      cells[i] = prefix + letter;
      return { cells, value: frameRows[j].value, unit: cells[7] };
    });
    const show = (...indices: number[]) => [indices.map(n => rows[n].cells)];
    checkOrders(rows, title, show(1, 0, 2), show(2, 0, 1));
    assert.throws(() => checkOrders(rows, title, show(0, 1, 2), show(2, 1, 0)), /alphabetical/);
    for (const row of rows) row.cells[i] = prefix + "A";
    assert.throws(() => checkOrders(rows, title, show(0, 1, 2), show(2, 1, 0)), /constant/);
    if (title === "Case") {
      assert.equal(checkOrders(rows, title, show(0, 1, 2), show(0, 1, 2), "single case"), "preserved");
    }
  }
});

if (import.meta.main) test("source units govern SI magnitude, equal signs and the unnumbered tail", () => {
  const samples: [number | null, string][] = [
    [null, "m"], [10, ""], [-5, "mm"], [0, "m"], [5, "mm"], [-0, "m"], [8, "m"], [3, "mm"],
  ];
  const rows = samples.map(([value, unit], i) => {
    const cells = [...frameRows[i].cells];
    cells[6] = value === null ? "" : String(unit === "mm" ? value / 1000 : value);
    cells[7] = unit ? "m" : "";
    cells[8] = value === null ? "" : value + " " + unit;
    return { value, unit, cells };
  });
  const show = (...indices: number[]) => [indices.map(i => rows[i].cells)];
  const up = show(7, 2, 4, 3, 5, 6, 0, 1), down = show(2, 4, 7, 6, 3, 5, 0, 1);
  for (const column of ["Value", "Entered source"]) {
    checkOrders(rows, column, up, down);
    for (const wrong of [
      show(4, 2, 7, 6, 3, 5, 0, 1), show(2, 4, 7, 6, 5, 3, 0, 1),
      show(6, 2, 4, 7, 3, 5, 0, 1), show(1, 2, 4, 7, 6, 3, 5, 0),
    ]) assert.throws(() => checkOrders(rows, column, up, wrong), assert.AssertionError);
  }
});
