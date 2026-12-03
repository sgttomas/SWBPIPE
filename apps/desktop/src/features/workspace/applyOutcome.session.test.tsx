// DEL-07-11 REQ-002 and AC-011 (the silent Apply), at the session: each of the three apply handlers returns its typed
// outcome to the control that called it (never only a session-wide string): an engine refusal with its findings, several
// findings counted, a failure to run, the window's state, overtaken by a change of the model or by a Clear (with the
// control that ran), busy, applied with its warnings, whether results were held and its receipt; a batch refused at a
// step or as a whole; the viewport's Add and Apply. The Apply Operations panel keeps a line only about a change it lists.
// The session runs the actual wasm engine on an invented inline model.
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import * as hashService from "../../services/hashService";
import { applyOperationBatch } from "../../services/operationBatchService";
import { makeRichIntent } from "../rich-authoring/formSupport";
import { applyOutcomeSaid } from "./outcomeWords";
import * as operationService from "../../services/operationService";
import * as previewService from "../../services/previewService";
import { reconnectModel } from "../../test-support/reconnectModel";
import type { EditorOperationIntent, PreviewModel } from "../../types";
import { buildRouteSubmission, type RouteDraft } from "../viewport/routeDraft";
import { findingsBySteps, type ApplyOutcome } from "./applyOutcome";
import { buildGridOperationIntent, type GridColumn } from "./table/modelTableAdapter";
import { useWorkspaceSession } from "./workspaceSession";

afterEach(() => { vi.restoreAllMocks(); });

async function session() {
  vi.spyOn(previewService, "loadPreviewModel").mockResolvedValue(reconnectModel());
  const hook = renderHook(() => useWorkspaceSession());
  await waitFor(() => expect(hook.result.current.model.model).not.toBeNull());
  return hook.result;
}
type Session = Awaited<ReturnType<typeof session>>;

function coordinateIntent(model: PreviewModel, value: string, sequence: number, before?: string) {
  const target = model.nodes[2];
  const column: GridColumn = { key: "y", label: "Y", fieldPath: "position.y", objectType: "Node", changeKind: "set_field", dimension: "length", sourceNote: "entered coordinate", unit: () => model.project.units.length ?? "m", value: (row) => before ?? String((row.raw as { position: { y: number } }).position.y) } as GridColumn;
  return buildGridOperationIntent({ column, model, row: { id: target.id, label: target.label, type: "node", raw: target, searchText: "" }, sequence, value, interaction: "cell" });
}

async function apply(result: Session, intent: EditorOperationIntent) {
  let outcome: ApplyOutcome | null = null;
  await act(async () => { outcome = await result.current.operations.handleApplyIntent(intent); });
  return outcome! as ApplyOutcome;
}

describe("handleApplyIntent returns its outcome to the control", () => {
  it("applied: the receipt, and whether results were held; no line on the panel for a change it does not list", async () => {
    const result = await session();
    const outcome = await apply(result, coordinateIntent(result.current.model.model!, "1.5", 1));
    expect(outcome).toMatchObject({ kind: "applied", warnings: [], resultsCleared: false, notice: null });
    expect(outcome.kind === "applied" && outcome.receipt).toBe(result.current.operations.appliedOperations[0].receipt_id);
    expect(result.current.operations.operationMessage).toBeNull();
  });

  it("refused by the engine: its findings word for word; a queued row's refusal keeps the panel's line (a change it lists)", async () => {
    const result = await session();
    const stale = coordinateIntent(result.current.model.model!, "1.5", 1, "999");
    const outcome = await apply(result, stale);
    expect(outcome.kind).toBe("refused");
    expect(outcome.kind === "refused" && outcome.findings.length).toBeGreaterThan(0);
    expect(result.current.operations.operationMessage).toBeNull();
    act(() => result.current.operations.handleQueueEditorIntent(coordinateIntent(result.current.model.model!, "1.5", 2, "999")));
    const queued = result.current.operations.editorIntents[0];
    expect((await apply(result, queued)).kind).toBe("refused");
    expect(result.current.operations.operationMessage).toMatch(/was not applied \(blocked\); see its diagnostics\.$/);
  });

  it("failed to run, and the window's state, by the failure's own code", async () => {
    const result = await session();
    vi.spyOn(operationService, "applyModelOperation").mockRejectedValueOnce(new Error("invented engine failure"));
    expect(await apply(result, coordinateIntent(result.current.model.model!, "1.5", 1))).toEqual({ kind: "failed", failure: "Error: invented engine failure" });
    vi.spyOn(operationService, "applyModelOperation").mockRejectedValueOnce(new Error("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send the arguments as raw bytes"));
    expect(await apply(result, coordinateIntent(result.current.model.model!, "1.5", 2))).toEqual({ kind: "window",
      failure: "Error: INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send the arguments as raw bytes", sentence: "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send the arguments as raw bytes" });
    expect(result.current.model.model!.nodes[2].position.y).toBe(2);
  });

  it("the window's state from a queued row: the sentence behind the region's Details is the one PR 689 puts on the panel's line (Agent 0's ruling on commit 17)", async () => {
    const result = await session();
    act(() => result.current.operations.handleQueueEditorIntent(coordinateIntent(result.current.model.model!, "1.5", 2)));
    vi.spyOn(operationService, "applyModelOperation").mockRejectedValueOnce(new Error("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send the arguments as raw bytes"));
    const outcome = await apply(result, result.current.operations.editorIntents[0]);
    expect(outcome.kind).toBe("window");
    expect(result.current.operations.operationMessageTitle).toBe("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send the arguments as raw bytes");
    expect(outcome.kind === "window" && outcome.sentence).toBe(result.current.operations.operationMessageTitle);
  });

  it("overtaken by a Clear while it ran: named by the control that ran, the model unchanged", async () => {
    const result = await session();
    const real = operationService.applyModelOperation;
    let release!: () => void;
    vi.spyOn(operationService, "applyModelOperation").mockImplementationOnce(async (...args) => {
      await new Promise<void>((resolve) => { release = resolve; });
      return real(...args);
    });
    let outcome: ApplyOutcome | null = null;
    let running!: Promise<void>;
    act(() => { running = result.current.operations.handleApplyIntent(coordinateIntent(result.current.model.model!, "1.5", 1)).then((value) => { outcome = value; }); });
    await waitFor(() => expect(release).toBeDefined());
    act(() => result.current.operations.handleClearReviewQueue("operations"));
    await act(async () => { release(); await running; });
    expect(outcome).toEqual({ kind: "overtaken", by: "cleared", control: "operations" });
    expect(result.current.model.model!.nodes[2].position.y).toBe(2);
  });

  it("busy: another request runs", async () => {
    const result = await session();
    result.current.operations.operationRequest.current.busy = true;
    expect(await apply(result, coordinateIntent(result.current.model.model!, "1.5", 1))).toEqual({ kind: "busy" });
    result.current.operations.operationRequest.current.busy = false;
  });
});

describe("handleRunOperationBatch returns Apply entire batch's outcome to its entry", () => {
  it("refused at its first step, by the step's label; refused as a whole has no step", async () => {
    const result = await session();
    const model = result.current.model.model!;
    const stale = coordinateIntent(model, "1.5", 1, "999");
    await act(async () => { await result.current.operations.handleQueueOperationBatch({ batch_id: "batch:refused-step", operations: [stale] }); });
    const entry = result.current.operations.queuedBatches[0];
    let outcome: ApplyOutcome | null = null;
    await act(async () => { outcome = await result.current.operations.handleRunOperationBatch(entry, true); });
    expect(outcome).toMatchObject({ kind: "refused", step: { number: 1, label: "Y" } });
    await act(async () => { await result.current.operations.handleQueueOperationBatch({ batch_id: "batch:refused-whole", operations: [coordinateIntent(model, "1.5", 2)], source_model_hash: `sha256:${"0".repeat(64)}` }); });
    const whole = result.current.operations.queuedBatches.find((candidate) => candidate.batch.batch_id === "batch:refused-whole");
    if (!whole) throw new Error("expected the plan registered");
    await act(async () => { outcome = await result.current.operations.handleRunOperationBatch(whole, true); });
    expect(outcome).toMatchObject({ kind: "refused", step: null });
  });
});

describe("the viewport's Add and Apply return their outcomes to the Route review", () => {
  const route: RouteDraft = {
    startNodeId: "node:A", endMode: "existing", existingEndNodeId: "node:C",
    newEnd: { id: "node:E", label: "E", x: "6", y: "0", z: "0", coordinateUnit: "m", provenance: "invented" },
    pipe: { id: "pipe:S", label: "S", materialId: "material:steel", outsideDiameter: "0.1", wallThickness: "0.005", lengthUnit: "m", yReferenceX: "0", yReferenceY: "0", yReferenceZ: "1", provenance: "invented" }
  };
  it("Add: reviewed; then Apply applied; a refusal at Add carries the engine's findings", async () => {
    const result = await session();
    const built = buildRouteSubmission(result.current.model.model!, [], route, 1, "length=passed");
    if (!built.ok) throw new Error("expected a route");
    let added: Awaited<ReturnType<Session["current"]["operations"]["handleAddDraftReview"]>> | null = null;
    await act(async () => { added = await result.current.operations.handleAddDraftReview(built.submission, 1); });
    expect(added!.kind).toBe("reviewed");
    let applied: ApplyOutcome | null = null;
    await act(async () => { applied = await result.current.operations.handleApplyDraftReview((added as unknown as { review: Parameters<Session["current"]["operations"]["handleApplyDraftReview"]>[0] }).review); });
    expect(applied).toMatchObject({ kind: "applied", notice: null });
    expect(result.current.operations.operationMessage).toBeNull();
    // A parallel y-reference: the engine refuses the route at Add, with its finding.
    const nodes = result.current.model.model!.nodes;
    const [from, to] = [nodes.find((node) => node.id === "node:A")!, nodes.find((node) => node.id === "node:C")!];
    const chord = [to.position.x - from.position.x, to.position.y - from.position.y, to.position.z - from.position.z].map(String);
    const degenerate = buildRouteSubmission(result.current.model.model!, [], { ...route, pipe: { ...route.pipe, id: "pipe:T", yReferenceX: chord[0], yReferenceY: chord[1], yReferenceZ: chord[2] } }, 2, "length=passed");
    if (!degenerate.ok) throw new Error("expected a route");
    await act(async () => { added = await result.current.operations.handleAddDraftReview(degenerate.submission, 2); });
    expect(added).toMatchObject({ kind: "refused", step: null });
    const refused = added as unknown as Extract<ApplyOutcome, { kind: "refused" }>;
    expect(refused.findings.map((item) => item.code)).toContain("OP-CONNECT-PIPE-ORIENTATION-DEGENERATE");
  });
});

describe("round one, B3 and B4: cleared only where a Clear ran; a hash not computed is a failure to run; nothing published", () => {
  const hashOnCall = (n: number, value: "null" | "other") => {
    const real = hashService.computeModelHash;
    let calls = 0;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (model) => {
      calls += 1;
      if (calls !== n) return real(model);
      if (value === "null") return null;
      const hash = await real(model);
      return hash ? { ...hash, value: "sha256:another" } : null;
    });
  };
  it("the direct Apply: the model's hash after the engine not computed is failed, another hash is overtaken by the model, never cleared", async () => {
    const result = await session();
    hashOnCall(2, "null");
    expect(await apply(result, coordinateIntent(result.current.model.model!, "1.5", 1))).toEqual({ kind: "failed", failure: "The model's hash could not be computed." });
    vi.restoreAllMocks();
    hashOnCall(2, "other");
    expect(await apply(result, coordinateIntent(result.current.model.model!, "1.5", 2))).toEqual({ kind: "overtaken", by: "model" });
    // Nothing was published either time.
    expect(result.current.model.model!.nodes[2].position.y).toBe(2);
    expect(result.current.operations.appliedOperations).toHaveLength(0);
  });

  const reviewed = async (result: Session) => {
    const route: RouteDraft = {
      startNodeId: "node:A", endMode: "existing", existingEndNodeId: "node:C",
      newEnd: { id: "node:E", label: "E", x: "6", y: "0", z: "0", coordinateUnit: "m", provenance: "invented" },
      pipe: { id: "pipe:S", label: "S", materialId: "material:steel", outsideDiameter: "0.1", wallThickness: "0.005", lengthUnit: "m", yReferenceX: "0", yReferenceY: "0", yReferenceZ: "1", provenance: "invented" }
    };
    const built = buildRouteSubmission(result.current.model.model!, [], route, 1, "length=passed");
    if (!built.ok) throw new Error("expected a route");
    let added!: Awaited<ReturnType<typeof result.current.operations.handleAddDraftReview>>;
    await act(async () => { added = await result.current.operations.handleAddDraftReview(built.submission, 1); });
    if (added.kind !== "reviewed") throw new Error("expected a review");
    return added.review;
  };
  it("the viewport's Apply: the basis hash not computed is failed, as at Add, and nothing is published", async () => {
    const result = await session();
    const review = await reviewed(result);
    const before = result.current.model.model;
    hashOnCall(1, "null");
    let outcome!: ApplyOutcome;
    await act(async () => { outcome = await result.current.operations.handleApplyDraftReview(review); });
    expect(outcome).toEqual({ kind: "failed", failure: "The model's hash could not be computed." });
    expect(result.current.model.model).toBe(before);
  });
  it("the viewport's Apply: a selection changed while it ran is not said as a Clear", async () => {
    const result = await session();
    const review = await reviewed(result);
    let release!: () => void;
    const real = operationService.applyModelOperation;
    vi.spyOn(operationService, "applyModelOperation").mockImplementationOnce(async (...args) => {
      await new Promise<void>((resolve) => { release = resolve; });
      return real(...args);
    });
    let outcome!: ApplyOutcome;
    let running!: Promise<void>;
    act(() => { running = result.current.operations.handleApplyDraftReview(review).then((value) => { outcome = value; }); });
    await waitFor(() => expect(release).toBeDefined());
    act(() => result.current.selection.handleSelectEntity({ type: "node", id: "node:C" }));
    await act(async () => { release(); await running; });
    expect(outcome).toEqual({ kind: "overtaken", by: "model" });
  });
  it("a real Clear while the direct Apply runs is still said as that Clear", async () => {
    const result = await session();
    let release!: () => void;
    const real = operationService.applyModelOperation;
    vi.spyOn(operationService, "applyModelOperation").mockImplementationOnce(async (...args) => {
      await new Promise<void>((resolve) => { release = resolve; });
      return real(...args);
    });
    let outcome!: ApplyOutcome;
    let running!: Promise<void>;
    act(() => { running = result.current.operations.handleApplyIntent(coordinateIntent(result.current.model.model!, "1.5", 1)).then((value) => { outcome = value; }); });
    await waitFor(() => expect(release).toBeDefined());
    act(() => result.current.operations.handleClearReviewQueue("operations"));
    await act(async () => { release(); await running; });
    expect(outcome).toEqual({ kind: "overtaken", by: "cleared", control: "operations" });
  });
});

describe("round one, B2 (Agent 0's word): an applied change's info findings come back with it, apart from its warnings", () => {
  it("info and warning findings on an applied direct change", async () => {
    const result = await session();
    const real = operationService.applyModelOperation;
    vi.spyOn(operationService, "applyModelOperation").mockImplementationOnce(async (...args) => {
      const outcome = await real(...args);
      return { ...outcome, diagnostics: [...outcome.diagnostics,
        { code: "OP-WARN", severity: "warning", message: "w", remediation: "", affected_refs: [] },
        { code: "OP-INFO", severity: "info", message: "i", remediation: "", affected_refs: [] }] } as typeof outcome;
    });
    const outcome = await apply(result, coordinateIntent(result.current.model.model!, "1.5", 1));
    expect(outcome.kind).toBe("applied");
    if (outcome.kind !== "applied") return;
    expect(outcome.warnings.map((item) => item.code)).toEqual(["OP-WARN"]);
    expect(outcome.info?.map((item) => item.code)).toEqual(["OP-INFO"]);
  });
});

describe("round one, should-fix 3: a batch's findings each keep the step that names them", () => {
  it("a finding a step names takes that step; one no step names takes none", () => {
    const d = (code: string, severity = "blocking") => ({ id: code, source: "engine", code, severity, message: code, remediation: "", affected_refs: ["x"] });
    const found = findingsBySteps([d("W1", "warning"), d("E2"), d("WHOLE")], [{ index: 0, diagnostics: [d("W1", "warning")] }, { index: 1, diagnostics: [d("E2")] }] as never);
    expect(found.map((item) => [item.code, item.step ?? null])).toEqual([["W1", 1], ["E2", 2], ["WHOLE", null]]);
  });
});

describe("round one's second reader: SF1 and SF2", () => {
  it("SF1: a Clear between the viewport's Add and its Apply is said as that Clear, the model unchanged", async () => {
    const result = await session();
    const model = result.current.model.model!;
    act(() => result.current.operations.handleQueueEditorIntent(coordinateIntent(model, "1.5", 1)));
    const route: RouteDraft = {
      startNodeId: "node:A", endMode: "existing", existingEndNodeId: "node:C",
      newEnd: { id: "node:E", label: "E", x: "6", y: "0", z: "0", coordinateUnit: "m", provenance: "invented" },
      pipe: { id: "pipe:S", label: "S", materialId: "material:steel", outsideDiameter: "0.1", wallThickness: "0.005", lengthUnit: "m", yReferenceX: "0", yReferenceY: "0", yReferenceZ: "1", provenance: "invented" }
    };
    const built = buildRouteSubmission(model, [], route, 1, "length=passed");
    if (!built.ok) throw new Error("expected a route");
    let added!: Awaited<ReturnType<typeof result.current.operations.handleAddDraftReview>>;
    await act(async () => { added = await result.current.operations.handleAddDraftReview(built.submission, 1); });
    if (added.kind !== "reviewed") throw new Error("expected a review");
    const review = added.review;
    act(() => result.current.operations.handleClearReviewQueue("operations"));
    let outcome!: ApplyOutcome;
    await act(async () => { outcome = await result.current.operations.handleApplyDraftReview(review); });
    expect(result.current.model.model).toBe(model);
    expect(outcome).toEqual({ kind: "overtaken", by: "cleared", control: "operations" });
  });

  it("SF2: the real engine's repeated warning keeps every occurrence and its own step (no de-duplication)", async () => {
    const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../../..");
    const model = JSON.parse(readFileSync(path.join(projectRoot, "fixtures/product_preview/invented_demo_model.json"), "utf8")) as PreviewModel;
    const target = { object_type: "Element" as const, ref: model.pipe_segments[0].id };
    const hash = (await hashService.computeModelHash(model))!;
    const change = (index: number, before: string, value: number) => {
      const operation = makeRichIntent(target, "set_field", "section.insulation_thickness.value", before, { value, unit: "mm" }, "Insulation thickness");
      operation.operation_id = `op:sf2-${index}`; operation.change.change_id = `change:sf2-${index}`; operation.change.unit = "mm"; operation.change.dimension = "length";
      return operation;
    };
    const first = change(1, "TBD", 2), second = change(2, "2", 3), wrong = change(3, "98765", 4);
    // Two changes that apply, each with the engine's mass warning: the count is 2 and Details lists both.
    const applied = await applyOperationBatch(model, { batch_id: "sf2-applied", operations: [first, second] }, hash);
    expect(applied.validation.application_status).toBe("applied_to_session_model");
    const warnings = applied.diagnostics.filter((item) => item.severity === "warning").map((item) => ({ ...item, affected_refs: [...(item.affected_refs ?? [])] }));
    expect(warnings).toHaveLength(2);
    const said = applyOutcomeSaid({ kind: "applied", warnings, info: [], notice: null, resultsCleared: false }, { at: "batch" })!;
    expect(said.line).toContain("2 warnings");
    expect(said.details).toHaveLength(2);
    // A third that is refused: the warning on steps 1, 2 and 3 keeps each step.
    const refused = await applyOperationBatch(model, { batch_id: "sf2-refused", operations: [first, second, wrong] }, hash);
    expect(refused.validation.application_status).toBe("blocked");
    const engineSteps = refused.operation_outcomes.flatMap((step) => step.diagnostics.filter((item) => item.severity === "warning").map(() => step.index + 1));
    expect(engineSteps).toEqual([1, 2, 3]);
    expect(findingsBySteps(refused.diagnostics, refused.operation_outcomes).filter((item) => item.severity === "warning").map((item) => item.step)).toEqual([1, 2, 3]);
  });
});


describe("round two, should-fix 4 (Gemini's probe 4): a batch pressed between a publication and its retirement", () => {
  it("says retired, as the retirement that follows does, not renamed", async () => {
    const result = await session();
    const model = result.current.model.model!;
    await act(async () => { await result.current.operations.handleQueueOperationBatch({ batch_id: "batch:publication-window", operations: [coordinateIntent(model, "1.5", 1)] }); });
    const entry = result.current.operations.queuedBatches[0];
    let outcome: ApplyOutcome | null = null;
    // Inside one act React does not render, so the publication's retirement of stale registrations has not run when the
    // batch's Apply is pressed: the window a person meets when the two follow at once.
    await act(async () => {
      const other = await result.current.operations.handleApplyIntent(coordinateIntent(model, "2.5", 2));
      expect(other.kind).toBe("applied");
      outcome = await result.current.operations.handleRunOperationBatch(entry, true);
    });
    expect(outcome).toEqual({ kind: "overtaken", by: "retired" });
    // Its render retires the entry with its own notice, which is then the statement (Agent 0's second ruling, 2).
    expect(result.current.operations.queuedBatches.find((item) => item.key === entry.key)?.retired).toBeTruthy();
  });
});
