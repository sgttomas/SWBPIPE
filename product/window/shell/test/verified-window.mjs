import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { verifyUnansweredWindow } from "../src/features/load-cases/unansweredWindow.test.mjs";

if (process.argv[2] === "--verified") {
  // Why: Only the product run carries the real-window readers and their setup inputs.
  const { verifyRenumberWindow } = await import("../../../checks/real-window/renumber.mjs");
  const { verifyFindWindow } = await import("../../../checks/real-window/find-and-change.mjs");
  const { verifyGenerateWindow } = await import("../../../checks/real-window/generate.mjs");
  const { verifyRepeatWindow } = await import("../../../checks/real-window/repeat.mjs");
  const { verifyJoinedMirrorWindow } = await import("../../../checks/real-window/joined-mirror.mjs");
  const { verifyRotateSplitWindow } = await import("../../../checks/real-window/rotate-split.mjs");
  const { verifyTranslatedCopyWindow } = await import("../../../checks/real-window/translated-copy.mjs");
  const bytes = readFileSync(0);
  const results = JSON.parse(bytes);
  assert.equal(verifyUnansweredWindow(results), 16);
  const other = row => row.file !== "steps/DEL-05-04/renumber.json";
  const omitted = {...results, launches:results.launches.filter(other), steps:results.steps.filter(other)};
  assert.throws(() => verifyRenumberWindow(omitted), /renumber launch/);
  assert.equal(verifyRenumberWindow(results), 14);
  assert.equal(verifyFindWindow(results), 32);
  assert.equal(verifyGenerateWindow(results), 11);
  assert.equal(verifyRepeatWindow(results), 22);
  assert.equal(verifyJoinedMirrorWindow(results), 8);
  assert.equal(verifyRotateSplitWindow(results), 17);
  assert.equal(verifyTranslatedCopyWindow(results), 8);
  process.stdout.write(createHash("sha256").update(bytes).digest("hex"));
} else {
  test("a run without the required product launch earns no comparison", () => {
    assert.throws(() => verifyUnansweredWindow({window:"product", launches:[], steps:[]}), assert.AssertionError);
  });
}
