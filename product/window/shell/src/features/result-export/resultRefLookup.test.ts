import assert from "node:assert/strict";
import { test } from "node:test";
import { page,row } from "../results/test/page.js";
import { selectedRow } from "./resultRefLookup.js";

test("a result name shared by two cases never takes precedence over the requested ordinal", () => {
  const first=row(3);
  const next={...row(6),cells:first.cells.map((value,index)=>index===2?"load_case:B":value)};
  const both=page({rows:[first,next]});
  assert.equal(selectedRow(both,6),next);
  assert.equal(selectedRow(both,3),first);
  assert.equal(selectedRow(both,7),first);
  assert.equal(selectedRow(both),first);
  assert.equal(selectedRow(page({rows:[]}),3),undefined);
  assert.equal(selectedRow(undefined,3),undefined);
});
