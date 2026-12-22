import { test } from "node:test";
import assert from "node:assert/strict";
import { decimal, exactInteger, display } from "./modelTableAdapter.js";

test("integer controls compare original decimal digits and engineering controls preserve them", () => {
  const safe = (input:string) => exactInteger(input, Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER);
  for (const token of ["1.00000000000000001", "9007199254740991.1", "9007199254740992",
    "9007199254740993", "-9007199254740992", "-1e-99999999", "1e99999999999999999", "0x10"]) {
    assert.throws(() => safe(token), token);
  }
  assert.equal(safe("90071992547409910e-1"), Number.MAX_SAFE_INTEGER);
  assert.equal(safe("-.00000009007199254740991e23"), Number.MIN_SAFE_INTEGER);
  assert.equal(safe("0e9999999999999999"), 0);
  assert.equal(safe("+000.500e1"), 5);
  assert.equal(exactInteger("1.60e1",1,16),16);
  assert.throws(() => exactInteger("16.00000000000000001",1,16));
  assert.throws(() => exactInteger("17",1,16));
  for (const token of ["9007199254740991", "9007199254740992", "9007199254740993", "-0"]) {
    assert.equal(decimal(token), token);
  }
  assert.deepEqual(display.get("display_temperature"), ["K","degC","degF","degR"]);
});
