import assert from "node:assert/strict";
import { test } from "node:test";
import { page,row } from "../results/test/page.js";
import { requireRows } from "./resultRefLookup.js";

test("malformed positions, duplicate ordinals and nonfinite values never enter a table", () => {
  for (const rows of [[row(-1)],[row(0.1)],[row(Number.MAX_SAFE_INTEGER+1)],[row(),row()]]) {
    assert.throws(()=>requireRows(page({rows})), /Missing or repeated result position/);
  }
  for (const value of [Infinity, NaN]) {
    assert.throws(()=>requireRows(page({rows:[{...row(), value}]})), /Incomplete result row/);
  }
  requireRows(page({rows:[row(3),row(0),{...row(4),value:null}]}));
});
