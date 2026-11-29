// PR 626 review findings 6, 7, 8 and 9: what the Results stage's first screen and the summaries a
// headline leads to state beside their numbers.
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { overlayModel, overlayResult, row } from "../../test-support/resultOverlayFixtures";
import type { MechanicsResult, PreviewModel } from "../../types";
import { HANGER_LOAD_NOT_APPLIED_AS_PRELOAD } from "./hangerPreload";
import { numericalHealthView, parseNumericalHealth, type ResultOverlayStanding } from "./numericalHealth";
import { ResultsHeadline } from "./ResultsHeadline";
import { ResultsPanel } from "./ResultsPanel";
import { SupportLoadSummaryPanel } from "./SupportLoadSummaryPanel";

type Row = MechanicsResult["results"][number];
const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
const SIGN = "support-on-pipe; positive global force and right-hand couple about attached node";

function model(): PreviewModel {
  return { ...overlayModel(), supports: [{ id: "support:SH-1", label: "Hanger 1", node: "node:A", family: "variable_spring_hanger", restraints: [] }] } as unknown as PreviewModel;
}
const standing: ResultOverlayStanding = (() => {
  const parsed = parseNumericalHealth({ route: "generic", verdict_only: false, cases: [{ case_id: "load:L-1", state: "checks_passed", code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [] }], combinations: [] });
  return { eligible: true, health: numericalHealthView(parsed, { eligible: true, verdictHold: false }) };
})();
const reactions: Row[] = (["Fx", "Fy", "Fz", "Mx", "My", "Mz"] as const).map((component, index) =>
  row(`r:SH-1:${component}`, "support_reaction_component_v2", "support:SH-1", index === 2 ? -661.6 : 0, index < 3 ? "N" : "N*m",
    { basis_ref: L1, metadata: { component, coordinate_system: "global", location: "node", basis: "invented", sign_convention: SIGN } }));
const preload = (field: string) => ({ diagnostic_id: `d:${field}`, code: HANGER_LOAD_NOT_APPLIED_AS_PRELOAD, severity: "warning", message: "invented", affected_refs: ["support:SH-1", field] });
const result = { ...overlayResult(reactions), diagnostics: [preload("hanger.installed_load"), preload("hanger.cold_load")] } as unknown as MechanicsResult;

describe("the first screen's support values", () => {
  it("are labelled as global components, carry the rows' own sign convention, and show the hanger preload warning with them", () => {
    render(<ResultsHeadline model={model()} result={result} standing={standing} />);
    expect(screen.getByTestId("results-headline-support-force").querySelector("dt")!.textContent).toBe("Support force, largest global component");
    expect(screen.getByTestId("results-headline-displacement").querySelector("dt")!.textContent).toBe("Displacement, largest global component");
    expect(screen.getByTestId("results-headline-support-force-sign").textContent).toBe(` Sign, as the rows state it: ${SIGN}.`);
    expect(screen.getByTestId("results-headline-hanger-preload").textContent).toBe(
      "Spring hanger loads are not applied as preload: support:SH-1 (installed and cold load); results treat each hanger as a linear spring from zero load.");
    expect(screen.getByTestId("results-headline-basis").textContent).toContain("not the resultant");
  });

  it("state no sign convention the rows do not state", () => {
    const unsigned = overlayResult(reactions.map((item) => ({ ...item, metadata: { ...item.metadata!, sign_convention: undefined } })) as unknown as Row[]);
    render(<ResultsHeadline model={model()} result={unsigned} standing={standing} />);
    expect(screen.queryByTestId("results-headline-support-force-sign")).toBeNull();
    expect(screen.queryByTestId("results-headline-hanger-preload")).toBeNull();
  });
});

describe("the support load summary a headline leads to", () => {
  it("marks the chosen row, states the chosen value's unit in its cell, and shows the preload warning", () => {
    render(<SupportLoadSummaryPanel model={model()} result={result} standing={standing} focusSupportId="support:SH-1" focusCell={{ supportId: "support:SH-1", caseKey: "load_case:load:L-1", column: "Fz" }} />);
    const chosen = screen.getByTestId("support-load-row-load_case:load:L-1");
    expect(chosen).toHaveAttribute("aria-current", "true");
    expect(chosen.className).toContain("selected-result-row");
    const cell = screen.getByTestId("support-load-cell-load_case:load:L-1-Fz");
    expect(cell).toHaveAttribute("data-focused", "true");
    expect(cell.textContent).toBe("-661.6 N");
    expect(screen.getByTestId("support-load-cell-load_case:load:L-1-Fx").textContent).toBe("0");
    expect(screen.getByTestId("support-load-hanger-preload").textContent).toBe("This hanger's entered installed and cold load is not applied as preload: these values treat it as a linear spring from zero load.");
  });
});

describe("the standing statement", () => {
  it("stays in view, not folded, where it qualifies every number: an unsupported result", () => {
    const unsupported = { schema_version: "0.1.0", document_kind: "openpipestress.mechanics_result", run_id: "tiny", model_ref: "fixture",
      status: { mechanics: "MECHANICS_SOLVED", rule_check: "RULE_INPUTS_INCOMPLETE", professional_acceptance: "NOT_PROVIDED" }, summary: {}, diagnostics: [],
      results: [{ id: "tiny:0", kind: "global_nodal_rotation_x", value: 1, unit: "rad", entity_ref: "n1", basis_ref: { ref_type: "load_case", ref_id: "L1" } }] } as unknown as MechanicsResult;
    render(<ResultsPanel result={unsupported} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}} />);
    const line = screen.getByTestId("numerical-result-standing");
    expect(line).toHaveTextContent("Needs recompute");
    expect(line.closest("details")).toBeNull();
    expect(screen.queryByTestId("result-standing-details")).toBeNull();
  });
});
