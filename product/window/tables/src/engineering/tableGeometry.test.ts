import {test} from "node:test";
import assert from "node:assert/strict";
import {adjacentRow} from "./tableGeometry.js";

test("movement by page and row stays within the visible list",()=>{
  assert.equal(adjacentRow(4,"PageDown",10,3),7);
  assert.equal(adjacentRow(7,"PageDown",10,3),9);
  assert.equal(adjacentRow(2,"PageUp",10,3),0);
  assert.equal(adjacentRow(0,"ArrowUp",10,3),0);
  assert.equal(adjacentRow(9,"ArrowDown",10,3),9);
  assert.equal(adjacentRow(0,"Tab",10,3),undefined);
});
