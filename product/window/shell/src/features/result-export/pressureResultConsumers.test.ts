import assert from "node:assert/strict";
import { test } from "node:test";
import { identity,job } from "../results/test/page.js";
import { belongsTo, sameSource, resultAge } from "./csvProvenance.js";

test("all result kinds use the same test for solve identity and currency", () => {
  assert.ok(belongsTo(identity,job));
  assert.ok(sameSource(identity,{...identity}));
  for (const other of [{...identity,state:"different"},{...identity,revision:42},{...identity,solve:"other"}]) {
    assert.equal(sameSource(identity,other),false);
  }
  assert.equal(resultAge(true,2,2),"Current revision");
  assert.equal(resultAge(false,2,2),"Earlier revision");
  assert.equal(resultAge(true,2,3),"Earlier revision");
  assert.equal(resultAge(true,2),"Earlier revision");
});
