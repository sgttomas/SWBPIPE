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
import * as hydrostaticTest from "./hydrostaticTest";
import { caseNeeds, contentsConditionKeys, contentsOptionText, replacementText } from "./hydrostaticTest";
import { corpusBase } from "../../test-support/conditionSetCorpus";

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
    // The engine is asked first whether it admits the use; the action is enabled once it does.
    await waitFor(() => expect(screen.getByTestId("load-condition-use-queue")).toBeEnabled(), { timeout: 20000 });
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
    const found = caseNeeds(run.findings.map((item) => item.diagnostic), HYD, model);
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
    const { needs } = caseNeeds(second.findings.map((item) => item.diagnostic), HYD, unlisted);
    const group = needs.find((item) => item.key === "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID:unlisted");
    expect(group?.findings).toHaveLength(dropped.length);
    expect(group?.what).toContain("are not among its load sources");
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
    expect(need).toHaveTextContent("The case has no generated weight of its own for the test contents, condition RS-HYD-TEST, to enter.");
    expect(need).toHaveTextContent("The self-weight plan cannot add weight to a case that already exists, so the test case's own weight comes from a new case started in Plan self-weight loads (Model stage, Self weight) under a new case ID.");
    expect(need).toHaveTextContent("its 5 pressure regions (");
    expect(need).toHaveTextContent("which Pressure on the new case can copy from load:RS-HYD");
    expect(need).toHaveTextContent("load:RS-HYD is named by the pressure-elongation setting: change each to name the new case first; the engine refuses the deletion while any names it.");
    expect(need).toHaveTextContent("Deleting load:RS-HYD removes everything it holds.");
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
      finding("OPERATING_CONDITION_SET_MISSING", [HYD, "pipe:RS-P010", "contents_density"]),
      finding("OPERATING_CONDITION_SET_MISSING", [HYD, "pipe:RS-P020", "contents_density"]),
      finding("LOAD_CASE_TEST_HELD_SUPPORT_MOTION", [HYD, "support:RS-VS1"]),
      finding("LOAD_STATE_ANALYSIS_STATE_REQUIRED", [HYD]),
      finding("LOAD_CASE_TEST_CONTENTS_UNSELECTED", ["load:RS-SUS"])
    ], HYD, FIXTURE);
    expect(needs.map((item) => item.key)).toEqual(["OPERATING_CONDITION_SET_MISSING:contents_density", "LOAD_CASE_TEST_HELD_SUPPORT_MOTION:diagnostic:load-case:x:test:LOAD_CASE_TEST_HELD_SUPPORT_MOTION"]);
    expect(needs[0].what).toBe("Pipes pipe:RS-P010, pipe:RS-P020 name no condition set; the case takes its test contents from each pipe's own condition set.");
    expect(needs[0].findings).toHaveLength(2);
    expect(needs[1].what).toBe("A movement is prescribed at held support support:RS-VS1; a held support stays at zero displacement.");
    expect(other.map((item) => item.code)).toEqual(["LOAD_STATE_ANALYSIS_STATE_REQUIRED"]);
  });
});

// Item 1 of the first review of pull request 639: the applied test contents are said to be refused
// and unused. The admitted selection is the control's own entry, and the preview's empty cases list
// on the exact route is not read as "uses no conditions".
describe("the Conditions control after the test contents are applied", () => {
  it("shows the chosen contents as chosen, never as retained or refused, and says what the preview does not return", async () => {
    const model = structuredClone(FIXTURE);
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-condition-use-current")).toHaveTextContent("Stored use: contents_density RS-HYD-TEST.");
    expect((screen.getByTestId("load-condition-use-contents") as HTMLSelectElement).value).toBe("RS-HYD-TEST");
    expect(screen.queryByTestId("load-condition-use-retained")).toBeNull();
    await waitFor(() => expect(screen.getByTestId("condition-resolution-preview-test-contents")).toBeInTheDocument(), { timeout: 20000 });
    expect(screen.getByTestId("condition-resolution-preview-test-contents")).toHaveTextContent("does not return a hydrostatic test case's contents");
    expect(screen.queryByTestId("condition-resolution-preview-none")).toBeNull();
    expect(screen.getByTestId("load-condition-use")).not.toHaveTextContent("uses no conditions");
    expect(screen.getByTestId("load-condition-use")).not.toHaveTextContent("refuses it by name");
  }, 120000);

  it("still says a contents use is retained where the case is not a test case, with the engine's own judgement of it", async () => {
    const model = structuredClone(FIXTURE);
    delete caseOf(model, HYD).test_condition;
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-condition-use-retained")).toHaveTextContent('contents_density: "RS-HYD-TEST"');
    expect(screen.getByTestId("load-condition-use-retained")).not.toHaveTextContent("choose the test contents again");
    await waitFor(() => expect(screen.getByTestId("load-condition-use-retained-judgement")).toHaveTextContent("The engine's judgement of the stored use: LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED"), { timeout: 20000 });
  }, 120000);
});

// Item 2: an option states each set's own density, never one density for several sets.
describe("the test contents' options", () => {
  const twoSets = (first: number, second: number, unusedFirst = false): PreviewModel => {
    const model = structuredClone(FIXTURE);
    const original = model.condition_sets![0];
    const other = { ...structuredClone(original), id: "condition_set:RS-CS2", label: "second set" };
    other.conditions![0].contents_density = { value: second, unit: "kg/m^3" };
    original.conditions![0].contents_density = { value: first, unit: "kg/m^3" };
    model.pipe_segments.forEach((pipe, index) => { if (index % 2 === 1) pipe.condition_set_ref = other.id; });
    if (unusedFirst) {
      const unused = { ...structuredClone(original), id: "condition_set:RS-UNUSED", label: "unused set" };
      unused.conditions![0].contents_density = { value: 900, unit: "kg/m^3" };
      model.condition_sets = [unused, original, other];
    } else model.condition_sets = [original, other];
    return model;
  };
  const optionsOf = (model: PreviewModel) => {
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    const texts = [...(screen.getByTestId("load-condition-use-contents") as HTMLSelectElement).options].map((option) => option.textContent);
    cleanup();
    return texts;
  };
  it("says the densities differ by set, each with its own, in both orders", () => {
    expect(optionsOf(twoSets(1000, 1015))).toEqual(["not chosen", "RS-HYD-TEST: differs by condition set, each pipe takes its own set's: 1000 kg/m^3 in condition_set:RS-CS1; 1015 kg/m^3 in condition_set:RS-CS2"]);
    expect(optionsOf(twoSets(1015, 1000))).toEqual(["not chosen", "RS-HYD-TEST: differs by condition set, each pipe takes its own set's: 1015 kg/m^3 in condition_set:RS-CS1; 1000 kg/m^3 in condition_set:RS-CS2"]);
  });
  it("states one density only where every set states it, and names a set no pipe names", () => {
    expect(optionsOf(twoSets(1000, 1000))).toEqual(["not chosen", "RS-HYD-TEST: 1000 kg/m^3 in each of condition_set:RS-CS1, condition_set:RS-CS2"]);
    expect(optionsOf(twoSets(1000, 1000, true))).toEqual(["not chosen", "RS-HYD-TEST: differs by condition set, each pipe takes its own set's: 900 kg/m^3 in condition_set:RS-UNUSED (named by no pipe); 1000 kg/m^3 in condition_set:RS-CS1; 1000 kg/m^3 in condition_set:RS-CS2"]);
    const single = structuredClone(FIXTURE);
    const unused = { ...structuredClone(single.condition_sets![0]), id: "condition_set:RS-UNUSED" };
    unused.conditions![0].contents_density = { value: 900, unit: "kg/m^3" };
    single.condition_sets = [unused, single.condition_sets![0]];
    expect(contentsOptionText(contentsConditionKeys(single)[0])).toBe("RS-HYD-TEST: differs by condition set, each pipe takes its own set's: 900 kg/m^3 in condition_set:RS-UNUSED (named by no pipe); 1000 kg/m^3 in condition_set:RS-CS1");
  });
});

// Item 4: "nothing further" only for a report that lists every finding it has.
describe("what the test case still needs, from a bounded report", () => {
  const run = (model: PreviewModel, notShown: { solve: number; slots: number; library: number }, blocking: number): ModelCheckRun => ({
    model, solve: { kind: "checked" }, findings: [], notShown, notShownBlocking: blocking,
    notShownBlockingByGroup: { solve: blocking, slots: 0, library: 0 }
  });
  it("says no listed finding names the case, and how many were not listed, where the report omitted any", () => {
    const model = structuredClone(FIXTURE);
    checks.value = { modelCheckRun: run(model, { solve: 1, slots: 0, library: 0 }, 1), modelCheckBusy: false, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    expect(screen.queryByTestId("load-hydrostatic-test-needs-none")).toBeNull();
    expect(screen.getByTestId("load-hydrostatic-test-needs-none-listed")).toHaveTextContent("No finding the model checks listed names this case.");
    expect(screen.getByTestId("load-hydrostatic-test-needs-not-shown")).toHaveTextContent("The report did not list 1 finding (1 of them blocking), past its bound, so whether it names this case is not known.");
    expect(screen.getByTestId("load-hydrostatic-test-needs-scope")).toHaveTextContent("the model-data slot checks and the library references");
  });
  it("says nothing further only where nothing was omitted", () => {
    const model = structuredClone(FIXTURE);
    checks.value = { modelCheckRun: run(model, { solve: 0, slots: 0, library: 0 }, 0), modelCheckBusy: false, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    expect(screen.getByTestId("load-hydrostatic-test-needs-none")).toHaveTextContent("The model checks report nothing further for this case.");
    expect(screen.queryByTestId("load-hydrostatic-test-needs-not-shown")).toBeNull();
  });
});

// Item 5: the pressure-free recovery action is available and sends the clear.
describe("a stored test on a document without a pressure contract", () => {
  it("offers clearing the test, and the engine checks and queues the clear", async () => {
    let model = corpusBase("s3a_01");
    expect(model.pressure_contract).toBeUndefined();
    const target = model.load_cases[0];
    target.test_condition = { kind: "hydrostatic", held_supports: "none" };
    const list: EditorOperationIntent[] = [];
    render(<HydrostaticTestControl model={model} onQueueIntent={(intent) => list.push(intent)} loadCase={target} />);
    expect(screen.getByTestId("load-hydrostatic-test-pressure-free")).toHaveTextContent("Clear the test from this case; clearing removes the test mark only.");
    const button = screen.getByTestId("load-hydrostatic-test-queue");
    expect(button).toBeEnabled();
    expect(button).toHaveTextContent("Check and queue clearing the test");
    fireEvent.click(button);
    const clear = await queuedAt(list, 1);
    expect(clear.change).toMatchObject({ change_kind: "clear_load_case_test_condition", after: "not_present" });
    model = await apply(model, clear);
    expect(model.load_cases[0].test_condition).toBeUndefined();
  }, 120000);
});

// Item 6: an engine outcome is shown only while the model it judged is the stored model.
describe("an engine refusal after the model changes", () => {
  it("is dropped when the model changes, though the case's test condition did not", async () => {
    const model = structuredClone(FIXTURE);
    const view = render(<HydrostaticTestControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-mark"));
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-queue"));
    await waitFor(() => expect(screen.getByTestId("load-hydrostatic-test-error")).toBeInTheDocument(), { timeout: 20000 });
    expect(screen.getByTestId("load-hydrostatic-test-diagnostics")).toHaveTextContent("LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED");
    // Undo of the contents: a new model whose RS-HYD has the same test condition and no use.
    const undone = structuredClone(model);
    delete caseOf(undone, HYD).condition_use;
    view.rerender(<HydrostaticTestControl model={undone} onQueueIntent={() => undefined} loadCase={caseOf(undone, HYD)} />);
    await waitFor(() => expect(screen.queryByTestId("load-hydrostatic-test-error")).toBeNull());
    expect(screen.queryByTestId("load-hydrostatic-test-diagnostics")).toBeNull();
  }, 120000);
});


// Item 7 of the first review: a finding's words name what the engine's diagnostic names, in its roles.
describe("the held-support findings' words", () => {
  const finding = (code: string, refs: string[], id: string): Diagnostic => ({ id, code, severity: "blocking", message: `${code} message`, affected_refs: refs });
  const withExtraSupports = () => {
    const model = structuredClone(FIXTURE);
    const spring = model.supports.find((item) => item.id === "support:RS-VS1")!;
    model.supports.push({ ...structuredClone(spring), id: "support:review-extra-spring" }, { ...structuredClone(spring), id: "support:other" });
    return model;
  };
  it("names the duplicate held supports as supports and the node as the node, one line per node", () => {
    const { needs } = caseNeeds([
      finding("LOAD_CASE_TEST_HELD_SUPPORT_DUPLICATE", [HYD, "support:RS-VS1", "support:review-extra-spring", "node:RS-080"], "diagnostic:load-case:load-RS-HYD:test:duplicate:a"),
      finding("LOAD_CASE_TEST_HELD_SUPPORT_DUPLICATE", [HYD, "support:RS-VS2", "support:other", "node:RS-150"], "diagnostic:load-case:load-RS-HYD:test:duplicate:b")
    ], HYD, withExtraSupports());
    expect(needs.map((need) => need.what)).toEqual([
      "Held supports support:RS-VS1, support:review-extra-spring act on one degree of freedom at node node:RS-080, so the split of the reaction between them is not determined.",
      "Held supports support:RS-VS2, support:other act on one degree of freedom at node node:RS-150, so the split of the reaction between them is not determined."
    ]);
  });
  it("names the restraining support and the condition set and key in their roles", () => {
    const model = structuredClone(FIXTURE);
    model.combinations = [...(model.combinations ?? []), { id: "combination:C1", label: "invented", basis: "mechanics", terms: [{ load_case: HYD, factor: 1 }], provenance: "invented review input" } as never];
    const { needs } = caseNeeds([
      finding("LOAD_CASE_TEST_HELD_SUPPORT_RESTRAINED", [HYD, "support:RS-VS1", "support:RS-G2"], "diagnostic:load-case:load-RS-HYD:test:restrained:x"),
      finding("OPERATING_CONDITION_KEY_MISSING", [HYD, "pipe:RS-P010", "condition_set:RS-CS1", "RS-HYD-TEST", "contents_density"], "k1"),
      finding("OPERATING_CONDITION_KEY_MISSING", [HYD, "pipe:RS-P020", "condition_set:RS-CS1", "RS-HYD-TEST", "contents_density"], "k2"),
      finding("COMBINATION_HYDROSTATIC_TEST_WITHHELD", ["combination:C1", HYD], "c1")
    ], HYD, model);
    expect(needs.map((need) => need.what)).toEqual([
      "Held support support:RS-VS1 acts on a degree of freedom that support support:RS-G2 already restrains.",
      "Condition set condition_set:RS-CS1 has no condition RS-HYD-TEST, which pipes pipe:RS-P010, pipe:RS-P020 take their test contents from.",
      "Combination combination:C1 has this test case among its operands and is withheld; a combination that includes a test case is not defined."
    ]);
  });
  it("lists a code it does not read with the engine's own message, never as advice", () => {
    const { needs, other } = caseNeeds([finding("LOAD_CASE_TEST_FUTURE", [HYD, "support:RS-VS1"], "f")], HYD, FIXTURE);
    expect(needs).toEqual([]);
    expect(other.map((item) => item.message)).toEqual(["LOAD_CASE_TEST_FUTURE message"]);
  });
});

// Item 11 of the first review: the guidance for a test case with no generated weight of its own says what the
// case holds that a new case needs, where each is entered again, and what deleting the case removes.
describe("the guidance for a test case with no weight of its own", () => {
  it("names the case's other load, its pressure regions, its analysis state and the combination that names it", async () => {
    const model = structuredClone(FIXTURE);
    const hyd = caseOf(model, HYD);
    const generated = (hyd.primitive_loads ?? []).map((load) => String(load.id)).filter((id) => id.startsWith("load:self-weight:"));
    const nodal = { id: "load:RS-HYD-NODAL", category: "concentrated_force", target: { type: "node", node: "node:RS-080" }, direction: "global_z", magnitude: { value: -350, unit: "N" }, dimension: "force", provenance: "invented review input" };
    hyd.primitive_loads = [...(hyd.primitive_loads ?? []).filter((load) => !generated.includes(String(load.id))), nodal];
    const state = hyd.analysis_state as { load_sources: Array<{ source_ref: string; factor: number }> };
    state.load_sources = [...state.load_sources.filter((source) => !generated.includes(source.source_ref)), { source_ref: nodal.id, factor: 1 }];
    model.combinations = [...(model.combinations ?? []), { id: "combination:RS-HYD-PLUS", label: "invented", basis: "mechanics", terms: [{ load_case: HYD, factor: 1 }], provenance: "invented review input" } as never];
    const words = replacementText(model, HYD);
    expect(words).toContain("its 1 load load:RS-HYD-NODAL, each entered again on the new case with Add load, since no command copies loads between cases");
    expect(words).toContain("which Pressure on the new case can copy from load:RS-HYD");
    expect(words).toContain("its analysis state with 1 load source, which Reference state on the new case can copy from load:RS-HYD: the copy keeps only the load sources that name loads the new case holds");
    expect(words).toContain("its test contents, condition RS-HYD-TEST, entered again in Conditions");
    expect(words).toContain("its test mark, springs and constant-effort supports held, set again in Hydrostatic test");
    expect(words).toContain("load:RS-HYD is named by combination combination:RS-HYD-PLUS and the pressure-elongation setting: change each to name the new case first");
    expect(words).toMatch(/Deleting load:RS-HYD removes everything it holds\.$/);
    const run = await runModelChecks(model);
    checks.value = { modelCheckRun: run, modelCheckBusy: false, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    const need = screen.getByTestId("load-hydrostatic-test-need-LOAD_CASE_TEST_SELF_WEIGHT_MISSING");
    expect(need).toHaveTextContent("load:RS-HYD-NODAL");
    expect(need).not.toHaveTextContent("then delete this case");
  }, 120000);

  it("tells no one to delete a case without saying what the deletion removes", () => {
    const model = structuredClone(FIXTURE);
    for (const id of model.load_cases.map((item) => item.id)) expect(replacementText(model, id)).toMatch(/removes everything it holds\.$/);
  });
});

// Second review, item 1: "Retained as authored" is every stored member the control in its present mode does
// not edit; the engine's own judgement of the stored use is shown beside it, with the engine's code.
describe("retained members on a document with a pressure contract", () => {
  it("lists every member a test case's control does not edit, gives the engine's judgement, and holds the queue", async () => {
    const model = structuredClone(FIXTURE);
    caseOf(model, HYD).condition_use = { temperature: "T1", contents_density: "RS-HYD-TEST" };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    const retained = screen.getByTestId("load-condition-use-retained");
    expect(retained).toHaveTextContent('temperature: "T1"');
    expect(retained).not.toHaveTextContent("contents_density");
    expect(retained).toHaveTextContent("Check and queue clear removes the whole use, every member of it; then choose the test contents again");
    await waitFor(() => expect(screen.getByTestId("load-condition-use-retained-judgement")).toHaveTextContent("LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED"), { timeout: 20000 });
    expect(screen.getByTestId("load-condition-use-clear")).toBeEnabled();
    cleanup();
    // With only the retained member stored, choosing the contents asks the engine, which refuses the use that keeps it.
    caseOf(model, HYD).condition_use = { temperature: "T1" };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    fireEvent.change(screen.getByTestId("load-condition-use-contents"), { target: { value: "RS-HYD-TEST" } });
    await waitFor(() => expect(screen.getByTestId("load-condition-use-queue-reason")).toHaveTextContent("The operation engine refuses what this would queue: LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED"), { timeout: 20000 });
    expect(screen.getByTestId("load-condition-use-queue-reason")).toHaveTextContent("The use keeps temperature, which this form does not edit");
    expect(screen.getByTestId("load-condition-use-queue")).toBeDisabled();
    expect(screen.getByTestId("load-condition-use-queue")).toHaveAttribute("aria-describedby", screen.getByTestId("load-condition-use-queue-reason").id);
  }, 120000);
  it("lists every member of an ordinary case's use, since the control edits none there", () => {
    const model = structuredClone(FIXTURE);
    const sus = model.load_cases.find((item) => item.id === "load:RS-SUS")!;
    sus.condition_use = { temperature: "T1", added_weight: true, wind_exposure: true };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={sus} />);
    const retained = screen.getByTestId("load-condition-use-retained");
    for (const member of ['temperature: "T1"', "added_weight: true", "wind_exposure: true"]) expect(retained).toHaveTextContent(member);
    expect(retained).not.toHaveTextContent("choose the test contents again");
  });
});

// Second review, item 4, and the second round's preview rule: "Not resolved" is said with what is refused.
describe("the preview of conditions the engine refuses", () => {
  it("does not say what the preview does not return after the engine refused the conditions", async () => {
    const model = structuredClone(FIXTURE);
    caseOf(model, HYD).condition_use = { temperature: "T1", contents_density: "RS-HYD-TEST" };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    await waitFor(() => expect(screen.getByTestId("condition-resolution-preview-status")).toHaveTextContent("Not resolved: the engine refuses the conditions below."), { timeout: 20000 });
    expect(screen.getByTestId("condition-resolution-preview-findings")).toHaveTextContent("LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED");
    expect(screen.queryByTestId("condition-resolution-preview-test-contents")).toBeNull();
  }, 120000);
  it("names the other cases where the refusal is theirs, and says nothing is refused of this case", async () => {
    // Two test cases: RS-HYD complete, RS-SUS marked without contents (reviewer D's witness).
    const model = structuredClone(FIXTURE);
    const sus = model.load_cases.find((item) => item.id === "load:RS-SUS")!;
    sus.test_condition = { kind: "hydrostatic", held_supports: "none" };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    await waitFor(() => expect(screen.getByTestId("condition-resolution-preview-status")).toHaveTextContent("Not resolved: the engine refuses conditions of case load:RS-SUS; it refuses nothing of this case."), { timeout: 20000 });
    expect(screen.queryByTestId("condition-resolution-preview-findings")).toBeNull();
  }, 120000);
});

// Second review, item 6: each sentence agrees with how many it names.
describe("the findings' words, one or several", () => {
  const finding = (code: string, refs: string[], id: string): Diagnostic => ({ id, code, severity: "blocking", message: `${code} message`, affected_refs: refs });
  it("says one pipe, one combination and one load in the singular", () => {
    const model = structuredClone(FIXTURE);
    model.combinations = [...(model.combinations ?? []), { id: "combination:C1", label: "invented", basis: "mechanics", terms: [{ load_case: HYD, factor: 1 }], provenance: "invented review input" } as never];
    const own = String(caseOf(model, HYD).primitive_loads![0].id);
    const { needs } = caseNeeds([
      finding("OPERATING_CONDITION_SET_MISSING", [HYD, "pipe:RS-P010", "contents_density"], "s1"),
      finding("OPERATING_CONDITION_KEY_MISSING", [HYD, "pipe:RS-P020", "condition_set:RS-CS1", "RS-HYD-TEST", "contents_density"], "k1"),
      finding("COMBINATION_HYDROSTATIC_TEST_WITHHELD", ["combination:C1", HYD], "c1"),
      finding("LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID", [HYD, own], "diagnostic:load-case:load-RS-HYD:test:contents-unlisted:x")
    ], HYD, model);
    expect(needs.map((need) => need.what)).toEqual([
      "Pipe pipe:RS-P010 names no condition set; the case takes its test contents from each pipe's own condition set.",
      "Condition set condition_set:RS-CS1 has no condition RS-HYD-TEST, which pipe pipe:RS-P020 takes its test contents from.",
      "Combination combination:C1 has this test case among its operands and is withheld; a combination that includes a test case is not defined.",
      `The case's generated weight load ${own} is not among its load sources, so the case would apply none of that weight.`
    ]);
  });
});
