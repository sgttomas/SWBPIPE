// PR 626 second-round review items E and H (DEL-07-05 REQ-006): what qualifies the listed numbers
// stays in view above the results tables wherever the panel lists rows, with or without a headline:
// a reopened historical run and the bundled reference (shown with no headline) included. It is the
// solver's hanger-preload warning and the one published limitation that names particular cases
// (pressure elongation included only in the operating load cases the model settings name), with each
// load case's own statement of it.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import savedModel from "../../../../../fixtures/model_operations/precision_connected_ui_model.json";
import savedResult from "../../../../../fixtures/results/preview_physics_connected_sparse.json";
// DEL-04-11 REQ-014: the solve now applies a variable spring hanger's cold load, so the current demo carries no
// preload warning; the stored copy of the demo result solved before the law still does, and a stored result is
// read as recorded.
import demoJson from "../../../../../fixtures/persistence/recorded_pre_rt_a4_pf/preview_physics_2/invented_demo_result_preview_physics_1_sparse.json";
// The model that result was solved on, committed beside it (main's demo model at 6c3cb46d3, verbatim).
import recordedDemoModel from "../../../../../fixtures/persistence/recorded_pre_rt_a4_pf/preview_physics_2/invented_demo_model.json";
import { buildAnalysisRunV03 } from "../../services/analysisRunCompatibility";
import { computeModelHash, computeProjectEnvelopeHash } from "../../services/hashService";
import { buildCurrentSessionInputManifest } from "../../services/inputManifestService";
import { loadBundledMechanicsReference } from "../../services/previewService";
import { overlayModel, overlayResult, row } from "../../test-support/resultOverlayFixtures";
import type { LocalProjectEnvelope, MechanicsResult, PreviewModel } from "../../types";
import { HANGER_LOAD_NOT_APPLIED_AS_PRELOAD } from "./hangerPreload";
import { buildBundledReferenceContext, buildHistoricalRunContext, HistoricalRunPanel } from "./HistoricalRunContext";
import { numericalHealthView, parseNumericalHealth, type ResultOverlayStanding } from "./numericalHealth";
import { PRESSURE_ELONGATION_CASES_STATEMENT_START, pressureElongationByCase } from "./ResultQualifications";
import { ResultsHeadline } from "./ResultsHeadline";
import { ResultsPanel } from "./ResultsPanel";

afterEach(cleanup);

const RECORDED_PAIR = "fixtures/persistence/recorded_pre_rt_a4_pf/preview_physics_2";

/** In view: present and inside no closed disclosure. */
function inView(element: HTMLElement) {
  const details = element.closest("details");
  return details === null || details.open;
}

/** A saved project holding `model` and its stored `result`, as the desktop writes one. */
async function savedProject(model: PreviewModel, mechanics_result: MechanicsResult): Promise<LocalProjectEnvelope> {
  const payload = { model, mechanics_result, analysis_run: null, model_hash: await computeModelHash(model), editor_intents: [], proposal: null, selected_review_target: null };
  return { ...payload, project_envelope_hash: await computeProjectEnvelopeHash(payload as never) } as unknown as LocalProjectEnvelope;
}

describe("the recorded pre-law demo pair", () => {
  it("is the pair main's generation record at 6c3cb46d3 states: that model's bytes in, that result's bytes out", () => {
    // `git show 6c3cb46d3:fixtures/product_preview/demo_fixture_generation.json`: input_model.sha256, and
    // outputs[sparse_interactive].sha256. The result records no model hash of its own (only model_ref).
    const sha256 = (path: string) => createHash("sha256").update(readFileSync(resolve(__dirname, "../../../../..", path))).digest("hex");
    expect(sha256(`${RECORDED_PAIR}/invented_demo_model.json`)).toBe("2fd18681f688e60b03102eb65112d147871d3a59431685800d2bfa3baca7b672");
    expect(sha256(`${RECORDED_PAIR}/invented_demo_result_preview_physics_1_sparse.json`)).toBe("4de2fede1b560bcb51f88fb5145f3b54a402b3092d0d6f4ba92aa7d0a76bb1dc");
    expect((demoJson as unknown as MechanicsResult).model_ref).toBe((recordedDemoModel as unknown as { project: { id: string } }).project.id);
  });
});

describe("the hanger preload warning where the panel shows no headline", () => {
  it("is in view on a stored result solved before the preload law, which carries three such warnings", async () => {
    const result = structuredClone(demoJson) as unknown as MechanicsResult;
    // The stored result with the model it was recorded with.
    const model = structuredClone(recordedDemoModel) as unknown as PreviewModel;
    expect(result.diagnostics.filter((item) => item.code === HANGER_LOAD_NOT_APPLIED_AS_PRELOAD).map((item) => item.affected_refs))
      .toEqual([["support:SH-140", "hanger.installed_load"], ["support:SH-140", "hanger.cold_load"], ["support:SH-140", "hanger.hot_load"]]);
    const context = (await buildHistoricalRunContext(await savedProject(model, result)))!;
    render(<HistoricalRunPanel context={context} />);
    expect(screen.queryByTestId("results-headline")).toBeNull();
    const warning = screen.getByTestId("results-hanger-preload");
    expect(inView(warning)).toBe(true);
    // The panel states the three warnings as one sentence naming each load.
    expect(warning.textContent).toBe("Spring hanger loads are not applied as preload: support:SH-140 (installed, cold and hot load); results treat each hanger as a linear spring from zero load.");
    expect(screen.getByTestId("numerical-result-standing").textContent).not.toContain("preload");
  });

  it("is not shown on the current bundled reference, whose solve applies the cold load", async () => {
    const reference = await loadBundledMechanicsReference();
    expect(reference.source.diagnostics.filter((item) => item.code === HANGER_LOAD_NOT_APPLIED_AS_PRELOAD)).toHaveLength(0);
    const { container } = render(<HistoricalRunPanel context={buildBundledReferenceContext(reference)} />);
    expect(screen.queryByTestId("results-hanger-preload")).toBeNull();
    expect(container.textContent).not.toContain("not applied as preload");
  });

  it("is in view on a reopened historical run", async () => {
    const model = structuredClone(savedModel) as unknown as PreviewModel;
    const mechanics_result = structuredClone(savedResult) as unknown as MechanicsResult;
    // The demo result's own cold-load warning, as the solver writes it, added to the saved run.
    const coldLoad = (demoJson as unknown as MechanicsResult).diagnostics.find((item) => item.code === HANGER_LOAD_NOT_APPLIED_AS_PRELOAD && item.affected_refs?.[1] === "hanger.cold_load")!;
    mechanics_result.diagnostics = [...mechanics_result.diagnostics, structuredClone(coldLoad)];
    const inputManifest = await buildCurrentSessionInputManifest({ model, solver: { solver_name: mechanics_result.producer!.component_name, solver_version: mechanics_result.producer!.component_version, solver_build_ref: "synthetic@1", solver_mode: "sparse_interactive", settings: {} }, active_rule_packs: [], external_assets: [] });
    const analysis_run = await buildAnalysisRunV03(mechanics_result, inputManifest);
    const payload = { model, mechanics_result, analysis_run, model_hash: await computeModelHash(model), editor_intents: [], proposal: null, selected_review_target: null };
    const saved = { ...payload, project_envelope_hash: await computeProjectEnvelopeHash(payload) } as unknown as LocalProjectEnvelope;
    const context = (await buildHistoricalRunContext(saved))!;
    render(<HistoricalRunPanel context={context} />);
    const warning = screen.getByTestId("results-hanger-preload");
    expect(inView(warning)).toBe(true);
    expect(warning.textContent).toBe("Spring hanger loads are not applied as preload: support:SH-140 (cold load); results treat each hanger as a linear spring from zero load.");
  });
});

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
      cases: ["load:L-1", "load:L-2"].map((caseId) => ({ case_id: caseId, state: "checks_passed", code: null, integrity_diagnostic_id: null, rcond: null, digits: null, conditioning_sensitive: false, causes: [] })) });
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
