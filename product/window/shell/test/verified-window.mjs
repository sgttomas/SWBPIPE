import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { verifyUnansweredWindow } from "../src/features/load-cases/unansweredWindow.test.mjs";

function compare(bytes, verifyRenumberWindow) {
  const results = JSON.parse(bytes);
  assert.equal(verifyUnansweredWindow(results), 16);
  assert.equal(verifyRenumberWindow(results), 10);
  return createHash("sha256").update(bytes).digest("hex");
}

if (process.argv[2] === "--verified") {
  // Why: Only a product run includes the real-window readers in the staged workspace.
  const { verifyRenumberWindow } = await import("../../../checks/real-window/renumber.mjs");
  process.stdout.write(compare(readFileSync(0), verifyRenumberWindow));
} else {
  test("a run without the required product launch earns no comparison", () => {
    assert.throws(() => compare(JSON.stringify({window:"product", launches:[], steps:[]})), assert.AssertionError);
  });
}
