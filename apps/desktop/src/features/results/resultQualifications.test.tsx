// PR 626 second-round review items E and H (DEL-07-05 REQ-006): what qualifies the listed numbers
// stays in view above the results tables wherever the panel lists rows, with or without a headline:
// a reopened historical run and the bundled reference (shown with no headline) included. It is the
// solver's hanger-preload warning and the one published limitation that names particular cases
// (pressure elongation included only in the operating load cases the model settings name), with each
// load case's own statement of it.
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { overlayModel, overlayResult, row } from "../../test-support/resultOverlayFixtures";
import type { MechanicsResult } from "../../types";
import { numericalHealthView, parseNumericalHealth, type ResultOverlayStanding } from "./numericalHealth";
import { PRESSURE_ELONGATION_CASES_STATEMENT_START, pressureElongationByCase } from "./ResultQualifications";
import { ResultsHeadline } from "./ResultsHeadline";
import { ResultsPanel } from "./ResultsPanel";

afterEach(cleanup);

/** In view: present and inside no closed disclosure. */
function inView(element: HTMLElement) {
  const details = element.closest("details");
  return details === null || details.open;
}

const INCLUDED = "Pressure elongation is included only in the operating load cases the model settings name, as the closed-end free strain (1 − 2ν)·p·A_i/(E·A_s), with A_i on the pressure bore and A_s the nominal section area; it is not a thin-wall mean-diameter form.";
const NOT_INCLUDED = "Pressure elongation is not included in any load case: the closed-end free pressure strain is omitted; pressure thrust at unbalanced locations is applied.";
const L1 = { ref_type: "load_case", ref_id: "load:L-1" } as const;
const L2 = { ref_type: "load_case", ref_id: "load:L-2" } as const;
const pressure = [
  { load_case_id: "load:L-2", pressure_elongation: "not_included" },
  { load_case_id: "load:L-1", pressure_elongation: "included" },
  { load_case_id: "load:L-1", pressure_elongation: "included" }
];
const ux = (node: string, basis: typeof L1 | typeof L2, value: number) => row(`u:${node}:${basis.ref_id}`, "global_nodal_displacement_x", node, value, "mm",
  { basis_ref: basis, metadata: { component: "nodal_displacement_x", coordinate_system: "global", location: "node", basis: "invented", sign_convention: "invented" } });
function withStatement(limitation: string): MechanicsResult {
  const base = overlayResult([ux("node:A", L1, 7), ux("node:A", L2, 3)]);
  return { ...base, formulation_basis: { profile_id: "invented", limitations: ["An invented general limitation.", limitation] }, contract_evidence: { pressure } } as unknown as MechanicsResult;
}
const BY_CASE = "By case: load:L-2, Pressure elongation not included; load:L-1, Pressure elongation included.";

describe("the published limitation that names particular cases", () => {
  it("is the producer's included statement, word for word, with each load case's own statement", () => {
    expect(INCLUDED.startsWith(PRESSURE_ELONGATION_CASES_STATEMENT_START)).toBe(true);
    expect(pressureElongationByCase({ pressure })).toEqual([{ caseId: "load:L-2", label: "Pressure elongation not included" }, { caseId: "load:L-1", label: "Pressure elongation included" }]);
  });

  it("is in view above the tables, with All cases chosen and no headline", () => {
    render(<ResultsPanel result={withStatement(INCLUDED)} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}} />);
    const statement = screen.getByTestId("results-case-statement");
    expect(inView(statement)).toBe(true);
    expect(statement.textContent).toBe(`${INCLUDED} ${BY_CASE}`);
  });

  it("is in view with a headline too, once, and the headline names its own case's statement beside its value", () => {
    const result = withStatement(INCLUDED);
    const parsed = parseNumericalHealth({ route: "generic", verdict_only: false, combinations: [],
      cases: ["load:L-1", "load:L-2"].map((caseId) => ({ case_id: caseId, state: "checks_passed", code: null, integrity_diagnostic_id: null, rcond: null, conditioning_sensitive: false, causes: [], record_eligible: true })) });
    const standing: ResultOverlayStanding = { eligible: true, health: numericalHealthView(parsed, { eligible: true, verdictHold: false }) };
    render(<ResultsPanel result={result} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}}
      headline={<ResultsHeadline model={overlayModel()} result={result} standing={standing} />} />);
    expect(screen.getByTestId("results-headline-displacement-case").textContent).toContain("load:L-1");
    expect(screen.getByTestId("results-headline-displacement-elongation").textContent).toBe(" (Pressure elongation included)");
    expect(screen.getAllByTestId("results-case-statement")).toHaveLength(1);
    expect(inView(screen.getByTestId("results-case-statement"))).toBe(true);
  });

  it("is not shown apart where the statement holds for every case alike", () => {
    render(<ResultsPanel result={withStatement(NOT_INCLUDED)} knowledge={null} analysisRun={null} selectedResultId={null} onSelectResult={() => {}} />);
    expect(screen.queryByTestId("results-case-statement")).toBeNull();
  });
});
