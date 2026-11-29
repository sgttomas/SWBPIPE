// DEL-05-01 REQ-014 through the desktop's forms (DEL-07-03): the reference system's hydrostatic test
// case RS-HYD (fixtures/reference_system, SPECIFICATION.md §8.3) set up from a model without its
// test mark, through the case editor's Hydrostatic test section and the Conditions control, each
// change checked by the real wasm operation engine and applied by the route Review/Apply uses; then
// the model checks, the solve's own judgement, read for the case. Invented reference-system data.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { Diagnostic, EditorOperationIntent, PreviewModel } from "../../types";
import { applyModelOperation } from "../../services/operationService";
import { computeModelHash } from "../../services/hashService";
import { loadWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { runModelChecks, type ModelCheckRun } from "../diagnostics/modelChecks";
import { ConditionUseControl } from "../condition-sets/ConditionUseControl";
import { HydrostaticTestControl, TestCaseNeeds } from "./HydrostaticTestControl";
import { caseNeeds } from "./hydrostaticTest";

const checks = vi.hoisted(() => ({ value: null as null | { modelCheckRun: ModelCheckRun | null; modelCheckBusy: boolean; handleRunModelChecks: () => Promise<void> } }));
vi.mock("../workspace/WorkspaceSessionContext", () => ({ useOptionalModelChecks: () => checks.value }));

const root = resolve(__dirname, "../../../../../");
const FIXTURE = JSON.parse(readFileSync(resolve(root, "fixtures/reference_system/reference_system.json"), "utf8")) as PreviewModel;
const HYD = "load:RS-HYD";

/** The reference system with RS-HYD as an ordinary case: no test mark and no condition use. */
function withoutTestMark(): PreviewModel {
  const model = structuredClone(FIXTURE);
  const hyd = model.load_cases.find((item) => item.id === HYD)!;
  delete hyd.test_condition;
  delete hyd.condition_use;
  return model;
}
async function apply(model: PreviewModel, intent: EditorOperationIntent): Promise<PreviewModel> {
  const outcome = await applyModelOperation(model, intent, await computeModelHash(model));
  expect(outcome.diagnostics.filter((item) => item.severity === "blocking")).toEqual([]);
  expect(outcome.validation.application_status).toBe("applied_to_session_model");
  return outcome.applied_model as PreviewModel;
}
async function queuedAt(list: EditorOperationIntent[], count: number): Promise<EditorOperationIntent> {
  await waitFor(() => expect(list).toHaveLength(count), { timeout: 20000 });
  return list[count - 1];
}
const caseOf = (model: PreviewModel, id: string) => model.load_cases.find((item) => item.id === id)!;

beforeAll(async () => {
  await loadWasmEngine();
});
afterEach(() => {
  cleanup();
  checks.value = null;
});

describe("setting up the reference system's hydrostatic test case through the forms", () => {
  it("marks RS-HYD, chooses its test contents, and arrives at the fixture's case, each step checked and applied by the engine", async () => {
    let model = withoutTestMark();
    const list: EditorOperationIntent[] = [];
    const props = () => ({ model, onQueueIntent: (intent: EditorOperationIntent) => list.push(intent) });

    // Before: Conditions says, for this ordinary case, why it takes nothing from the sets.
    const before = render(<ConditionUseControl {...props()} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-condition-use-refused-exact")).toHaveTextContent("takes nothing from the condition sets");
    expect(screen.queryByTestId("load-condition-use-contents")).toBeNull();
    before.unmount();

    // 1. Hydrostatic test: nothing is preselected; the person ticks the test and chooses the held supports.
    const test = render(<HydrostaticTestControl {...props()} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-hydrostatic-test-current")).toHaveTextContent("is not marked as a hydrostatic test case");
    const mark = screen.getByTestId("load-hydrostatic-test-mark") as HTMLInputElement;
    expect(mark.checked).toBe(false);
    expect(screen.getByTestId("load-hydrostatic-test-queue")).toBeDisabled();
    fireEvent.click(mark);
    expect(screen.getByTestId("load-hydrostatic-test-queue")).toBeDisabled();
    expect((screen.getByTestId("load-hydrostatic-test-held-springs_and_constant_effort") as HTMLInputElement).checked).toBe(false);
    expect((screen.getByTestId("load-hydrostatic-test-held-none") as HTMLInputElement).checked).toBe(false);
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-held-springs_and_constant_effort"));
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-queue"));
    const set = await queuedAt(list, 1);
    expect(set.target).toEqual({ object_type: "Load", ref: HYD });
    expect(set.change).toMatchObject({ change_kind: "set_load_case_test_condition", field_path: "test_condition", before: "not_present", unit: "none", dimension: "dimensionless" });
    expect(JSON.parse(set.change.after)).toEqual({ kind: "hydrostatic", held_supports: "springs_and_constant_effort" });
    // The engine's staged finding for the contents not yet chosen is shown in place, not as a refusal.
    expect(screen.getByTestId("load-hydrostatic-test-notice")).toHaveTextContent("queued for Review/Apply");
    model = await apply(model, set);
    expect(caseOf(model, HYD).test_condition).toEqual({ kind: "hydrostatic", held_supports: "springs_and_constant_effort" });
    test.unmount();

    // 2. Conditions: the test case is offered the contents of the conditions that state one, and nothing else.
    const conditions = render(<ConditionUseControl {...props()} loadCase={caseOf(model, HYD)} />);
    const select = screen.getByTestId("load-condition-use-contents") as HTMLSelectElement;
    expect([...select.options].map((option) => option.textContent)).toEqual(["not chosen", "RS-HYD-TEST: 1000 kg/m^3 (condition_set:RS-CS1)"]);
    expect(screen.queryByTestId("load-condition-use-temperature")).toBeNull();
    expect(screen.getByTestId("load-condition-use-refused-exact-members")).toHaveTextContent("Temperature, pressure, added weight and wind exposure");
    expect(screen.getByTestId("load-condition-use-queue")).toBeDisabled();
    fireEvent.change(select, { target: { value: "RS-HYD-TEST" } });
    fireEvent.click(screen.getByTestId("load-condition-use-queue"));
    const use = await queuedAt(list, 2);
    expect(use.change).toMatchObject({ change_kind: "set_load_case_condition_use", field_path: "condition_use", before: "not_present" });
    expect(JSON.parse(use.change.after)).toEqual({ contents_density: "RS-HYD-TEST" });
    model = await apply(model, use);
    conditions.unmount();

    // The case is the committed fixture's RS-HYD, member for member.
    expect(caseOf(model, HYD)).toEqual(caseOf(FIXTURE, HYD));

    // 3. The model checks, run on the set-up model, state nothing further for the test case.
    const run = await runModelChecks(model);
    expect(run.solve.kind).toBe("checked");
    const found = caseNeeds(run.findings.map((item) => item.diagnostic), HYD);
    expect(found.needs).toEqual([]);
    expect(found.other).toEqual([]);
    checks.value = { modelCheckRun: run, modelCheckBusy: false, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    expect(screen.getByTestId("load-hydrostatic-test-needs-none")).toHaveTextContent("The model checks report nothing further for this case.");
  }, 120000);

  it("lists what a marked test case still needs from the model checks' own findings, in words, with the code behind Details", async () => {
    // RS-HYD marked as a test, with neither its contents chosen nor its weight listed among its load sources.
    const model = withoutTestMark();
    const hyd = caseOf(model, HYD);
    hyd.test_condition = { kind: "hydrostatic", held_supports: "springs_and_constant_effort" };
    const run = await runModelChecks(model);
    expect(run.solve.kind).toBe("checked");
    checks.value = { modelCheckRun: run, modelCheckBusy: false, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    const need = screen.getByTestId("load-hydrostatic-test-need-LOAD_CASE_TEST_CONTENTS_UNSELECTED");
    expect(need).toHaveTextContent("The test contents are not chosen.");
    expect(need).toHaveTextContent("In Conditions, choose the condition whose contents density the test uses.");
    expect(need.querySelector("details")).toHaveTextContent("LOAD_CASE_TEST_CONTENTS_UNSELECTED");

    // With the contents chosen but the generated weight taken out of the case's load sources, each
    // unlisted load is one finding of the engine, said once for the case.
    const unlisted = structuredClone(model);
    const target = caseOf(unlisted, HYD);
    target.condition_use = { contents_density: "RS-HYD-TEST" };
    const state = target.analysis_state as { load_sources: Array<{ source_ref: string }> };
    const dropped = state.load_sources.filter((source) => source.source_ref.includes(":pipe:")).map((source) => source.source_ref);
    state.load_sources = state.load_sources.filter((source) => !dropped.includes(source.source_ref));
    const second = await runModelChecks(unlisted);
    const { needs } = caseNeeds(second.findings.map((item) => item.diagnostic), HYD);
    const group = needs.find((item) => item.key === "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID:unlisted");
    expect(group?.findings).toHaveLength(dropped.length);
    expect(group?.what).toContain("is not among its load sources");
    expect(group?.todo).toContain("Reference state");
  }, 120000);

  it("says, for a test case with no generated weight of its own, to start it from the self-weight plan", async () => {
    // RS-HYD as the fixture holds it, less its own generated weight and the load sources that list it:
    // a case made with New case is in this state, and the self-weight plan refuses its existing ID.
    const model = structuredClone(FIXTURE);
    const hyd = caseOf(model, HYD);
    const generated = (hyd.primitive_loads ?? []).map((load) => String(load.id)).filter((id) => id.startsWith("load:self-weight:"));
    expect(generated.length).toBeGreaterThan(0);
    hyd.primitive_loads = (hyd.primitive_loads ?? []).filter((load) => !generated.includes(String(load.id)));
    const state = hyd.analysis_state as { load_sources: Array<{ source_ref: string }> };
    state.load_sources = state.load_sources.filter((source) => !generated.includes(source.source_ref));
    const run = await runModelChecks(model);
    expect(run.solve.kind).toBe("checked");
    checks.value = { modelCheckRun: run, modelCheckBusy: false, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    const need = screen.getByTestId("load-hydrostatic-test-need-LOAD_CASE_TEST_SELF_WEIGHT_MISSING");
    expect(need).toHaveTextContent("The case has no generated weight of its own for the test contents to enter.");
    expect(need).toHaveTextContent("The self-weight plan cannot add weight to a case that already exists. Start the test case from Plan self-weight loads (Model stage, Self weight) under a new case ID");
    expect(need.querySelector("details")).toHaveTextContent("LOAD_CASE_TEST_SELF_WEIGHT_MISSING");
  }, 120000);

  it("asks the model checks to run when they have not run on the model as it stands", () => {
    const model = withoutTestMark();
    const run = vi.fn(async () => undefined);
    checks.value = { modelCheckRun: null, modelCheckBusy: false, handleRunModelChecks: run };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    expect(screen.getByTestId("load-hydrostatic-test-needs-pending")).toHaveTextContent("have not yet run on the model as it stands");
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-needs-run"));
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("offers no test on a document without a pressure contract, and says why", () => {
    const model = withoutTestMark();
    delete (model as { pressure_contract?: unknown }).pressure_contract;
    render(<HydrostaticTestControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-hydrostatic-test-pressure-free")).toHaveTextContent("solved only on a document set up for internal pressure");
    expect(screen.queryByTestId("load-hydrostatic-test-mark")).toBeNull();
    expect(screen.queryByTestId("load-hydrostatic-test-queue")).toBeNull();
  });

  it("clears a stored test through the engine when the person unticks it", async () => {
    let model = structuredClone(FIXTURE);
    // A test case's contents use is admitted only on a test case: clear it first, as the engine requires.
    delete caseOf(model, HYD).condition_use;
    const list: EditorOperationIntent[] = [];
    render(<HydrostaticTestControl model={model} onQueueIntent={(intent) => list.push(intent)} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-hydrostatic-test-current")).toHaveTextContent("is a hydrostatic test case. Supports held during the test: Springs and constant-effort supports held.");
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-mark"));
    expect(screen.getByTestId("load-hydrostatic-test-queue")).toHaveTextContent("Check and queue clearing the test");
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-queue"));
    const clear = await queuedAt(list, 1);
    expect(clear.change).toMatchObject({ change_kind: "clear_load_case_test_condition", after: "not_present" });
    model = await apply(model, clear);
    expect(caseOf(model, HYD).test_condition).toBeUndefined();
  }, 120000);
});

describe("caseNeeds", () => {
  const finding = (code: string, refs: string[], id = `diagnostic:load-case:x:test:${code}`): Diagnostic => ({ id, code, severity: "blocking", message: `${code} message`, affected_refs: refs });
  it("keeps only the case's findings, groups those of the test by kind and lists the rest as they are", () => {
    const { needs, other } = caseNeeds([
      finding("OPERATING_CONDITION_SET_MISSING", ["load:T", "pipe:A", "contents_density"]),
      finding("OPERATING_CONDITION_SET_MISSING", ["load:T", "pipe:B", "contents_density"]),
      finding("LOAD_CASE_TEST_HELD_SUPPORT_MOTION", ["load:T", "support:S1"]),
      finding("LOAD_STATE_ANALYSIS_STATE_REQUIRED", ["load:T"]),
      finding("LOAD_CASE_TEST_CONTENTS_UNSELECTED", ["load:OTHER"])
    ], "load:T");
    expect(needs.map((item) => item.key)).toEqual(["OPERATING_CONDITION_SET_MISSING", "LOAD_CASE_TEST_HELD_SUPPORT_MOTION"]);
    expect(needs[0].what).toBe("Pipes name no condition set (A, B); the test contents are taken from each pipe's condition set.");
    expect(needs[0].findings).toHaveLength(2);
    expect(needs[1].what).toContain("S1");
    expect(other.map((item) => item.code)).toEqual(["LOAD_STATE_ANALYSIS_STATE_REQUIRED"]);
  });
});
