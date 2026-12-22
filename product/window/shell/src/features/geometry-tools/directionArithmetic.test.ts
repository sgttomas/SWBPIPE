/** B5 (DEL-07-01 Design `split-and-slope-entry.md` §3): the length-and-direction, angle and
 * "1 in n" slope conversions, checked against independent hand values. The unit conversion is
 * supplied separately from the arithmetic. */
import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { convert } from "./trial.js";
import { computeDirectionEnd, directionDraftIssue, emptyDirectionDraft, exactCoordinateText, type DirectionDraft } from "./directionArithmetic.js";

const draft = (extra: Partial<DirectionDraft>): DirectionDraft => ({ ...emptyDirectionDraft("ft"), ...extra });
const dir = (x: string, y: string, z: string) => ({ direction: { x, y, z } });
const ULP = (value: number) => Math.abs(value) * Number.EPSILON;

describe("slope: 1 in n over the horizontal run (no trigonometry)", () => {
  it("a drain falling 1 in 48 over 12 ft along +X, +Z up: (12, 0, −1/4) exactly", async () => {
    const end = await computeDirectionEnd(draft({ mode: "slope", length: "12", ...dir("1", "0", "0"), up: "+z", slopeN: "48", slopeSense: "falls" }), { x: 2, y: 3, z: 0.5 }, "ft", convert);
    assert.deepEqual(end.increment, { x: 12, y: 0, z: -0.25 });
    assert.deepEqual(end.position, { x: 14, y: 3, z: 0.25 });
  });

  it("rises, with −Y up: the vertical increment is along −Y", async () => {
    const end = await computeDirectionEnd(draft({ mode: "slope", length: "10", ...dir("0", "0", "-2"), up: "-y", slopeN: "100", slopeSense: "rises" }), { x: 0, y: 0, z: 0 }, "ft", convert);
    assert.deepEqual(end.position, { x: 0, y: -0.1, z: -10 });
  });

  it("a diagonal horizontal direction: each horizontal component is run / √2 within one ulp", async () => {
    const end = await computeDirectionEnd(draft({ mode: "slope", length: "12", ...dir("1", "1", "0"), up: "+z", slopeN: "50", slopeSense: "falls" }), { x: 0, y: 0, z: 0 }, "ft", convert);
    const hand = 8.485281374238570; // 12 / √2 = 6√2
    assert.ok(Math.abs(end.position.x - hand) <= ULP(hand));
    assert.equal(end.position.y, end.position.x);
    assert.equal(end.position.z, -0.24);
  });

  it("the run in another unit is converted first (engine conversion), then divided: 120 in = 10 ft", async () => {
    const end = await computeDirectionEnd(draft({ mode: "slope", length: "120", lengthUnit: "in", ...dir("0", "1", "0"), up: "+z", slopeN: "40", slopeSense: "falls" }), { x: 1, y: 1, z: 1 }, "ft", convert);
    assert.equal(end.lengthInProjectUnit, 10);
    assert.deepEqual(end.position, { x: 1, y: 11, z: 0.75 });
  });
});

describe("angle from the horizontal", () => {
  it("2 ft at 30° rising along +X, +Z up: (√3, 0, 1) within one ulp", async () => {
    const end = await computeDirectionEnd(draft({ mode: "angle", length: "2", ...dir("1", "0", "0"), up: "+z", angle: "30", angleUnit: "deg" }), { x: 0, y: 0, z: 0 }, "ft", convert);
    assert.ok(Math.abs(end.position.x - 1.7320508075688772) <= ULP(1.7320508075688772));
    assert.equal(end.position.y, 0);
    assert.ok(Math.abs(end.position.z - 1) <= ULP(1));
  });

  it("−45° falls; 0° is exactly horizontal", async () => {
    const down = await computeDirectionEnd(draft({ mode: "angle", length: "4", ...dir("0", "3", "0"), up: "+z", angle: "-45", angleUnit: "deg" }), { x: 0, y: 0, z: 0 }, "ft", convert);
    const hand = 2.8284271247461903; // 4 / √2
    assert.ok(Math.abs(down.position.y - hand) <= ULP(hand));
    assert.ok(Math.abs(down.position.z + hand) <= ULP(hand));
    const flat = await computeDirectionEnd(draft({ mode: "angle", length: "4", ...dir("0", "3", "0"), up: "+z", angle: "0", angleUnit: "rad" }), { x: 1, y: 1, z: 1 }, "ft", convert);
    assert.deepEqual(flat.position, { x: 1, y: 5, z: 1 });
  });

  it("90° is refused: a vertical element is entered as a direction vector", async () => {
    await assert.rejects(computeDirectionEnd(draft({ mode: "angle", length: "4", ...dir("1", "0", "0"), up: "+z", angle: "90", angleUnit: "deg" }), { x: 0, y: 0, z: 0 }, "ft", convert), /strictly between −90° and 90°/);
  });
});

describe("length along a direction vector", () => {
  it("(3, 4, 0) is normalized: 10 ft gives (6, 8, 0) exactly", async () => {
    const end = await computeDirectionEnd(draft({ mode: "vector", length: "10", ...dir("3", "4", "0") }), { x: 0.5, y: 0.25, z: 2 }, "ft", convert);
    assert.deepEqual(end.position, { x: 6.5, y: 8.25, z: 2 });
  });

  it("an axis direction gives the length exactly; no vertical axis is needed", async () => {
    const end = await computeDirectionEnd(draft({ mode: "vector", length: "3.048", lengthUnit: "m", ...dir("0", "0", "-7") }), { x: 0, y: 0, z: 12.5 }, "ft", convert);
    assert.equal(end.lengthInProjectUnit, 10);
    assert.deepEqual(end.position, { x: 0, y: 0, z: 2.5 });
  });

  it("a −0 start coordinate and a −0 direction component give +0, never −0", async () => {
    const end = await computeDirectionEnd(draft({ mode: "vector", length: "2", ...dir("-0", "1", "0") }), { x: -0, y: 0, z: -0 }, "ft", convert);
    assert.equal(Object.is(end.position.x, 0), true);
    assert.equal(Object.is(end.position.z, 0), true);
    assert.equal(exactCoordinateText(-0), "0");
  });
});

describe("refusals: nothing is assumed", () => {
  for (const [entry, unit, text] of [
    [draft({}), "ft", "Choose how the end point is entered"],
    [draft({ mode: "slope", length: "12", ...dir("1", "0", "0"), slopeN: "48", slopeSense: "falls" }), "ft", "State which global direction is up"],
    [draft({ mode: "slope", length: "12", ...dir("1", "0", "0.5"), up: "+z", slopeN: "48", slopeSense: "falls" }), "ft", "must have a zero Z component"],
    [draft({ mode: "slope", length: "12", ...dir("1", "0", "0"), up: "+z", slopeN: "48" }), "ft", "falls or rises"],
    [draft({ mode: "slope", length: "12", ...dir("1", "0", "0"), up: "+z", slopeN: "0", slopeSense: "falls" }), "ft", "greater than zero"],
    [draft({ mode: "vector", length: "-1", ...dir("1", "0", "0") }), "ft", "greater than zero"],
    [draft({ mode: "vector", length: "1", ...dir("0", "0", "0") }), "ft", "nonzero vector"],
    [draft({ mode: "vector", length: "1", lengthUnit: "", ...dir("1", "0", "0") }), "ft", "Choose the length unit"],
    [draft({ mode: "angle", length: "1", ...dir("1", "0", "0"), up: "+z", angle: "10" }), "ft", "Choose the angle unit"],
    [draft({ mode: "vector", length: "1", ...dir("1", "0", "0") }), undefined, "project length unit is not set"]
  ] as const) it(text, () => {
    assert.ok(directionDraftIssue(entry, unit).includes(text));
  });
});

describe("scaled normalization (r1): any finite nonzero direction has unit length", () => {
  // Stated bound: |‖u‖ − 1| ≤ 3u to first order, u = 2⁻⁵³. Measuring ‖u‖ in binary64 adds up
  // to about 3u more, so the check allows 6u (= 3 · Number.EPSILON).
  const norm = (v: { x: number; y: number; z: number }) => Math.sqrt(v.x * v.x + v.y * v.y + v.z * v.z);
  const BOUND = 3 * Number.EPSILON;
  for (const [name,x,y,z] of [
    ["tiny (squares underflow)", "2e-162", "0", "0"],
    ["tiny, three components", "1e-162", "2e-162", "-3e-162"],
    ["huge (squares overflow)", "1e160", "2e160", "-3e160"],
    ["huge, one component", "0", "-1.5e+307", "0"],
    ["mixed scale (one square overflows, one underflows)", "3e-170", "4e155", "1"],
    ["mixed tiny and ordinary", "1e-300", "0", "-2.5"]
  ]) it(name+": the increment has the entered length within the bound", async () => {
    const end = await computeDirectionEnd(draft({ mode: "vector", length: "10", ...dir(x, y, z) }), { x: 0, y: 0, z: 0 }, "ft", convert);
    assert.ok(Math.abs(norm(end.increment) / 10 - 1) <= BOUND);
  });

  it("a tiny direction along X gives exactly the length along X", async () => {
    const end = await computeDirectionEnd(draft({ mode: "vector", length: "10", ...dir("2e-162", "0", "0") }), { x: 0, y: 0, z: 0 }, "ft", convert);
    assert.deepEqual(end.position, { x: 10, y: 0, z: 0 });
  });

  it("a tiny horizontal direction for a slope keeps the run", async () => {
    const end = await computeDirectionEnd(draft({ mode: "slope", length: "12", ...dir("1e-200", "1e-200", "0"), up: "+z", slopeN: "48", slopeSense: "falls" }), { x: 0, y: 0, z: 0 }, "ft", convert);
    assert.ok(Math.abs(Math.hypot(end.increment.x, end.increment.y) / 12 - 1) <= BOUND);
    assert.equal(end.increment.z, -0.25);
  });
});

describe("all six up directions (r1), angle and slope", () => {
  // For each up direction, a horizontal direction along another axis; hand values.
  const cases = [
    ["+x", "x", 1, { x: "0", y: "1", z: "0" }, "y"],
    ["-x", "x", -1, { x: "0", y: "0", z: "1" }, "z"],
    ["+y", "y", 1, { x: "0", y: "0", z: "-1" }, "z"],
    ["-y", "y", -1, { x: "1", y: "0", z: "0" }, "x"],
    ["+z", "z", 1, { x: "-1", y: "0", z: "0" }, "x"],
    ["-z", "z", -1, { x: "0", y: "1", z: "0" }, "y"]
  ] as const;
  for (const [up,axis,sign,h,along] of cases) it("up "+up+": a slope falling 1 in 48 over 12 drops 0.25 along the down sense and an angle of 30° rises", async () => {
    const hSign = Number(h[along]);
    const slope = await computeDirectionEnd(draft({ mode: "slope", length: "12", direction: { ...h }, up, slopeN: "48", slopeSense: "falls" }), { x: 0, y: 0, z: 0 }, "ft", convert);
    const expected = { x: 0, y: 0, z: 0 };
    expected[along] = 12 * hSign;
    expected[axis] = -0.25 * sign;
    assert.deepEqual(slope.position, expected);
    const angle = await computeDirectionEnd(draft({ mode: "angle", length: "2", direction: { ...h }, up, angle: "30", angleUnit: "deg" }), { x: 0, y: 0, z: 0 }, "ft", convert);
    assert.ok(Math.abs(angle.position[along] - 1.7320508075688772 * hSign) <= ULP(1.7320508075688772));
    assert.ok(Math.abs(angle.position[axis] - sign) <= ULP(1));
    const third = (["x", "y", "z"] as const).find((c) => c !== axis && c !== along)!;
    assert.equal(angle.position[third], 0);
  });
});
