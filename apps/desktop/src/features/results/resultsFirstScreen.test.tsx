// PR 626 review findings 6, 7, 8 and 9: what the Results stage's first screen and the summaries a
// headline leads to state beside their numbers.
import { render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import type { DisplayQuantityRequest, DisplayQuantityResult } from "../../services/displayQuantityService";
import { DisplayUnitsProvider } from "../display-units";
import { overlayModel, overlayResult, row } from "../../test-support/resultOverlayFixtures";
import type { MechanicsResult, PreviewModel } from "../../types";
import { HANGER_LOAD_NOT_APPLIED_AS_PRELOAD } from "./hangerPreload";
import { numericalHealthView, parseNumericalHealth, type ResultOverlayStanding } from "./numericalHealth";
import { ResultsHeadline } from "./ResultsHeadline";
import { ResultsPanel, standaloneNumericalHealth } from "./ResultsPanel";
import { rememberReceivedText } from "./resultReader";
import { ResultValueReadout } from "./resultTableParts";
import { largestSupportLoad } from "./resultsHeadlineValues";
import { buildSupportLoadSummaries } from "./supportLoadSummary";
import { SupportLoadSummaryPanel } from "./SupportLoadSummaryPanel";

type Row = MechanicsResult["results"][number];
const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
const SIGN = "support-on-pipe; positive global force and right-hand couple about attached node";

function model(): PreviewModel {
  return { ...overlayModel(), supports: [{ id: "support:SH-1", label: "Hanger 1", node: "node:A", family: "variable_spring_hanger", restraints: [] }] } as unknown as PreviewModel;
}
const standing: ResultOverlayStanding = (() => {
  const parsed = parseNumericalHealth({ route: "generic", verdict_only: false, cases: [{ case_id: "load:L-1", state: "checks_passed", code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [], record_eligible: true }], combinations: [] });
  return { eligible: true, health: numericalHealthView(parsed, { eligible: true, verdictHold: false }) };
})();
const reactions: Row[] = (["Fx", "Fy", "Fz", "Mx", "My", "Mz"] as const).map((component, index) =>
  row(`r:SH-1:${component}`, "support_reaction_component_v2", "support:SH-1", index === 2 ? -661.6 : 0, index < 3 ? "N" : "N*m",
    { basis_ref: L1, metadata: { component, coordinate_system: "global", location: "node", basis: "invented", sign_convention: SIGN } }));
const preload = (field: string) => ({ diagnostic_id: `d:${field}`, code: HANGER_LOAD_NOT_APPLIED_AS_PRELOAD, severity: "warning", message: "invented", affected_refs: ["support:SH-1", field] });
const result = { ...overlayResult(reactions), diagnostics: [preload("hanger.installed_load"), preload("hanger.cold_load")] } as unknown as MechanicsResult;

describe("the first screen's support values", () => {
  it("are labelled as global components and carry their own row's sign convention", () => {
    render(<ResultsHeadline model={model()} result={result} standing={standing} />);
    expect(screen.getByTestId("results-headline-support-force").querySelector("dt")!.textContent).toBe("Support force, largest global component");
    expect(screen.getByTestId("results-headline-displacement").querySelector("dt")!.textContent).toBe("Displacement, largest global component");
    expect(screen.getByTestId("results-headline-support-force-sign").textContent).toBe(` Sign, as its row states it: ${SIGN}.`);
    expect(screen.getByTestId("results-headline-basis").textContent).toContain("not the resultant");
  });

  // Second-round review item A: the convention shown is the winning row's own, never another row's
  // at the same support. The row shapes are the reference fixture's: an operating case's reactions,
  // and a result-state subtraction (operating minus sustained) whose row says it is a difference of
  // solved states, not an equilibrium state. Values are invented.
  it("state the winning row's own words where it is a combination, not the support's first convention", () => {
    const OPE = { ref_type: "load_case", ref_id: "load:L-OPE" } as const;
    const EXP = { ref_type: "combination", ref_id: "combination:L-EXP" } as const;
    const DIFFERENCE = "positive value follows explicit user result-state subtraction (minuend minus subtrahend) of matching source result sign conventions; a signed difference of solved states, not an equilibrium state";
    const moment = (basis: typeof OPE | typeof EXP, value: number, sign: string, extra: Record<string, unknown> = {}) => row(`r:SH-1:Mz:${basis.ref_id}`, "support_reaction_component_v2", "support:SH-1", value, "N*m",
      { basis_ref: basis, metadata: { component: "Mz", coordinate_system: "global", location: "node", basis: "invented", sign_convention: sign, ...extra } });
    const theModel = { ...model(), combinations: [{ id: "combination:L-EXP", label: "Expansion", basis: "result_state_subtraction", terms: [], provenance: "invented" }] } as unknown as PreviewModel;
    const health = (() => {
      const parsed = parseNumericalHealth({ route: "generic", verdict_only: false, cases: [{ case_id: "load:L-OPE", state: "checks_passed", code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [], record_eligible: true }],
        combinations: [{ combination_id: "combination:L-EXP", state: "checks_passed", cases: ["load:L-OPE"], withheld: false }] });
      return { eligible: true, health: numericalHealthView(parsed, { eligible: true, verdictHold: false }) } as ResultOverlayStanding;
    })();
    const rows = [moment(OPE, 10, SIGN), moment(EXP, -29, DIFFERENCE, { basis: "explicit_user_result_state_subtraction" })];
    render(<ResultsHeadline model={theModel} result={overlayResult(rows)} standing={health} />);
    expect(screen.getByTestId("results-headline-support-moment-case").textContent).toContain("L-EXP");
    expect(screen.getByTestId("results-headline-support-moment-sign").textContent).toBe(` Sign, as its row states it: ${DIFFERENCE}.`);
  });

  it("state the convention of the committed C_SIGNED fixture's winning rows, each its own", () => {
    const { request, envelope } = JSON.parse(readFileSync(resolve(__dirname, "../../../../../fixtures/results/skew_along_direction_combinations_preview.json"), "utf8"));
    rememberReceivedText(envelope, JSON.stringify(envelope));
    const health = standaloneNumericalHealth(envelope, null, request.model);
    const fixtureStanding = { eligible: true, health } as ResultOverlayStanding;
    render(<ResultsHeadline model={request.model} result={envelope} standing={fixtureStanding} />);
    const summaries = buildSupportLoadSummaries({ model: request.model, result: envelope, standing: fixtureStanding });
    for (const [group, testId] of [["force", "results-headline-support-force"], ["moment", "results-headline-support-moment"]] as const) {
      const headline = largestSupportLoad(summaries, group);
      expect(headline.state).toBe("available");
      if (headline.state !== "available") continue;
      const winner = (envelope as MechanicsResult).results.find((item) => item.id === headline.value.resultId)!;
      expect(winner.basis_ref?.ref_id).toBe("C_SIGNED");
      expect(screen.getByTestId(`${testId}-sign`).textContent).toBe(` Sign, as its row states it: ${winner.metadata!.sign_convention}.`);
    }
  });

  // The headline states the number the summary's cell it leads to states: the stored unit by the
  // display rule, whatever the session's display units.
  it("state the value in the stored unit under SI display units, as the summary's cell does", async () => {
    const converter = async (requests: DisplayQuantityRequest[]): Promise<DisplayQuantityResult[]> =>
      requests.map((request) => ({ id: request.id, status: "converted", value: Number(request.value) * 1000, unit: request.to_unit }));
    render(<DisplayUnitsProvider initialPreference="SI" converter={converter}>
      <ResultsHeadline model={model()} result={result} standing={standing} />
      <SupportLoadSummaryPanel model={model()} result={result} standing={standing} focusSupportId="support:SH-1" focusCell={{ supportId: "support:SH-1", caseKey: "load_case:load:L-1", column: "Fz" }} />
      <span data-testid="converted-probe"><ResultValueReadout quantity={{ value: 1, unit: "N", dimension_id: "force" }} /></span>
    </DisplayUnitsProvider>);
    // Once the session's converter has answered (the probe converted), the headline still states the stored unit.
    await waitFor(() => expect(screen.getByTestId("converted-probe").textContent).toContain("1000"));
    expect(screen.getByTestId("results-headline-support-force-value").textContent).toBe("-661.6 N");
    expect(screen.getByTestId("support-load-cell-load_case:load:L-1-Fz").textContent).toBe("-661.6 N");
  });

  it("state no sign convention the rows do not state", () => {
    const unsigned = overlayResult(reactions.map((item) => ({ ...item, metadata: { ...item.metadata!, sign_convention: undefined } })) as unknown as Row[]);
    render(<ResultsHeadline model={model()} result={unsigned} standing={standing} />);
    expect(screen.queryByTestId("results-headline-support-force-sign")).toBeNull();
  });
});

describe("a headline that compares nothing", () => {
  // Third-round review item 4: every node left out, the line names three and the full list is beside it.
  it("offers the full list of the places left out", () => {
    const L2 = { ref_type: "load_case", ref_id: "load:L-2" } as const;
    const ids = ["A", "B", "C", "D"];
    const theModel = { ...model(), nodes: ids.map((id, index) => ({ id: `node:${id}`, label: `N-${id}`, position: { x: index, y: 0, z: 0 } })) } as unknown as PreviewModel;
    const twoCases = (() => {
      const parsed = parseNumericalHealth({ route: "generic", verdict_only: false, combinations: [],
        cases: ["load:L-1", "load:L-2"].map((caseId) => ({ case_id: caseId, state: "checks_passed", code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [], record_eligible: true })) });
      return { eligible: true, health: numericalHealthView(parsed, { eligible: true, verdictHold: false }) } as ResultOverlayStanding;
    })();
    const ux = (node: string, basis: typeof L1 | typeof L2, value: number, unit: string) => row(`u:${node}:${basis.ref_id}`, "global_nodal_displacement_x", node, value, unit,
      { basis_ref: basis, metadata: { component: "nodal_displacement_x", coordinate_system: "global", location: "node", basis: "invented", sign_convention: "invented" } });
    const rows = ids.flatMap((id) => [ux(`node:${id}`, L1, 1, "mm"), ux(`node:${id}`, L2, 0.002, "m")]);
    render(<ResultsHeadline model={theModel} result={overlayResult(rows)} standing={twoCases} />);
    expect(screen.getByTestId("results-headline-displacement-reason").textContent).toContain("; and 1 more node,");
    const all = screen.getByTestId("results-headline-displacement-left-out-all");
    expect([...all.querySelectorAll("li")].map((item) => item.textContent)).toEqual(["ux at node N-A", "ux at node N-B", "ux at node N-C", "ux at node N-D"]);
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
