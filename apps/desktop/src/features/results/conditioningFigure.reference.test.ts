// DEL-07-05 REQ-023: the printed conditioning figure against an independent reference.
// `fixtures/results/conditioning_figure_reference.txt` is written by
// `tools/fixtures/conditioning_figure_reference.py` (Python `decimal`, correctly rounded
// base-ten logarithm at 80 significant digits, no code shared with the rule): rcond = 1,
// every rounding boundary of the display (0.05, each x.x5, 7.7, 7.9, each x.xx5; 3,253 that a
// binary64 rcond can reach, up to 323.25) with its nearest binary64 and the neighbours one unit
// in the last place either side, and 4,000 random rcond from seed 20261130. Regenerate with
// `python3 tools/fixtures/conditioning_figure_reference.py --write`; `--check` says whether
// the committed table is current.
import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { CONDITIONING_FIGURE_MAX_COMPARISONS, conditioningFigureComparisons, formatConditioningFigure } from "./numericalHealth";

const ROOT = resolve(__dirname, "../../../../..");
const ROWS = readFileSync(resolve(ROOT, "fixtures/results/conditioning_figure_reference.txt"), "utf8")
  .split("\n")
  .filter((line) => line.length > 0)
  .map((line) => line.split("\t") as [string, string]);

function fromBits(hex: string): number {
  const view = new DataView(new ArrayBuffer(8));
  view.setBigUint64(0, BigInt(`0x${hex}`));
  return view.getFloat64(0);
}

describe("formatConditioningFigure against the independent reference", () => {
  it("reads the whole committed table", () => {
    expect(ROWS.length).toBe(13739);
    expect(ROWS.filter(([, printed]) => /^7\.\d\d$/.test(printed)).length).toBe(64);
  });
  it("prints the reference's figure for every row", () => {
    const wrong = ROWS.flatMap(([hex, printed]) => {
      const got = formatConditioningFigure(fromBits(hex));
      return got === printed ? [] : [`${hex}: ${got} (reference ${printed})`];
    });
    expect(wrong.slice(0, 20)).toEqual([]);
    expect(wrong.length).toBe(0);
  });
  it("makes at most the derived number of comparisons on every row (7 outside the band, 21 in it)", () => {
    const over: string[] = [];
    let most = { outsideBand: 0, inBand: 0 };
    for (const [hex, printed] of ROWS) {
      const used = conditioningFigureComparisons(fromBits(hex));
      const band = /^7\.\d\d$/.test(printed) ? "inBand" : "outsideBand";
      most = { ...most, [band]: Math.max(most[band], used) };
      if (used > CONDITIONING_FIGURE_MAX_COMPARISONS[band]) over.push(`${hex}: ${used}`);
    }
    expect(over).toEqual([]);
    expect(most.outsideBand).toBeLessThanOrEqual(CONDITIONING_FIGURE_MAX_COMPARISONS.outsideBand);
    expect(most.inBand).toBeLessThanOrEqual(CONDITIONING_FIGURE_MAX_COMPARISONS.inBand);
    console.info(`most comparisons over the table: ${most.outsideBand} outside the band, ${most.inBand} in it`);
  });
});
