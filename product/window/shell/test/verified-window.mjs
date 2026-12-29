import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { verifyUnansweredWindow } from "../src/features/load-cases/unansweredWindow.test.mjs";

function compare(bytes) {
  assert.equal(verifyUnansweredWindow(JSON.parse(bytes)), 16);
  return createHash("sha256").update(bytes).digest("hex");
}

if (process.argv[2] === "--verified") {
  process.stdout.write(compare(readFileSync(0)));
} else {
  test("a run without the required product launch earns no comparison", () => {
    assert.throws(() => compare(JSON.stringify({window:"product", launches:[], steps:[]})), assert.AssertionError);
  });
}
