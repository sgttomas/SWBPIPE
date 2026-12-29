import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { verifyCaseFrictionWindow } from "../src/features/load-cases/caseFrictionWindow.test.mjs";
import { verifyHydrostaticWindow } from "../src/features/load-cases/hydrostaticWindow.test.mjs";
import { verifyImposedMotionWindow } from "../src/features/load-cases/imposedMotionWindow.test.mjs";
import { verifyDirectSpringWindow, verifyUnansweredWindow } from "../src/features/load-cases/unansweredWindow.test.mjs";

const comparisons = [
  [verifyUnansweredWindow, 16],
  [verifyImposedMotionWindow, 24],
  [verifyHydrostaticWindow, 37],
  [verifyDirectSpringWindow, 2],
  [verifyCaseFrictionWindow, 58],
];

function compare(bytes) {
  const results = JSON.parse(bytes);
  for (const [read, count] of comparisons) assert.equal(read(results), count, read.name);
  return createHash("sha256").update(bytes).digest("hex");
}

if (process.argv[2] === "--verified") {
  // Why: Only the product capture includes the runner. Isolated shell tests have just the window packages.
  const { verifySeismicWindow } = await import("../../../checks/real-window/seismic-entry.mjs");
  comparisons.push([verifySeismicWindow, 14]);
  const { verifyCategoryHistory } = await import("../../../checks/real-window/category-history.mjs");
  comparisons.push([verifyCategoryHistory, 41]);
  const { verifyWindWindow } = await import("../../../checks/real-window/wind-entry.mjs");
  comparisons.push([function wind(results) {
    const other = row => row.file !== "steps/DEL-10-05/wind-entry.json";
    const omitted = {...results, launches:results.launches.filter(other), steps:results.steps.filter(other)};
    assert.throws(() => verifyWindWindow(omitted), /wind-entry launch/);
    return verifyWindWindow(results);
  }, 27]);
  const { verifyThermalWindow } = await import("../../../checks/real-window/thermal-interval.mjs");
  comparisons.push([verifyThermalWindow, 11]);
  const { verifySpringOffers } = await import("../../../checks/real-window/spring-offers.mjs");
  comparisons.push([verifySpringOffers, 45]);
  const { verifyOperatingConditions } = await import("../../../checks/real-window/operating-conditions.mjs");
  comparisons.push([verifyOperatingConditions, 41]);
  const { verifyExistingCaseWeight } = await import("../../../checks/real-window/weight-existing-case.mjs");
  comparisons.push([verifyExistingCaseWeight, 16]);
  process.stdout.write(compare(readFileSync(0)));
} else {
  for (const [read] of comparisons) {
    test(read.name + " requires its own product evidence", () => {
      assert.throws(() => read({window:"product", launches:[], steps:[]}), assert.AssertionError);
    });
  }
  test("a run without the required product launch earns no comparison", () => {
    assert.throws(() => compare(JSON.stringify({window:"product", launches:[], steps:[]})), assert.AssertionError);
  });
}
