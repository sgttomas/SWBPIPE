// DEL-07-05 REQ-023: the printed conditioning figure against an independent reference.
// `fixtures/results/conditioning_figure_reference.txt` is written by
// `tools/fixtures/conditioning_figure_reference.py` (Python `decimal`, correctly rounded
// base-ten logarithm at 80 significant digits, no code shared with the rule): rcond = 1,
// every rounding boundary of the display over the whole binary64 range (0.05, each x.x5,
// 7.7, 7.9, each x.xx5) with its nearest binary64 and the neighbours one unit in the last
// place either side, and 4,000 random rcond from seed 20261130. Regenerate with
// `python3 tools/fixtures/conditioning_figure_reference.py --write`; `--check` says whether
// the committed table is current.
import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { formatConditioningFigure } from "./numericalHealth";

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
});
