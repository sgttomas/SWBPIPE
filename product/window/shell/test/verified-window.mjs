import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { verifyUnansweredWindow } from "../src/features/load-cases/unansweredWindow.test.mjs";

function compare(bytes, verifyRenumberWindow, verifyFindWindow) {
  const results = JSON.parse(bytes);
  assert.equal(verifyUnansweredWindow(results), 16);
  assert.equal(verifyRenumberWindow(results), 10);
  assert.equal(verifyFindWindow(results), 26);
  return createHash("sha256").update(bytes).digest("hex");
}

if (process.argv[2] === "--verified") {
  // Why: Only a product run includes the real-window readers in the staged workspace.
  const { verifyRenumberWindow } = await import("../../../checks/real-window/renumber.mjs");
  const { verifyFindWindow } = await import("../../../checks/real-window/find-and-change.mjs");
  process.stdout.write(compare(readFileSync(0), verifyRenumberWindow, verifyFindWindow));
} else {
  test("a run without the required product launch earns no comparison", () => {
    assert.throws(() => compare(JSON.stringify({window:"product", launches:[], steps:[]})), assert.AssertionError);
  });
}
