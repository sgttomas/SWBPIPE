// DEL-05-01 REQ-014 through the desktop's forms (DEL-07-03): the reference system's hydrostatic test
// case RS-HYD (fixtures/reference_system, SPECIFICATION.md §8.3) set up from a model without its
// test mark, through the case editor's Hydrostatic test section and the Conditions control, each
// change checked by the real wasm operation engine and applied by the route Review/Apply uses; then
// the model checks, the solve's own judgement, shown for the case as the engine reports them.
// Invented reference-system data.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { Diagnostic, EditorOperationIntent, PreviewModel } from "../../types";
import { applyModelOperation } from "../../services/operationService";
import { computeModelHash } from "../../services/hashService";
import { loadWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { runModelChecks, type ModelCheckRun } from "../diagnostics/modelChecks";
import { ConditionUseControl, describeUse } from "../condition-sets/ConditionUseControl";
import { HydrostaticTestControl, PRESSURE_FREE_TEST, TestCaseNeeds } from "./HydrostaticTestControl";
import { caseFindings, contentsConditionKeys, contentsOptionText } from "./hydrostaticTest";
import { corpusBase } from "../../test-support/conditionSetCorpus";

const checks = vi.hoisted(() => ({ value: null as null | { modelCheckRun: ModelCheckRun | null; modelCheckBusy: boolean; handleRunModelChecks: () => Promise<void> } }));
vi.mock("../workspace/WorkspaceSessionContext", () => ({ useOptionalModelChecks: () => checks.value }));

const root = resolve(__dirname, "../../../../../");
const FIXTURE = JSON.parse(readFileSync(resolve(root, "fixtures/reference_system/reference_system.json"), "utf8")) as PreviewModel;
const HYD = "load:RS-HYD";
const HEADING = "Model check findings for this case";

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
/** The section shown for a run of the model checks on `model`. */
async function needsFor(model: PreviewModel): Promise<ModelCheckRun> {
  const run = await runModelChecks(model);
  checks.value = { modelCheckRun: run, modelCheckBusy: false, handleRunModelChecks: async () => undefined };
  render(<TestCaseNeeds model={model} caseId={HYD} />);
  return run;
}
const lineOf = (finding: Diagnostic) => `${finding.code}: ${finding.message}`;
const shownLines = () => screen.queryAllByTestId("load-hydrostatic-test-finding").map((item) => item.textContent);
const blockingIn = (run: ModelCheckRun) => run.findings.filter((item) => item.diagnostic.severity === "blocking").length;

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
    // The action is enabled by what the form knows; the engine judges the use on the press.
    expect(screen.getByTestId("load-condition-use-queue")).toBeEnabled();
    fireEvent.click(screen.getByTestId("load-condition-use-queue"));
    const use = await queuedAt(list, 2);
    expect(use.change).toMatchObject({ change_kind: "set_load_case_condition_use", field_path: "condition_use", before: "not_present" });
    expect(JSON.parse(use.change.after)).toEqual({ contents_density: "RS-HYD-TEST" });
    model = await apply(model, use);
    conditions.unmount();

    // The case is the committed fixture's RS-HYD, member for member.
    expect(caseOf(model, HYD)).toEqual(caseOf(FIXTURE, HYD));
  }, 120000);

  it("asks the model checks to run when they have not returned for the model as it stands", () => {
    const model = withoutTestMark();
    const run = vi.fn(async () => undefined);
    checks.value = { modelCheckRun: null, modelCheckBusy: false, handleRunModelChecks: run };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    expect(screen.getByTestId("load-hydrostatic-test-needs-pending")).toHaveTextContent("The model checks have not returned for the model as it stands.");
    fireEvent.click(screen.getByTestId("load-hydrostatic-test-needs-run"));
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("offers no test on a document without a pressure contract, and says why", () => {
    const model = withoutTestMark();
    delete (model as { pressure_contract?: unknown }).pressure_contract;
    render(<HydrostaticTestControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-hydrostatic-test-pressure-free")).toHaveTextContent(PRESSURE_FREE_TEST.text);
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

// The model checks' findings that name the case, each with the engine's code and message, in the report's
// order, every one; and beside them, in each state of the report, what is true of it.
describe("the model check findings for a test case", () => {
  it("on the reference system: no finding names RS-HYD, and nothing else is said of the report", async () => {
    const run = await needsFor(structuredClone(FIXTURE));
    expect(run.solve.kind).toBe("checked");
    expect(blockingIn(run)).toBe(0);
    expect(run.notShown).toEqual({ solve: 0, slots: 0, library: 0 });
    expect(screen.getByTestId("load-hydrostatic-test-needs").textContent).toBe(`${HEADING}No finding listed by the model checks names this case.`);
  }, 120000);

  it("lists every finding that names the case as the engine gives it, ungrouped, and nothing of the desktop's own", async () => {
    // RS-HYD marked as a test with no contents chosen, and its generated weight taken out of its load sources.
    const model = withoutTestMark();
    const hyd = caseOf(model, HYD);
    hyd.test_condition = { kind: "hydrostatic", held_supports: "springs_and_constant_effort" };
    const state = hyd.analysis_state as { load_sources: Array<{ source_ref: string }> };
    const dropped = state.load_sources.filter((source) => source.source_ref.includes(":pipe:")).map((source) => source.source_ref);
    state.load_sources = state.load_sources.filter((source) => !dropped.includes(source.source_ref));
    const run = await needsFor(model);
    expect(run.solve.kind).toBe("checked");
    const { named, unread } = caseFindings(run.findings.map((item) => item.diagnostic), HYD, model);
    expect(unread).toEqual([]);
    expect(named.map((item) => item.code)).toContain("LOAD_CASE_TEST_CONTENTS_UNSELECTED");
    expect(shownLines()).toEqual(named.map(lineOf));
    // The section holds its heading, the engine's lines and, where the report holds blocking findings that
    // do not name the case, the one sentence that says so.
    const blocked = screen.queryByTestId("load-hydrostatic-test-needs-blocked")?.textContent ?? "";
    expect(screen.getByTestId("load-hydrostatic-test-needs").textContent).toBe(`${HEADING}${named.map(lineOf).join("")}${blocked}`);
  }, 120000);

  it("shows one line for each generated weight load the case's load sources do not list, as the engine gives each", async () => {
    // RS-HYD as the fixture holds it, its test contents chosen, with its generated weight taken out of its
    // analysis state's load sources: the engine reports each unlisted load once.
    const model = structuredClone(FIXTURE);
    const hyd = caseOf(model, HYD);
    const state = hyd.analysis_state as { load_sources: Array<{ source_ref: string }> };
    const dropped = state.load_sources.filter((source) => source.source_ref.startsWith("load:self-weight:")).map((source) => source.source_ref);
    expect(dropped.length).toBeGreaterThan(1);
    state.load_sources = state.load_sources.filter((source) => !dropped.includes(source.source_ref));
    const run = await needsFor(model);
    expect(run.solve.kind).toBe("checked");
    const unlisted = run.findings.map((item) => item.diagnostic).filter((item) => item.code === "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID");
    // The engine checks the case's own generated weight on its pipes (hydrostatic.rs, the contents' ledger
    // check); the ledger's other generated loads, the components' weights, are not the contents' to enter.
    const pipeWeights = (hyd.primitive_loads ?? []).filter((load) => (load as { target?: { type?: string } }).target?.type === "element" && dropped.includes(String(load.id))).map((load) => String(load.id));
    expect(pipeWeights).toHaveLength(21);
    expect(unlisted.map((item) => item.affected_refs)).toEqual(pipeWeights.map((id) => [HYD, id]));
    const lines = screen.getAllByTestId("load-hydrostatic-test-finding").filter((item) => item.getAttribute("data-code") === "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID");
    expect(lines.map((item) => item.textContent)).toEqual(unlisted.map(lineOf));
    for (const [index, id] of pipeWeights.entries()) expect(lines[index]).toHaveTextContent(id);
  }, 120000);

  it("shows the finding for a test case with no generated weight of its own as the engine gives it", async () => {
    const model = structuredClone(FIXTURE);
    const hyd = caseOf(model, HYD);
    const generated = (hyd.primitive_loads ?? []).map((load) => String(load.id)).filter((id) => id.startsWith("load:self-weight:"));
    expect(generated.length).toBeGreaterThan(0);
    hyd.primitive_loads = (hyd.primitive_loads ?? []).filter((load) => !generated.includes(String(load.id)));
    const state = hyd.analysis_state as { load_sources: Array<{ source_ref: string }> };
    state.load_sources = state.load_sources.filter((source) => !generated.includes(source.source_ref));
    const run = await needsFor(model);
    const missing = run.findings.map((item) => item.diagnostic).filter((item) => item.code === "LOAD_CASE_TEST_SELF_WEIGHT_MISSING");
    expect(missing).toHaveLength(1);
    expect(shownLines()).toContain(lineOf(missing[0]));
    expect(screen.getByTestId("load-hydrostatic-test-needs")).not.toHaveTextContent("Plan self-weight loads");
  }, 120000);

  // A blocking finding elsewhere can stop the checks before they judge the case: the reviewers' three inputs.
  const blockingInputs: Array<[string, (model: PreviewModel) => void, string]> = [
    ["a negative density on the chosen condition", (model) => {
      const condition = model.condition_sets![0].conditions!.find((item) => item.key === "RS-HYD-TEST")!;
      condition.contents_density = { value: -1000, unit: "kg/m^3" };
    }, "OPERATING_CONDITION_QUANTITY_INVALID"],
    ["an unresolved condition set on a pipe", (model) => { model.pipe_segments[0].condition_set_ref = "condition_set:NOWHERE"; }, "OPERATING_CONDITION_SET_UNRESOLVED"],
    ["another case's empty use", (model) => { caseOf(model, "load:RS-SUS").condition_use = {}; }, "LOAD_CASE_CONDITION_USE_EMPTY"]
  ];
  for (const [name, change, code] of blockingInputs) {
    it(`says the report holds blocking findings that do not name the case, for ${name}`, async () => {
      const model = structuredClone(FIXTURE);
      change(model);
      const run = await needsFor(model);
      expect(run.solve.kind).toBe("checked");
      const blocking = run.findings.map((item) => item.diagnostic).filter((item) => item.severity === "blocking");
      expect(blocking.map((item) => item.code)).toContain(code);
      expect(caseFindings(blocking, HYD, model)).toEqual({ named: [], unread: [] });
      expect(screen.getByTestId("load-hydrostatic-test-needs-none")).toHaveTextContent("No finding listed by the model checks names this case.");
      const n = blocking.length;
      expect(screen.getByTestId("load-hydrostatic-test-needs-blocked").textContent).toBe(
        `The report holds ${n} blocking finding${n === 1 ? "" : "s"} that ${n === 1 ? "does" : "do"} not name this case. A blocking finding can stop the checks before they judge a case. ${n === 1 ? "It is" : "They are"} listed in Issues.`
      );
    }, 120000);
  }

  it("says the report omitted findings, and that whether they name the case is not known", () => {
    const model = structuredClone(FIXTURE);
    checks.value = {
      modelCheckRun: { model, solve: { kind: "checked" }, findings: [], notShown: { solve: 2, slots: 1, library: 0 }, notShownBlocking: 1, notShownBlockingByGroup: { solve: 1, slots: 0, library: 0 } },
      modelCheckBusy: false, handleRunModelChecks: async () => undefined
    };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    expect(screen.getByTestId("load-hydrostatic-test-needs-none")).toHaveTextContent("No finding listed by the model checks names this case.");
    expect(screen.getByTestId("load-hydrostatic-test-needs-not-shown").textContent).toBe("The report did not list 3 findings (1 of them blocking); whether any of them names this case is not known.");
    expect(screen.queryByTestId("load-hydrostatic-test-needs-blocked")).toBeNull();
  });

  // The states of a report the engine does not produce on demand, built as the session holds them.
  const reportOf = (model: PreviewModel, extra: Partial<ModelCheckRun> = {}, findings: Diagnostic[] = []): ModelCheckRun => ({
    model, solve: { kind: "checked" }, findings: findings.map((diagnostic) => ({ group: "solve", diagnostic, entity: null }) as unknown as ModelCheckRun["findings"][number]),
    notShown: { solve: 0, slots: 0, library: 0 }, notShownBlocking: 0, notShownBlockingByGroup: { solve: 0, slots: 0, library: 0 }, ...extra
  });
  const show = (model: PreviewModel, run: ModelCheckRun | null, busy = false) => {
    checks.value = { modelCheckRun: run, modelCheckBusy: busy, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId={HYD} />);
  };
  const finding = (code: string, refs: string[]): Diagnostic => ({ id: `diagnostic:review:${code}:${refs.join(",")}`, code, severity: "blocking", message: `${code} as the engine words it`, affected_refs: refs });

  it("lists, under its own lead, a finding whose references hold the case's id in no case role the form reads", () => {
    const model = structuredClone(FIXTURE);
    // An unknown code naming the case, and a known code whose references fit none of its row's shapes.
    const unknown = finding("LOAD_CASE_TEST_FUTURE", [HYD, "support:RS-VS1"]);
    const unplaced = finding("LOAD_CASE_TEST_CONTENTS_UNSELECTED", [HYD, "an extra reference"]);
    const other = finding("LOAD_CASE_TEST_FUTURE", ["load:RS-SUS"]);
    show(model, reportOf(model, {}, [unknown, other, unplaced]));
    expect(screen.getByTestId("load-hydrostatic-test-needs-other-lead").textContent).toBe("Findings whose references include this case's id, with no case role this form reads:");
    expect([...screen.getByTestId("load-hydrostatic-test-needs-other").querySelectorAll("li")].map((item) => item.textContent)).toEqual([unknown, unplaced].map(lineOf));
    expect(screen.queryByTestId("load-hydrostatic-test-needs-none")).toBeNull();
    expect(screen.queryByTestId("load-hydrostatic-test-needs-list")).toBeNull();
  });

  it("says one omitted finding in the singular", () => {
    const model = structuredClone(FIXTURE);
    show(model, reportOf(model, { notShown: { solve: 0, slots: 1, library: 0 } }));
    expect(screen.getByTestId("load-hydrostatic-test-needs-not-shown").textContent).toBe("The report did not list 1 finding (0 of them blocking); whether it names this case is not known.");
  });

  it("says the checks are running, with the run action disabled and its reason as text", () => {
    const model = structuredClone(FIXTURE);
    show(model, null, true);
    expect(screen.getByTestId("load-hydrostatic-test-needs-pending").textContent).toBe("The model checks are running on the model as it stands.");
    expect(screen.getByTestId("load-hydrostatic-test-needs-run")).toBeDisabled();
    expect(screen.getByTestId("load-hydrostatic-test-needs-run-reason").textContent).toBe("The model checks are running.");
  });

  it("says the model checks are not available where the session offers none", () => {
    const model = structuredClone(FIXTURE);
    render(<TestCaseNeeds model={model} caseId={HYD} />);
    expect(screen.getByTestId("load-hydrostatic-test-needs").textContent).toBe(`${HEADING}The model checks are not available here.`);
  });

  it("says the checks could not be read, with the reason, where the run is unavailable", () => {
    const model = structuredClone(FIXTURE);
    show(model, reportOf(model, { solve: { kind: "unavailable", reason: "the operation engine is not loaded" } }));
    expect(screen.getByTestId("load-hydrostatic-test-needs-not-checked").textContent).toBe("The model checks could not be read: the operation engine is not loaded");
    expect(screen.queryByTestId("load-hydrostatic-test-needs-none")).toBeNull();
  });

  it("says the library-reference findings were not collected, with the reason", () => {
    const model = structuredClone(FIXTURE);
    show(model, reportOf(model, { libraryNotCompleted: "the library index could not be read" }));
    expect(screen.getByTestId("load-hydrostatic-test-needs-none").textContent).toBe("No finding listed by the model checks names this case.");
    expect(screen.getByTestId("load-hydrostatic-test-needs-library-incomplete").textContent).toBe("The library-reference findings were not collected (the library index could not be read).");
  });

  // The session's reason alone, with no claim about where what is shown comes from: the session can refresh
  // part of a kept report (the library findings) under it.
  it("says a later run of the checks did not complete, with the session's reason, wherever it shows a report or a refusal for the model as it stands", () => {
    const model = structuredClone(FIXTURE);
    const named = finding("LOAD_CASE_TEST_CONTENTS_UNSELECTED", [HYD]);
    const later = "A later run of the model checks did not complete (the checks' worker stopped).";
    const laterText = () => screen.queryByTestId("load-hydrostatic-test-needs-later-not-completed")?.textContent ?? null;
    show(model, reportOf(model, { laterCheckNotCompleted: "the checks' worker stopped" }, [named]));
    expect(laterText()).toBe(later);
    expect(shownLines()).toEqual([lineOf(named)]);
    cleanup();
    show(model, reportOf(model, { solve: { kind: "refused", refusal: "request: invalid type" }, laterCheckNotCompleted: "the checks' worker stopped" }));
    expect(laterText()).toBe(later);
    expect(screen.getByTestId("load-hydrostatic-test-needs-not-checked").textContent).toBe("The model checks could not be read: request: invalid type");
    cleanup();
    show(model, reportOf(model, { solve: { kind: "unavailable", reason: "the operation engine is not loaded" }, laterCheckNotCompleted: "the checks' worker stopped" }));
    expect(laterText()).toBe(later);
    cleanup();
    // An empty reason gives the sentence without empty parentheses (round one of #649, reader B).
    show(model, reportOf(model, { laterCheckNotCompleted: "" }, [named]));
    expect(laterText()).toBe("A later run of the model checks did not complete.");
    cleanup();
    // Never otherwise: a report without the reason, and a kept report for another model (the model has changed).
    show(model, reportOf(model));
    expect(laterText()).toBeNull();
    cleanup();
    show(model, reportOf(structuredClone(FIXTURE), { laterCheckNotCompleted: "the checks' worker stopped" }));
    expect(screen.getByTestId("load-hydrostatic-test-needs-pending")).toBeInTheDocument();
    expect(laterText()).toBeNull();
  });

  it("says the checks could not be read, with the engine's refusal, for a contents key the solve refuses to parse", async () => {
    const model = structuredClone(FIXTURE);
    (caseOf(model, HYD) as { condition_use: unknown }).condition_use = { contents_density: 123 };
    const run = await needsFor(model);
    expect(run.solve.kind).toBe("refused");
    const refusal = run.solve.kind === "refused" ? run.solve.refusal : "";
    expect(screen.getByTestId("load-hydrostatic-test-needs-not-checked").textContent).toBe(`The model checks could not be read: ${refusal}`);
    expect(screen.queryByTestId("load-hydrostatic-test-needs-none")).toBeNull();
  }, 120000);
});

// Item 1 of the first review of pull request 639: the applied test contents are shown as chosen, and the
// preview's empty cases list on the exact route is not read as "uses no conditions".
describe("the Conditions control after the test contents are applied", () => {
  it("shows the chosen contents as chosen, never as retained, and says what the preview does not return", async () => {
    const model = structuredClone(FIXTURE);
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-condition-use-current")).toHaveTextContent("Stored use: contents_density RS-HYD-TEST.");
    expect((screen.getByTestId("load-condition-use-contents") as HTMLSelectElement).value).toBe("RS-HYD-TEST");
    expect(screen.queryByTestId("load-condition-use-retained")).toBeNull();
    await waitFor(() => expect(screen.getByTestId("condition-resolution-preview-test-contents")).toBeInTheDocument(), { timeout: 20000 });
    expect(screen.getByTestId("condition-resolution-preview-test-contents")).toHaveTextContent("does not return a hydrostatic test case's contents");
    expect(screen.queryByTestId("condition-resolution-preview-none")).toBeNull();
    expect(screen.getByTestId("load-condition-use")).not.toHaveTextContent("uses no conditions");
  }, 120000);

  it("lists a contents use as retained where the case is not a test case, beside the preview's own findings", async () => {
    const model = structuredClone(FIXTURE);
    delete caseOf(model, HYD).test_condition;
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-condition-use-retained").textContent).toBe('Retained as authored (not edited here): contents_density: "RS-HYD-TEST".');
    await waitFor(() => expect(screen.getByTestId("condition-resolution-preview-status")).toBeInTheDocument(), { timeout: 20000 });
    expect(screen.getByTestId("condition-resolution-preview-findings")).toHaveTextContent("LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED");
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
    expect(optionsOf(twoSets(1000, 1015))).toEqual(["not chosen", "RS-HYD-TEST: differs by condition set: 1000 kg/m^3 in condition_set:RS-CS1; 1015 kg/m^3 in condition_set:RS-CS2"]);
    expect(optionsOf(twoSets(1015, 1000))).toEqual(["not chosen", "RS-HYD-TEST: differs by condition set: 1015 kg/m^3 in condition_set:RS-CS1; 1000 kg/m^3 in condition_set:RS-CS2"]);
  });
  it("states one density only where every set states it, and names a set no pipe names", () => {
    expect(optionsOf(twoSets(1000, 1000))).toEqual(["not chosen", "RS-HYD-TEST: 1000 kg/m^3 in each of condition_set:RS-CS1, condition_set:RS-CS2"]);
    expect(optionsOf(twoSets(1000, 1000, true))).toEqual(["not chosen", "RS-HYD-TEST: differs by condition set: 900 kg/m^3 in condition_set:RS-UNUSED (named by no pipe); 1000 kg/m^3 in condition_set:RS-CS1; 1000 kg/m^3 in condition_set:RS-CS2"]);
    const single = structuredClone(FIXTURE);
    const unused = { ...structuredClone(single.condition_sets![0]), id: "condition_set:RS-UNUSED" };
    unused.conditions![0].contents_density = { value: 900, unit: "kg/m^3" };
    single.condition_sets = [unused, single.condition_sets![0]];
    expect(contentsOptionText(contentsConditionKeys(single)[0])).toBe("RS-HYD-TEST: differs by condition set: 900 kg/m^3 in condition_set:RS-UNUSED (named by no pipe); 1000 kg/m^3 in condition_set:RS-CS1");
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
    expect(screen.getByTestId("load-hydrostatic-test-pressure-free").textContent).toBe(`${PRESSURE_FREE_TEST.text} Clearing removes the test mark only.`);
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

// Second review, item 1: "Retained as authored" is every stored member the control in its present mode does
// not edit, listed as stored; the engine judges a use on the press and its refusal is shown as it returns it.
describe("retained members on a document with a pressure contract", () => {
  it("lists every member a test case's control does not edit, and the engine refuses on the press a use that keeps one", async () => {
    const model = structuredClone(FIXTURE);
    caseOf(model, HYD).condition_use = { temperature: "T1", contents_density: "RS-HYD-TEST" };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-condition-use-retained").textContent).toBe('Retained as authored (not edited here): temperature: "T1".');
    expect(screen.getByTestId("load-condition-use-clear")).toBeEnabled();
    cleanup();
    // With only the retained member stored, choosing the contents enables the action; the engine refuses on the press.
    caseOf(model, HYD).condition_use = { temperature: "T1" };
    const list: EditorOperationIntent[] = [];
    render(<ConditionUseControl model={model} onQueueIntent={(intent) => list.push(intent)} loadCase={caseOf(model, HYD)} />);
    fireEvent.change(screen.getByTestId("load-condition-use-contents"), { target: { value: "RS-HYD-TEST" } });
    expect(screen.getByTestId("load-condition-use-queue")).toBeEnabled();
    fireEvent.click(screen.getByTestId("load-condition-use-queue"));
    await waitFor(() => expect(screen.getByTestId("load-condition-use-diagnostics")).toHaveTextContent("LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED"), { timeout: 20000 });
    expect(list).toEqual([]);
  }, 120000);
  it("lists every member of an ordinary case's use, since the control edits none there", () => {
    const model = structuredClone(FIXTURE);
    const sus = model.load_cases.find((item) => item.id === "load:RS-SUS")!;
    sus.condition_use = { temperature: "T1", added_weight: true, wind_exposure: true };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={sus} />);
    expect(screen.getByTestId("load-condition-use-retained").textContent).toBe('Retained as authored (not edited here): temperature: "T1"; added_weight: true; wind_exposure: true.');
  });
});

// The preview's own diagnostics naming this case are shown as it returns them, and no more is said.
describe("the preview of conditions the engine refuses", () => {
  it("shows the preview's findings that name this case", async () => {
    const model = structuredClone(FIXTURE);
    caseOf(model, HYD).condition_use = { temperature: "T1", contents_density: "RS-HYD-TEST" };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    await waitFor(() => expect(screen.getByTestId("condition-resolution-preview-status")).toHaveTextContent("Not resolved by the engine."), { timeout: 20000 });
    expect(screen.getByTestId("condition-resolution-preview-findings")).toHaveTextContent("LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED");
    expect(screen.queryByTestId("condition-resolution-preview-test-contents")).toBeNull();
  }, 120000);
  it("says none of the preview's findings names this case where they name another", async () => {
    // Two test cases: RS-HYD complete, RS-SUS marked without contents (reviewer D's witness).
    const model = structuredClone(FIXTURE);
    const sus = model.load_cases.find((item) => item.id === "load:RS-SUS")!;
    sus.test_condition = { kind: "hydrostatic", held_supports: "none" };
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    await waitFor(() => expect(screen.getByTestId("condition-resolution-preview-status")).toHaveTextContent("Not resolved by the engine."), { timeout: 20000 });
    expect(screen.getByTestId("condition-resolution-preview-none-here")).toHaveTextContent(/^None of the preview's (finding names|\d+ findings name) this case\.$/);
    expect(screen.queryByTestId("condition-resolution-preview-findings")).toBeNull();
  }, 120000);
});

// A stored condition use with no member is the engine's LOAD_CASE_CONDITION_USE_EMPTY: it is shown as stored.
describe("a stored condition use with no member", () => {
  it("is shown as stored, {}, and on a test case with nothing chosen the action asks for the condition", async () => {
    const model = structuredClone(FIXTURE);
    caseOf(model, HYD).condition_use = {};
    render(<ConditionUseControl model={model} onQueueIntent={() => undefined} loadCase={caseOf(model, HYD)} />);
    expect(screen.getByTestId("load-condition-use-current").textContent).toBe("Stored use: {}.");
    expect(describeUse({})).toBe("{}");
    expect(screen.getByTestId("load-condition-use-queue")).toBeDisabled();
    expect(screen.getByTestId("load-condition-use-queue-reason").textContent).toBe("Choose the condition whose contents density the test uses.");
    expect(screen.getByTestId("load-condition-use-clear")).toBeEnabled();
    await waitFor(() => expect(screen.getByTestId("condition-resolution-preview-findings")).toHaveTextContent("LOAD_CASE_CONDITION_USE_EMPTY"), { timeout: 20000 });
  }, 120000);
});
