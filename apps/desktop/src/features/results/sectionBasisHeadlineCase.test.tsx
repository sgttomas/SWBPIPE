// PR 626 review finding 5(d): the stress headline names its case on both routes: from the rows held
// for a whole-value result, and by one bounded native lookup of its row for a result held natively.
import { render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { MechanicsResult } from "../../types";

const lookup = vi.hoisted(() => vi.fn());
vi.mock("../../services/nativeResult", async (original) => ({
  ...(await original<typeof import("../../services/nativeResult")>()),
  isNativeResult: (value: unknown) => Boolean(value && (value as { __native?: boolean }).__native),
  lookupNativeRows: lookup
}));

import { SectionBasisHeadlines } from "./ResultsPanel";

const ROW = { id: "result:max:load:L-1:pipe:P-1:nominal_section", kind: "k", entity_ref: "pipe:P-1", value: 1.5e8, unit: "Pa", basis_ref: { ref_type: "load_case", ref_id: "load:L-1" } };
const summary = { max_open_formula_stress_nominal_section: { value: 1.5e8, unit: "Pa", location_ref: "pipe:P-1", result_ref: ROW.id } };

describe("the stress headline's case", () => {
  it("is read from the held rows for a whole-value result", () => {
    render(<SectionBasisHeadlines result={{ summary, results: [ROW] } as unknown as MechanicsResult} />);
    expect(screen.getByTestId("section-basis-headline-case-nominal_section").textContent).toBe("Load case load:L-1");
    expect(screen.getByTestId("section-basis-headline-place-nominal_section").textContent).toBe("pipe P-1");
  });

  it("is read by a bounded lookup of its row for a result held natively", async () => {
    lookup.mockResolvedValue({ rowCount: 1, ordinals: [], kinds: [], ids: [{ ordinal: 0, text: JSON.stringify(ROW), row: ROW }] });
    render(<SectionBasisHeadlines result={{ summary, __native: true } as unknown as MechanicsResult} />);
    await waitFor(() => expect(screen.getByTestId("section-basis-headline-case-nominal_section").textContent).toBe("Load case load:L-1"));
    expect(lookup).toHaveBeenCalledWith(expect.anything(), { ids: [ROW.id], match: "first" });
  });

  it("names no case where the native lookup finds no row", async () => {
    lookup.mockReset();
    lookup.mockResolvedValue({ rowCount: 1, ordinals: [], kinds: [], ids: [null] });
    render(<SectionBasisHeadlines result={{ summary, __native: true } as unknown as MechanicsResult} />);
    await waitFor(() => expect(lookup).toHaveBeenCalled());
    expect(screen.queryByTestId("section-basis-headline-case-nominal_section")).toBeNull();
  });
});
