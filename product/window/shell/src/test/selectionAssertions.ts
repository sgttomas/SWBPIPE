import assert from "node:assert/strict";
import { test } from "node:test";
export { describe, it } from "node:test";

/** The carried selection examples use these six comparisons. */
export function expect(actual: unknown) {
  return {
    toBe: (value: unknown) => assert.equal(actual, value),
    not: { toBe: (value: unknown) => assert.notEqual(actual, value) },
    toEqual: (value: unknown) => assert.deepEqual(actual, value),
    toBeNull: () => assert.equal(actual, null),
    toBeGreaterThan: (value: number) => assert.ok(typeof actual === "number" && actual > value),
    toHaveLength: (value: number) => assert.equal((actual as {length: number}).length, value),
  };
}

if (import.meta.main) test("selection assertions distinguish identity from equal contents", () => {
  const key = {type:"node", id:"n1"};
  expect(key).toEqual({...key});
  expect(key).not.toBe({...key});
  assert.throws(() => expect(key).toBe({...key}), assert.AssertionError);
  assert.throws(() => expect(key).not.toBe(key), assert.AssertionError);
  assert.throws(() => expect([key]).toHaveLength(0), assert.AssertionError);
  assert.throws(() => expect("2").toBeGreaterThan(1), assert.AssertionError);
});
