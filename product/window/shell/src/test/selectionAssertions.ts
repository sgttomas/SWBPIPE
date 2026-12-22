import assert from "node:assert/strict";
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
