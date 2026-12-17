import assert from "node:assert/strict";
import { test } from "node:test";
import { sortBy, RESULT_SORT_RULE_TEXT } from "./resultSort.js";
import { columns } from "./test/page.js";

test("each column can be read in either direction and a change of column starts a new order", () => {
  for (const [column] of columns) {
    const first = sortBy(column);
    const numeric = ["value", "source_value"].includes(column);
    assert.deepEqual(first, {column, direction: numeric ? "descending" : "ascending"});
    const second = sortBy(column, first);
    assert.deepEqual(second, {column, direction: numeric ? "ascending" : "descending"});
    assert.deepEqual(sortBy(column, second), first);
    for (const direction of ["ascending", "descending"] as const) {
      assert.deepEqual(sortBy(column, {column: "unrelated", direction}), first);
    }
  }
  assert.equal(RESULT_SORT_RULE_TEXT, "Magnitude within each stored unit. Equal magnitudes keep their original order.");
});
