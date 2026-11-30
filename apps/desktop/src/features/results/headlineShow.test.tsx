// PR 626 second-round review item B: a headline's Show always lands on the headline's own value: its
// node or support, in its case, in its component's column. Where the summary's current choices would
// hide that cell, Show changes them and says so; it never marks or reveals a cell that does not hold
// that value. The two reproductions are the reviewer's, wired as App wires them (each Show hands the
// summary a new focus value).
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { overlayModel, overlayResult, row } from "../../test-support/resultOverlayFixtures";
import type { MechanicsResult, PreviewModel } from "../../types";
import { setSurfaceVisibilityProbeForTests } from "../workspace/surfaceReveal";
import { DisplacementExtremesPanel, type DisplacementFocusCell } from "./DisplacementExtremesPanel";
import { numericalHealthView, parseNumericalHealth, type ResultOverlayStanding } from "./numericalHealth";
import { ResultsHeadline } from "./ResultsHeadline";
import { SupportLoadSummaryPanel, type SupportFocusCell } from "./SupportLoadSummaryPanel";

type Row = MechanicsResult["results"][number];
const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
const L2 = { ref_type: "load_case", ref_id: "load:L-2" } as const;

function model(): PreviewModel {
  return {
    ...overlayModel(),
    supports: [
      { id: "support:S-A", label: "Anchor A", node: "node:A", family: "anchor", restraints: [] },
      { id: "support:S-C", label: "Guide C", node: "node:C", family: "guide", restraints: [] }
    ]
  } as unknown as PreviewModel;
}
const standing: ResultOverlayStanding = (() => {
  const parsed = parseNumericalHealth({
    route: "generic", verdict_only: false, combinations: [],
    cases: ["load:L-1", "load:L-2"].map((caseId) => ({ case_id: caseId, state: "checks_passed", code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [], record_eligible: true }))
  });
  return { eligible: true, health: numericalHealthView(parsed, { eligible: true, verdictHold: false }) };
})();
const meta = (component: string) => ({ component, coordinate_system: "global", location: "node", basis: "invented", sign_convention: "invented" });
const ux = (node: string, basis: Row["basis_ref"], value: number) => row(`u:${node}:x:${basis!.ref_id}`, "global_nodal_displacement_x", node, value, "mm", { basis_ref: basis, metadata: meta("nodal_displacement_x") });
function reactions(support: string, basis: Row["basis_ref"], f: [number, number, number], m: [number, number, number]): Row[] {
  return (["Fx", "Fy", "Fz", "Mx", "My", "Mz"] as const).map((component, index) =>
    row(`r:${support}:${component}:${basis!.ref_id}`, "support_reaction_component_v2", support, index < 3 ? f[index] : m[index - 3], index < 3 ? "N" : "N*m", { basis_ref: basis, metadata: meta(component) }));
}

let revealed: Element[];
const original = Element.prototype.scrollIntoView;
beforeEach(() => {
  revealed = [];
  setSurfaceVisibilityProbeForTests(() => true);
  Element.prototype.scrollIntoView = function (this: Element) { revealed.push(this); };
});
afterEach(() => {
  Element.prototype.scrollIntoView = original;
  setSurfaceVisibilityProbeForTests(null);
});
const revealedCells = () => revealed.filter((element) => element.tagName === "TD");

describe("Show on the displacement headline", () => {
  function Session({ result }: { result: MechanicsResult }) {
    const [node, setNode] = useState<string | null>(null);
    const [focus, setFocus] = useState<DisplacementFocusCell | null>(null);
    return (
      <>
        <ResultsHeadline model={model()} result={result} standing={standing} onSelectNode={(nodeId, cell) => { setNode(nodeId); setFocus({ nodeId, ...cell }); }} />
        <DisplacementExtremesPanel model={model()} result={result} standing={standing} selectedNodeId={node} focusCell={focus} />
      </>
    );
  }

  it("chooses the winning case again when it was unticked, says so, and reveals the headline's own value", async () => {
    render(<Session result={overlayResult([ux("node:A", L1, 30), ux("node:A", L2, 2)])} />);
    expect(screen.getByTestId("results-headline-displacement-value").textContent).toBe("30 mm");
    const winning = screen.getByTestId("displacement-extremes-case-load_case:load:L-1") as HTMLInputElement;
    fireEvent.click(winning);
    expect(winning.checked).toBe(false);
    expect(screen.getByTestId("displacement-extremes-cell-node:A-ux-max").textContent).toContain("2");
    fireEvent.click(screen.getByTestId("results-headline-displacement-show"));
    await waitFor(() => expect(revealedCells()).toHaveLength(1));
    expect(winning.checked).toBe(true);
    const cell = screen.getByTestId("displacement-extremes-cell-node:A-ux-max");
    expect(cell).toHaveAttribute("data-focused", "true");
    expect(revealedCells()[0]).toBe(cell);
    expect(cell.textContent).toContain("30 mm");
    expect(screen.getByTestId("displacement-extremes-focus-note").textContent).toBe("To show the headline's value, this table chose Invented one (load:L-1) again.");
    expect(document.querySelectorAll('[data-focused="true"]')).toHaveLength(1);
  });

  it("changes nothing and says nothing where the user's choices already show the value", async () => {
    render(<Session result={overlayResult([ux("node:A", L1, 30), ux("node:A", L2, 2)])} />);
    fireEvent.click(screen.getByTestId("results-headline-displacement-show"));
    await waitFor(() => expect(revealedCells()).toHaveLength(1));
    expect(screen.queryByTestId("displacement-extremes-focus-note")).toBeNull();
    expect(screen.getByTestId("displacement-extremes-cell-node:A-ux-max")).toHaveAttribute("data-focused", "true");
  });

  it("lists every node again where the node filter left the headline's node out", async () => {
    const result = overlayResult([ux("node:A", L1, 30), ux("node:C", L1, 2)]);
    render(<Session result={result} />);
    const filter = screen.getByTestId("displacement-extremes-filter") as HTMLSelectElement;
    // The guide family's filter lists node C only (Guide C), so it leaves node A (Anchor A) out.
    const guides = [...filter.options].find((option) => /^Guide/.test(option.textContent ?? ""))!;
    fireEvent.change(filter, { target: { value: guides.value } });
    expect(screen.queryByTestId("displacement-extremes-row-node:A")).toBeNull();
    fireEvent.click(screen.getByTestId("results-headline-displacement-show"));
    await waitFor(() => expect(revealedCells()).toHaveLength(1));
    expect(filter.value).toBe("all");
    expect(screen.getByTestId("displacement-extremes-focus-note").textContent).toMatch(/^To show the headline's value, this table listed /);
    expect(screen.getByTestId("displacement-extremes-cell-node:A-ux-max")).toHaveAttribute("data-focused", "true");
  });
});

describe("Show on a support headline", () => {
  function Session({ result }: { result: MechanicsResult }) {
    const [support, setSupport] = useState<string | null>(null);
    const [focus, setFocus] = useState<SupportFocusCell | null>(null);
    return (
      <>
        <ResultsHeadline model={model()} result={result} standing={standing} onSelectSupport={(supportId, cell) => { setSupport(supportId); setFocus({ supportId, caseKey: cell.caseKey, column: cell.column, resultId: cell.resultId }); }} />
        <SupportLoadSummaryPanel model={model()} result={result} standing={standing} focusSupportId={support} focusCell={focus} />
      </>
    );
  }

  it("shows the headline's support again after the user chose another, says so, and reveals its own value", async () => {
    render(<Session result={overlayResult([...reactions("support:S-A", L1, [12, 0, 0], [0, 0, 0]), ...reactions("support:S-C", L1, [4, 0, 0], [1, 0, 0])])} />);
    const show = screen.getByTestId("results-headline-support-force-show");
    fireEvent.click(show);
    await waitFor(() => expect(revealedCells()).toHaveLength(1));
    expect(revealedCells()[0].textContent).toBe("12 N");
    const select = screen.getByTestId("support-load-select") as HTMLSelectElement;
    fireEvent.change(select, { target: { value: "support:S-C" } });
    expect(document.querySelectorAll('[data-focused="true"]')).toHaveLength(0);
    fireEvent.click(show);
    await waitFor(() => expect(revealedCells()).toHaveLength(2));
    expect(select.value).toBe("support:S-A");
    expect(revealedCells()[1]).toBe(screen.getByTestId("support-load-cell-load_case:load:L-1-Fx"));
    expect(revealedCells()[1].textContent).toBe("12 N");
    expect(screen.getByTestId("support-load-focus-note").textContent).toBe("Showing Anchor A (support:S-A), the headline's value, in place of Guide C (support:S-C), which you had chosen.");
    fireEvent.change(select, { target: { value: "support:S-C" } });
    expect(screen.queryByTestId("support-load-focus-note")).toBeNull();
  });

  it("marks no cell that does not hold the headline's row", () => {
    const result = overlayResult(reactions("support:S-A", L1, [12, 0, 0], [0, 0, 0]));
    render(<SupportLoadSummaryPanel model={model()} result={result} standing={standing} focusSupportId="support:S-A" focusCell={{ supportId: "support:S-A", caseKey: "load_case:load:L-1", column: "Fx", resultId: "r:another-row" }} />);
    expect(document.querySelectorAll('[data-focused="true"]')).toHaveLength(0);
    expect(screen.getByTestId("support-load-row-load_case:load:L-1")).not.toHaveAttribute("aria-current");
  });
});
