import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { BreakableRef, storedValueText } from "./resultTableParts";

// PR 626 review finding 3: an identifier wraps only between its colon-separated parts (or a label at
// its spaces), each part kept whole; the text read from the cell is unchanged.
describe("BreakableRef", () => {
  it("keeps the text and offers a break only after each colon, each part whole", () => {
    const { container } = render(<span data-testid="cell"><BreakableRef text="result:support-action:11:load:RS-OPE-REF:12:support:RS-A:Fx" /></span>);
    expect(container.textContent).toBe("result:support-action:11:load:RS-OPE-REF:12:support:RS-A:Fx");
    expect([...container.querySelectorAll(".result-ref-part")].map((part) => part.textContent)).toEqual(["result:", "support-action:", "11:", "load:", "RS-OPE-REF:", "12:", "support:", "RS-A:", "Fx"]);
    expect(container.querySelectorAll("wbr")).toHaveLength(8);
  });

  it("without colons, breaks a label only at its spaces", () => {
    const { container } = render(<span><BreakableRef text="Load case load:RS-OPE" colons={false} /></span>);
    expect(container.textContent).toBe("Load case load:RS-OPE");
    expect([...container.querySelectorAll(".result-ref-part")].map((part) => part.textContent)).toEqual(["Load", "case", "load:RS-OPE"]);
    expect(container.querySelectorAll("wbr")).toHaveLength(0);
  });
});

// PR 626 review finding 10: the exact stored value on screen keeps a negative zero, as the CSV does.
describe("storedValueText", () => {
  it("keeps a stored negative zero and leaves every other value as its own text", () => {
    expect(storedValueText(-0)).toBe("-0");
    expect(storedValueText(0)).toBe("0");
    expect(storedValueText(-12.5)).toBe("-12.5");
    expect(storedValueText(0.1 + 0.2)).toBe("0.30000000000000004");
  });
});
