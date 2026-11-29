// PR 626 second-round review items F and I: the exact stored value is reachable without hovering.
// Each result table carries a line saying where the exact stored values are (the stylesheet shows it
// where a narrow pane leaves the Entered source column out), and the selected row's detail states
// the stored value in its stored unit whatever the display units, a stored -0 as -0. (The native
// route's detail is tested in NativeResultsPanel.native.test.tsx.)
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { DisplayQuantityRequest, DisplayQuantityResult } from "../../services/displayQuantityService";
import { overlayResult, row } from "../../test-support/resultOverlayFixtures";
import { DisplayUnitsProvider } from "../display-units";
import { ResultsPanel } from "./ResultsPanel";
import { RESULT_EXACT_VALUE_NOTE } from "./resultTableParts";

const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
const meta = { component: "nodal_displacement_x", coordinate_system: "global", location: "node", basis: "invented", sign_convention: "invented" };
const result = overlayResult([
  row("u:A", "global_nodal_displacement_x", "node:A", -0, "mm", { basis_ref: L1, metadata: meta }),
  row("u:B", "global_nodal_displacement_x", "node:B", 12.5, "mm", { basis_ref: L1, metadata: meta })
]);
const converter = async (requests: DisplayQuantityRequest[]): Promise<DisplayQuantityResult[]> =>
  requests.map((request) => ({ id: request.id, status: "converted", value: Number(request.value) / 1000, unit: request.to_unit }));

describe("the exact stored value", () => {
  it("is named, in words, above each result table", () => {
    render(<ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}} />);
    const notes = screen.getAllByTestId("result-exact-note");
    expect(notes.length).toBe(document.querySelectorAll(".result-group table").length);
    for (const note of notes) expect(note.textContent).toBe(RESULT_EXACT_VALUE_NOTE);
  });

  it("is stated as stored in the selected row's detail, whatever the display units", () => {
    render(<DisplayUnitsProvider initialPreference="SI" converter={converter}>
      <ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId="u:B" onSelectResult={() => {}} />
    </DisplayUnitsProvider>);
    expect(screen.getByTestId("selected-result-stored-value").textContent).toContain("12.5 mm");
  });

  it("states a stored -0 as -0 in the detail", () => {
    render(<ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId="u:A" onSelectResult={() => {}} />);
    expect(screen.getByTestId("selected-result-stored-value").textContent).toContain("-0 mm");
  });
});
