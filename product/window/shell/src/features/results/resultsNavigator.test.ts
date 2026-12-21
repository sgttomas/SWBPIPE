import assert from "node:assert/strict";
import { test } from "node:test";
import { rangeText, stepIndex, turn } from "./resultsNavigator.js";
import { firstView, page, row } from "./test/page.js";

test("steps stop at both ends and remember the selected rows and order across pages", () => {
  for (const delta of [-1, 1] as const) {
    assert.equal(stepIndex(0, 0, delta > 0), null);
    assert.equal(stepIndex(1, 0, delta > 0), null);
    for (const outside of [-1, 4, 5]) assert.equal(stepIndex(4, outside, delta > 0), delta > 0 ? 0 : 3);
    assert.equal(stepIndex(4, 2, delta > 0), 2 + delta);
  }
  assert.equal(stepIndex(4, 0, false), null);
  assert.equal(stepIndex(4, 3, true), null);
  assert.equal(stepIndex(4, 1, false), 0);
  assert.equal(stepIndex(4, 0, true), 1);
  const before = { ...firstView(), offset: 8, filter: { text: "pipe" }, sort: {column: "value", direction: "ascending" as const} };
  assert.deepEqual(turn(before, true), {...before, offset: 16});
  assert.deepEqual(turn(before, false), {...before, offset: 0});
  assert.deepEqual(turn({...before, offset: 0}, false), {...before, offset: 0});
  assert.equal(rangeText(page({total: 0, rows: []})), "No matching rows");
  assert.equal(rangeText(page({offset: 8, total: 11, rows: [row(), row(1), row(2)]})), "9–11 of 11");
});
