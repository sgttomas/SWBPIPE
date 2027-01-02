import assert from "node:assert/strict";
import { test } from "node:test";
import { sortBy } from "../results/resultSort.js";
import { turn } from "../results/resultsNavigator.js";
import { client, columns, job, page, receipt, row } from "../results/test/page.js";
import { saveCsvTable } from "./csvSave.js";
import type { View } from "./csvTable.js";
import { cell, displayed } from "./csvValues.js";
import { prepareTable } from "./resultExportAdapter.js";

test("saving from either page uses the whole frame-filtered, sorted SI selection", async () => {
  const view: View = {
    filter: { family: "displacement", frame: "global" },
    sort: sortBy("value"), units: "si", offset: 0, limit: 2,
  };
  const headers = columns.map(([key, label]) => [key === "unit" ? "si_unit" : key, label] as const);
  function displacement(ordinal: number, value: number, shown: string) {
    const reading = row(ordinal);
    const cells = [...reading.cells];
    cells[4] = "global";
    cells[6] = shown;
    cells[7] = "m";
    cells[8] = value + " mm";
    return { ...reading, value, cells };
  }
  const first = page({ selection: 31, columns: headers, total: 3,
    rows: [displacement(8, -9, "-0.00900000"), displacement(1, 2.375046, "0.00237505")] });
  const last = page({ selection: 32, columns: headers, total: 3, offset: 2,
    rows: [displacement(5, -2.375046, "-0.00237505")] });
  const { session, calls } = await client((name, args) => {
    if (name === "save_result_table") return { ...receipt, rows: 3 };
    return args.query.offset === 0 ? first : last;
  });

  const start = await prepareTable(session, job, view);
  assert.equal(await saveCsvTable(session, start), "Saved 3 rows to Results.csv");
  const end = await prepareTable(session, job, turn(view, true));
  assert.equal(await saveCsvTable(session, end), "Saved 3 rows to Results.csv");
  assert.deepEqual([start, end].flatMap(table => {
    assert.deepEqual(table.columns, headers);
    return table.rows.map(item => [
      item.ordinal, cell(table, item, "frame"), displayed(table, item),
      cell(table, item, "source_value"), cell(table, item, "sign_convention"),
    ]);
  }), [
    [8, "global", "-0.00900000 m", "-9 mm", "Positive along model Y."],
    [1, "global", "0.00237505 m", "2.375046 mm", "Positive along model Y."],
    [5, "global", "-0.00237505 m", "-2.375046 mm", "Positive along model Y."],
  ]);
  assert.deepEqual(calls, [[0, 31], [2, 32]].flatMap(([offset, selection]) => [
    { name: "prepare_result_table", args: { ...job, units: "si", query: {
      filter: { family: "displacement", frame: "global" },
      sort: { column: "value", direction: "descending" }, offset, limit: 2,
    } } },
    { name: "save_result_table", args: { ...job, selection } },
  ]));
});
