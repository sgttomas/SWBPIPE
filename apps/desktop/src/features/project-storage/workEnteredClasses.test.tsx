import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import fixtureJson from "../../../../../fixtures/model_operations/run_sheet_authoring.json";
import { App } from "../../App";
import * as previewService from "../../services/previewService";
import * as hashService from "../../services/hashService";
import * as batchService from "../../services/operationBatchService";
import type { EditorOperationIntent, PreviewModel } from "../../types";
import * as workspace from "../workspace/workspaceSession";
import * as sheetStore from "../model-tree/runSheet/runSheetStore";
import { RUN_SHEET_TIMING } from "../model-tree/runSheet/RunSheet";
import { buildGridOperationIntent, type GridColumn } from "../workspace/table/modelTableAdapter";
import { useModelledVisibility } from "../../test-support/modelledVisibility";
import { deferred, installWorkLossHost, storedEnvelope, verifiedSaveReply, type WorkLossHost } from "../../test-support/workLossHost";
import { NO_UNAPPLIED_WORK, unsavedChangesRefusal, type UnappliedWork } from "./unsavedChangesGuard";

// DEL-07-11 REQ-006, AC-006, VER-006, by rule and by class of failure: the prompt shows what is at
// stake as it stands and takes a press only for what it showed; which queued changes a save wrote is
// read from the latest write's reply, by content; a rename keeps the queue live; focus never falls to
// the document's body; every piece of entered work is counted by exactly one of the run sheet and the
// review queue, from the moment it is entered until it is in the model, whatever produced it; a cell
// being typed counts on any row; a save that landed is known as landed whatever the interface did
// after it; and what the guard reads is current in the same turn the work changed. The mounted application, the run sheet's invented fixture
// model and a native host whose replies the test can hold back.

useModelledVisibility();
const fixture = fixtureJson as unknown as { basis_model: PreviewModel };
const OTHER = (() => { const other = structuredClone(fixture.basis_model); other.project.id = "project:invented-other"; other.project.name = "Invented other system"; return other; })();
const initialInnerWidth = window.innerWidth;

let session: ReturnType<typeof workspace.useWorkspaceSession>;
let store: sheetStore.RunSheetStore;
let host: WorkLossHost;
beforeEach(() => {
  vi.spyOn(previewService, "loadPreviewModel").mockResolvedValue(structuredClone(fixture.basis_model));
  const realSession = workspace.useWorkspaceSession;
  vi.spyOn(workspace, "useWorkspaceSession").mockImplementation(() => (session = realSession()));
  const realStore = sheetStore.useRunSheetStore;
  vi.spyOn(sheetStore, "useRunSheetStore").mockImplementation((...args) => (store = realStore(...args)));
  RUN_SHEET_TIMING.engineCheckDelayMs = 60_000;
  host = installWorkLossHost(invokeMock, OTHER);
});
afterEach(() => {
  vi.restoreAllMocks();
  invokeMock.mockReset();
  RUN_SHEET_TIMING.engineCheckDelayMs = 250;
  Object.defineProperty(window, "innerWidth", { configurable: true, value: initialInnerWidth });
  window.localStorage.clear();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

const native = (on: boolean) => {
  if (on) (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  else delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
};
const menu = (id: string) => act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: id })); });
let requestId = 700;
function closeRequest(kind: "quit" | "window") {
  const id = ++requestId;
  act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-close-request", { detail: { requestId: id, attempt: 1, kind } })); });
  return id;
}
const answer = (id: number) => host.resolutions.find((item) => item.requestId === id);
const projectMessage = () => screen.getByTestId("local-project-message").textContent ?? "";
const settle = (ms = 40) => act(() => new Promise((resolve) => setTimeout(resolve, ms)));
/** The toolbar's note as shown (its short line). */
const note = () => screen.queryByTestId("toolbar-save-not-kept")?.querySelector('[aria-hidden="true"]')?.textContent ?? null;
const unloadPrevented = () => { const unload = new Event("beforeunload", { cancelable: true }); act(() => { window.dispatchEvent(unload); }); return unload.defaultPrevented; };

async function renderSheet() {
  Object.defineProperty(window, "innerWidth", { configurable: true, value: 1440 });
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  await waitFor(() => expect(session.model.model?.project.id).toBe(fixture.basis_model.project.id));
  fireEvent.click(screen.getByTestId("layout-mode-grid"));
  fireEvent.click(screen.getByTestId("entity-grid-type-run-sheet"));
  await screen.findByTestId("run-sheet");
  fireEvent.change(screen.getByLabelText("Run sheet source"), { target: { value: "invented run-sheet source" } });
}
const cell = (row: string, column: string) => screen.getByTestId(`run-sheet-cell-${row}-${column}`);
const status = (row: string) => screen.getByTestId(`run-sheet-row-${row}`).getAttribute("data-status");
function type(row: string, column: string, text: string) {
  const target = cell(row, column);
  act(() => target.focus());
  fireEvent.keyDown(target, { key: text[0] });
  const input = within(target).getByRole("textbox");
  fireEvent.change(input, { target: { value: text } });
  fireEvent.keyDown(input, { key: "Tab" });
}
function code(row: string, column: "kind" | "support", key: string) {
  act(() => cell(row, column).focus());
  fireEvent.keyDown(cell(row, column), { key });
}
function addRow(): string {
  fireEvent.click(screen.getByTestId("run-sheet-add-row"));
  return screen.getAllByTestId(/^run-sheet-row-r\d+$/).at(-1)!.dataset.testid!.replace("run-sheet-row-", "");
}
/** Text typed into a cell, its editor left open (not committed). */
function typeWithoutCommitting(text: string, rowKey?: string) {
  const row = rowKey ?? addRow();
  const target = cell(row, "dx");
  act(() => target.focus());
  fireEvent.keyDown(target, { key: text[0] });
  const input = within(target).getByRole("textbox");
  fireEvent.change(input, { target: { value: text } });
  return { row, input };
}
function typeChain() {
  code("r1", "kind", "f");
  type("r1", "node", "node:E");
  const r2 = addRow();
  type(r2, "dx", "3"); type(r2, "od", "0.1143"); type(r2, "wall", "0.00602"); type(r2, "material", "material:steel"); type(r2, "orientation", "0 0 1");
  const r3 = addRow();
  type(r3, "dy", "2"); code(r3, "support", "a"); type(r3, "restraints", "*");
  return [r2, r3] as const;
}
async function queueRows() {
  await waitFor(() => expect(screen.getByTestId("run-sheet-queue")).toBeEnabled());
  fireEvent.click(screen.getByTestId("run-sheet-queue"));
  await waitFor(() => expect(screen.getByTestId("run-sheet-live")).toHaveTextContent(/Queued rows/));
}
const batchArticle = (batchId: string) => screen.getByText(batchId, { selector: "h4" }).closest("article")!;
async function previewAndApply(batchId: string) {
  fireEvent.click(screen.getByTestId("workspace-review"));
  fireEvent.click(within(batchArticle(batchId)).getByRole("button", { name: "Validate batch" }));
  await waitFor(() => expect(within(batchArticle(batchId)).getAllByText(/Temporary step/).length).toBeGreaterThan(0));
  fireEvent.click(within(batchArticle(batchId)).getByRole("button", { name: "Apply entire batch" }));
  await waitFor(() => expect(screen.getByTestId("batch-review-message")).toHaveTextContent("Batch applied once."));
  fireEvent.click(screen.getByTestId("stage-tab-model-tree"));
}
/** A change of node:A's y, queued for review (a record a reopen queues again). */
function coordinateIntent(sequence: number, model: PreviewModel = session.model.model!): EditorOperationIntent {
  const node = model.nodes.find((candidate) => candidate.id === "node:A")!;
  const column: GridColumn = { key: "y", label: "Y", fieldPath: "position.y", objectType: "Node", changeKind: "set_field", dimension: "length", sourceNote: "entered coordinate", unit: () => "m", value: () => String(node.position.y) };
  return buildGridOperationIntent({ column, model, row: { id: node.id, label: node.label, type: "node", raw: node, searchText: "" } as never, sequence, value: String(sequence + 10), interaction: "cell" });
}
const queueChange = (sequence = 1) => act(() => { session.operations.handleQueueEditorIntent(coordinateIntent(sequence)); });
async function applyEdit(sequence = 40) {
  queueChange(sequence);
  const intent = session.operations.editorIntents.at(-1)!;
  await act(async () => { await session.operations.handleApplyIntent(intent); });
  await waitFor(() => expect(session.project.modelEdited).toBe(true));
}
async function save() {
  native(true);
  await act(async () => { await session.project.handleSaveProject(); });
}
/** An agent's proposal: a batch the embedded agent registers. */
const agentBatch = (id: string, sequence: number) => ({
  batch_id: id,
  operations: [{ ...coordinateIntent(sequence), author_type: "agent" as const, source: { source_ref: `agent:turn-${sequence}`, source_channel: "embedded_agent", source_role: "agent" } }]
});

describe("10, rule 2: work being handed over to the queue makes the session busy; nothing counts it twice or not at all", () => {
  it("rows Queue rows took, while the batch is checked: Quit gets the busy question, Open does not start, a reload asks; once registered, the queue holds them and Quit asks about them", async () => {
    const held = deferred<Awaited<ReturnType<typeof batchService.validateOperationBatch>>>();
    const realValidate = batchService.validateOperationBatch;
    const validate = vi.spyOn(batchService, "validateOperationBatch").mockImplementationOnce(() => held.promise);
    await renderSheet();
    typeChain();
    await waitFor(() => expect(screen.getByTestId("run-sheet-queue")).toBeEnabled());
    fireEvent.click(screen.getByTestId("run-sheet-queue"));
    await waitFor(() => expect(store.current().rows.some((row) => row.pending !== null && row.pending.registrationKey === null)).toBe(true));
    expect(session.project.handOvers.active()).toBe(true);
    expect(unloadPrevented()).toBe(true);
    native(true);
    menu("file.open-local");
    await waitFor(() => expect(projectMessage()).toBe("Not opened: a change is still being added to the review queue or applied to the working model; nothing was replaced. Try again once it is in the queue or the model."));
    expect(invokeMock.mock.calls.some(([command]) => command === "open_local_project")).toBe(false);
    const id = closeRequest("quit");
    expect(await screen.findByTestId("quit-while-busy-prompt")).toHaveAccessibleName("A change is still being added to the review queue or applied to the working model");
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
    // Registered: the busy question closes as Keep waiting, and the quit says to ask again. (The engine's
    // own answer is read in the browser preview, whose engine this fixture uses.)
    native(false);
    const outcome = await realValidate(...(validate.mock.calls[0] as Parameters<typeof realValidate>));
    native(true);
    await act(async () => { held.resolve(outcome); });
    await waitFor(() => expect(session.operations.queuedBatches).toHaveLength(1));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(screen.queryByTestId("quit-while-busy-prompt")).not.toBeInTheDocument();
    expect(projectMessage()).toBe("Not quit: the change is no longer being added to the review queue or applied to the working model; nothing was closed. Quit again to be asked about what is at stake.");
    const members = session.operations.queuedBatches[0].batch.operations.length;
    expect(note()).toBe(`${members} queued change${members === 1 ? "" : "s"} not in the model`);
    const again = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toBeInTheDocument();
    expect(screen.queryByTestId("unsaved-changes-rows")).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(again)).toEqual({ requestId: again, proceed: false }));
  }, 60_000);

  it("rows Queue rows took, and the run sheet closed while the engine checks them: refused, they are not queued, and the review queue says why", async () => {
    const held = deferred<Awaited<ReturnType<typeof batchService.validateOperationBatch>>>();
    vi.spyOn(batchService, "validateOperationBatch").mockImplementationOnce(() => held.promise);
    await renderSheet();
    typeChain();
    await waitFor(() => expect(screen.getByTestId("run-sheet-queue")).toBeEnabled());
    fireEvent.click(screen.getByTestId("run-sheet-queue"));
    await waitFor(() => expect(store.current().rows.some((row) => row.pending !== null && row.pending.registrationKey === null)).toBe(true));
    fireEvent.click(screen.getByTestId("entity-grid-type-nodes"));
    await waitFor(() => expect(screen.queryByTestId("run-sheet")).not.toBeInTheDocument());
    expect(session.project.handOvers.active()).toBe(true);
    await act(async () => { held.resolve({ validation: { batch_validation_status: "failed" }, diagnostics: [], operation_outcomes: [] } as never); });
    await waitFor(() => expect(session.project.handOvers.active()).toBe(false));
    expect(session.operations.queuedBatches).toHaveLength(0);
    expect(session.operations.operationMessage).toBe("Not queued: the run sheet's rows: Queue refused by the engine. The model was not changed.");
  }, 60_000);

  it("a batch whose registration is in flight (an agent's proposal while the model's hash is computed): the session is busy, and a save waits for it and writes it", async () => {
    await renderSheet();
    const real = hashService.computeModelHash;
    const held = deferred<Awaited<ReturnType<typeof real>>>();
    let hold = false;
    vi.spyOn(hashService, "computeModelHash").mockImplementation((model) => {
      if (!hold) return real(model);
      hold = false;
      return held.promise;
    });
    let registered: Promise<boolean> | null = null;
    const basis = session.model.model!;
    act(() => { hold = true; registered = session.operations.handleQueueOperationBatch(agentBatch("batch:agent-in-flight", 90)); });
    expect(session.operations.queuedBatches).toHaveLength(0);
    expect(session.project.handOvers.active()).toBe(true);
    expect(unloadPrevented()).toBe(true);
    native(true);
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = session.project.handleSaveProject() as Promise<void>; });
    await settle();
    // The save waits for the hand-over: nothing is written yet.
    expect(host.saves).toHaveLength(0);
    await act(async () => { held.resolve(await real(basis)); await registered; await saving; });
    expect(session.operations.queuedBatches).toHaveLength(1);
    expect(host.saves).toHaveLength(1);
    expect(host.saves[0]).toHaveLength(1);
    expect(note()).toBe("1 queued change not in the model");
  }, 30_000);
});

describe("11: a cell being typed counts on any row", () => {
  it("Redo while a cell editor is open on a row Undo returned to draft: the row is applied again, and Quit asks about the typed value", async () => {
    await renderSheet();
    const [r2] = typeChain();
    await queueRows();
    await previewAndApply("batch:run-sheet-sheet-1-1");
    await save();
    native(false);
    await waitFor(() => expect(session.project.modelEdited).toBe(false));
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(status(r2)).toBe("draft"));
    typeWithoutCommitting("99.5", r2);
    native(true);
    menu("edit.redo");
    await waitFor(() => expect(status(r2)).toBe("applied"));
    await waitFor(() => expect(session.project.modelEdited).toBe(false));
    expect(store.editing.current?.text).toBe("99.5");
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-edited-rows")).toHaveTextContent("1 applied run sheet row has an edit not applied");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(note()).toBe("1 applied-row edit not applied");
  }, 60_000);
});

describe("12: a save that landed is known as landed, whatever the interface did after it", () => {
  it("a selection change while Save first runs, with a queued change only: the quit goes ahead, and nothing says the project was not saved", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    host.pendingSave = deferred();
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(host.saves).toHaveLength(1));
    act(() => { session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: true }));
    expect(projectMessage()).not.toContain("was not saved");
    expect(projectMessage()).not.toContain("unsaved edits");
  }, 30_000);

  it("a selection change while Save first runs, with model edits only: the quit goes ahead", async () => {
    await renderSheet();
    await applyEdit();
    native(true);
    host.pendingSave = deferred();
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(host.saves).toHaveLength(1));
    act(() => { session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: true }));
    expect(projectMessage()).not.toContain("was not saved");
  }, 30_000);

  it("a model edit applied while Save first runs: the quit does not go ahead, and says work was entered while the save ran", async () => {
    await renderSheet();
    await applyEdit(40);
    queueChange(41);
    native(true);
    host.pendingSave = deferred();
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(host.saves).toHaveLength(1));
    // A change already in the queue is applied while the save runs (a queueing press now would wait at the
    // gate, C1, and is the F2 case): a model edit entered during the save.
    native(false);
    const intent = session.operations.editorIntents.at(-1)!;
    await act(async () => { await session.operations.handleApplyIntent(intent); });
    native(true);
    await act(async () => { host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(projectMessage()).toContain("Not quit: work was entered while the save ran.");
    expect(projectMessage()).not.toContain("was not saved");
  }, 30_000);

  it("the refusal's sentence names only what is true, for every outcome and every combination of what is kept", () => {
    const works: Array<[string, UnappliedWork]> = [
      ["nothing", NO_UNAPPLIED_WORK],
      ["a queued change", { ...NO_UNAPPLIED_WORK, queuedChanges: 1 }],
      ["a drafted row", { ...NO_UNAPPLIED_WORK, runSheetRows: 1 }],
      ["a refused change", { ...NO_UNAPPLIED_WORK, enterAgainChanges: 1, refused: [{ reason: "R.", count: 1 }] }],
    ];
    for (const outcome of ["cancelled", "not-saved", "not-confirmed"] as const) {
      for (const edited of [false, true]) {
        for (const [label, unapplied] of works) {
          const sentence = unsavedChangesRefusal(outcome, "Not quit", { edited, unapplied });
          expect(sentence.includes("unsaved edits"), `${outcome}, edited ${edited}, ${label}: ${sentence}`).toBe(edited);
          expect(sentence.includes("queued change"), `${outcome}, ${label}`).toBe(unapplied.queuedChanges + unapplied.enterAgainChanges > 0);
          expect(sentence.includes("drafted run sheet row"), `${outcome}, ${label}`).toBe(unapplied.runSheetRows > 0);
        }
      }
    }
    expect(unsavedChangesRefusal("cancelled", "Not opened")).toBe("Not opened: the working model was kept.");
  });
});

describe("13: what the guard reads is current in the same turn the work changed", () => {
  it("a change queued and a reload in the same turn: the browser asks before unloading", async () => {
    await renderSheet();
    const unload = new Event("beforeunload", { cancelable: true });
    act(() => {
      session.operations.handleQueueEditorIntent(coordinateIntent(1));
      window.dispatchEvent(unload);
    });
    expect(unload.defaultPrevented).toBe(true);
  }, 30_000);

  it("an applied change, before the next render: the queue no longer holds it and the model is edited, so a reload still asks", async () => {
    await renderSheet();
    queueChange(1);
    const intent = session.operations.editorIntents.at(-1)!;
    let renderedEdited: boolean | null = null;
    let prevented: boolean | null = null;
    await act(async () => {
      expect((await session.operations.handleApplyIntent(intent)).kind === "applied").toBe(true);
      // Published, not yet rendered: the change has left the queue, and the rendered model is not yet edited.
      renderedEdited = session.project.modelEdited;
      const unload = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(unload);
      prevented = unload.defaultPrevented;
    });
    expect(renderedEdited).toBe(false);
    expect(prevented).toBe(true);
    await waitFor(() => expect(session.project.modelEdited).toBe(true));
  }, 30_000);

  it("a change queued and Open Most Recent in the same turn: the prompt opens, and nothing is read", async () => {
    await renderSheet();
    native(true);
    act(() => {
      session.operations.handleQueueEditorIntent(coordinateIntent(1));
      void session.project.handleOpenProject();
    });
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model");
    expect(invokeMock.mock.calls.some(([command]) => command === "open_local_project")).toBe(false);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
  }, 30_000);

  it("the toolbar's note follows the open editor: typed text saved around is said, and Escape takes it away", async () => {
    await renderSheet();
    const { input } = typeWithoutCommitting("21.75");
    native(true);
    menu("file.save-local");
    await waitFor(() => expect(session.project.projectOperation).toBe("save"));
    expect(screen.getByTestId("toolbar-save-not-kept")).toBeInTheDocument();
    fireEvent.keyDown(input, { key: "Escape" });
    await settle();
    expect(store.work().draftRows).toBe(0);
    expect(screen.queryByTestId("toolbar-save-not-kept")).not.toBeInTheDocument();
  }, 30_000);

  it("after a save whose reply does not show the queued change stored, the toolbar says it is not saved", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command !== "save_local_project") return base(command, args);
      const reply = await base(command, args) as Record<string, unknown>;
      return { ...reply, editor_intents: [], project_envelope_hash: { value: `sha256:${"0".repeat(64)}` } };
    });
    await act(async () => { await session.project.handleSaveProject(); });
    // C (round four): a dispatched save whose reply does not verify says so, never "Saved".
    expect(projectMessage()).toBe("The save's reply could not be verified: PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply's hashes do not match what was written. The store may hold this write; the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.");
    expect(screen.getByTestId("toolbar-save-not-kept")).toBeInTheDocument();
    expect(note()).toBe("1 queued change not in the model");
  }, 30_000);
});

describe("Rule 1: a requeued stored record is a queued change like any other", () => {
  it("reopen with a stored record and requeue it: the note names it, and Quit asks about it", async () => {
    await renderSheet();
    const record = coordinateIntent(3, OTHER);
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) =>
      command === "open_local_project" ? { ...storedEnvelope(OTHER), editor_intents: [record] } : base(command, args));
    native(true);
    menu("file.open-local");
    await waitFor(() => expect(session.model.model?.project.id).toBe(OTHER.project.id));
    await waitFor(() => expect(session.operations.retainedReviewContext).toHaveLength(1));
    expect(note()).toBeNull();
    await act(async () => { expect(await session.operations.handleRequeueRetainedRecord(record, 0)).toBeNull(); });
    await waitFor(() => expect(session.operations.queuedBatches).toHaveLength(1));
    expect(note()).toBe("1 queued change not in the model");
    const quit = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^1 queued change is not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(quit)).toEqual({ requestId: quit, proceed: false }));
  }, 30_000);
});

/** Changes of the run sheet's first row, as a value committed there would make (a sheet update). */
const sheetValue = () => store.update((state) => ({ ...state, rows: state.rows.map((row, index) => index === 0 ? { ...row, edits: { ...row.edits, dx: "4" } } : row) }));
// A queued change no longer arrives while the prompt is open: the single-change sink holds it at the gate
// (C1), as the rule-2 cases below show. Work that is not a change on its way into the queue (a value
// committed in the run sheet) still can, and the prompt shows it before it takes a press.
const ARRIVALS: Array<{ name: string; arrive: () => void; shown: string; carried: boolean }> = [
  { name: "a run sheet value", arrive: sheetValue, shown: "unsaved-changes-rows", carried: false },
];

describe("1: the prompt shows what is at stake as it stands, and takes a press only for what it showed", () => {
  it.each(ARRIVALS.flatMap((arrival) => (["discard", "save"] as const).map((choice) => ({ ...arrival, choice }))))("$name arriving while the prompt is open, then $choice", async ({ arrive, shown, carried, choice }) => {
    await renderSheet();
    await applyEdit();
    native(true);
    const id = closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    expect(screen.queryByTestId(shown)).not.toBeInTheDocument();
    // The work arrives and the button is pressed before the prompt has shown it: the press is not taken.
    act(() => { arrive(); fireEvent.click(screen.getByTestId(`unsaved-changes-${choice}`)); });
    expect(screen.getByTestId("unsaved-changes-prompt")).toBeInTheDocument();
    expect(await screen.findByTestId(shown)).toBeInTheDocument();
    expect(answer(id)).toBeUndefined();
    expect(host.saves).toHaveLength(0);
    await settle();
    // Shown: the same press is taken.
    fireEvent.click(screen.getByTestId(`unsaved-changes-${choice}`));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: true }));
    if (choice === "save") {
      expect(host.saves).toHaveLength(1);
      if (carried) expect(host.saves[0]).toHaveLength(2);
    }
  }, 30_000);

  it.each(["discard", "save"] as const)("rule 2: an agent's proposal submitted while the prompt is open waits at the gate; the prompt is answered for what it showed (%s), the quit does not go on past it, and the proposal is queued after", async (choice) => {
    await renderSheet();
    await applyEdit();
    native(true);
    const id = closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = session.operations.handleQueueOperationBatch(agentBatch("batch:agent-while-open", 8)); });
    await settle();
    expect(session.project.handOvers.active()).toBe(false);
    expect(screen.queryByTestId("unsaved-changes-queued")).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId(`unsaved-changes-${choice}`));
    // The press is taken for what the prompt showed, but the quit does not go on past a submission that
    // waits at the gate (C1): it would be lost unsaid.
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(projectMessage()).toContain("Not quit: a change was submitted while the question was open.");
    // The save wrote what the prompt showed: no record of the proposal, which had not arrived.
    if (choice === "save") expect(JSON.stringify(host.saves[0])).not.toContain("embedded_agent");
    // The question answered and the operation ended, the proposal goes through the gate.
    await act(async () => { expect(await registered).toBe(true); });
    // The registration resolves once the session's live queue holds the batch; the rendered queue read here follows
    // at React's next commit, which the gate's timer turn schedules outside this act (guardRules.test.tsx,
    // RENDERED_FOLLOWS_LIVE). So it is waited for, as exactly this list.
    await waitFor(() => expect(session.operations.queuedBatches.map((entry) => entry.batch.batch_id)).toEqual(["batch:agent-while-open"]));
  }, 30_000);

  it.each(["discard", "save"] as const)("rule 2 (C1): a single change pressed while the prompt is open is held at the sink; the prompt is answered for what it showed (%s), the quit does not go on past it, and the change is queued after", async (choice) => {
    await renderSheet();
    await applyEdit();
    native(true);
    const id = closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    let outcome: string | undefined;
    const held = coordinateIntent(7);
    act(() => { outcome = session.operations.handleQueueEditorIntent(held); });
    expect(outcome).toBe("held");
    await settle();
    expect(session.operations.editorIntents).toHaveLength(0);
    expect(screen.queryByTestId("unsaved-changes-queued")).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId(`unsaved-changes-${choice}`));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(projectMessage()).toContain("Not quit: a change was submitted while the question was open.");
    // The save wrote what the prompt showed: the held change had not arrived.
    if (choice === "save") expect(JSON.stringify(host.saves[0])).not.toContain(held.queue_id);
    // The question answered and the operation ended, the held change is inserted (the model was not replaced).
    await waitFor(() => expect(session.operations.editorIntents).toHaveLength(1));
  }, 30_000);
});

describe("2, rule 1: no memory of earlier writes takes a queued change out of what is asked", () => {
  it("save A verified, then a later write whose reply holds no record: the save says so, and Quit asks about A", async () => {
    await renderSheet();
    queueChange(1);
    await save();
    expect(note()).toBe("1 queued change not in the model");
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) =>
      command === "save_local_project" ? verifiedSaveReply((args.request as { model: PreviewModel }).model, [], "Saved without the queued record.") : base(command, args));
    await act(async () => { await session.project.handleSaveProject(); });
    // Not this write's own (it holds none of the records sent): the third class (PR 644).
    expect(projectMessage()).toBe("The save's reply is not this write's own: the store may hold this write, and the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.");
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^1 queued change is not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
  }, 30_000);

  it("two saved changes moved to batch review as one batch: both are still queued, so Quit asks about two", async () => {
    await renderSheet();
    queueChange(1);
    queueChange(2);
    await save();
    await act(async () => { await session.operations.handleReviewQueuedIntentsAsBatch(); });
    await waitFor(() => expect(session.operations.queuedBatches).toHaveLength(1));
    expect(session.operations.editorIntents).toHaveLength(0);
    expect(note()).toBe("2 queued changes not in the model");
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^2 queued changes are not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
  }, 30_000);

  it("F2: two identical changes are two, saved or not, and the second entered while Save first runs is seen by the comparison at adoption", async () => {
    await renderSheet();
    queueChange(1);
    await save();
    queueChange(1);
    expect(note()).toBe("2 queued changes not in the model");
    native(true);
    host.pendingSave = deferred();
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^2 queued changes are not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    await waitFor(() => expect(host.saves).toHaveLength(2));
    queueChange(1);
    await act(async () => { host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(projectMessage()).toContain("Not quit: work was entered while the save ran.");
    expect(session.operations.editorIntents).toHaveLength(3);
  }, 30_000);
});

describe("3: Save as a new project keeps the queue live", () => {
  const fixtureId = () => fixture.basis_model.project.id;
  function collideOnSave() {
    const stored = { project_id: fixtureId(), project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "rev:stored", saved_state_count: 0 };
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command === "find_local_project") return args.projectId === fixtureId() ? stored : null;
      if (command === "save_local_project" && (args.request as { model: PreviewModel }).model.project.id === fixtureId()) {
        throw `PROJECT-ID-EXISTS: project \`${fixtureId()}\` is already stored; replacing it needs the user's confirmation.`;
      }
      return base(command, args);
    });
  }

  it("a queued batch holding a value only the person enters stays live on the renamed model, its warning stays, and Open asks", async () => {
    await renderSheet();
    const { makeRichIntent } = await import("../rich-authoring/formSupport");
    const sif = makeRichIntent({ object_type: "Component", ref: "component:C-1" }, "set_field", "modifiers.sif_user_value.value", "TBD", 1.5, "Bend SIF");
    await act(async () => { expect(await session.operations.handleQueueOperationBatch({ batch_id: "batch:sif-rename", operations: [sif] })).toBe(true); });
    native(true);
    collideOnSave();
    menu("file.save-local");
    expect(screen.queryByTestId("replace-project-save-as-new-withdraws")).not.toBeInTheDocument();
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(session.model.model!.project.id).toMatch(/:copy-/));
    await waitFor(() => expect(session.project.projectOperation).toBe("save"));
    const [entry] = session.operations.queuedBatches;
    expect(entry.retired).toBeFalsy();
    expect(entry.basisModel.project.id).toBe(session.model.model!.project.id);
    expect(note()).toBe("1 queued change not in the model");
    expect(screen.getByTestId("toolbar-save-not-kept")).toHaveAttribute("title", expect.stringContaining("1 queued change cannot be queued again after reopening"));
    menu("file.open-local");
    expect(await screen.findByTestId("unsaved-changes-enter-again")).toHaveTextContent("the reopen will say: “This stored record writes a value only you enter");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
  }, 30_000);

  it("a batch bound to the old model's hash: the copy dialog says so first, the save says it was withdrawn, the note says so while its entry shows, and a later quit does not count it", async () => {
    await renderSheet();
    const hash = await hashService.computeModelHash(session.model.model!);
    await act(async () => { expect(await session.operations.handleQueueOperationBatch({ batch_id: "batch:generated-plan", operations: [coordinateIntent(30)], source_model_hash: hash!.value })).toBe(true); });
    native(true);
    collideOnSave();
    menu("file.save-local");
    expect(await screen.findByTestId("replace-project-save-as-new-withdraws")).toHaveTextContent("batch:generated-plan");
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(session.model.model!.project.id).toMatch(/:copy-/));
    await waitFor(() => expect(session.project.projectOperation).toBe("save"));
    expect(projectMessage()).toContain("Withdrawn when the project was saved as a new project: queued batch batch:generated-plan, prepared on the old project's model; prepare it again.");
    expect(session.operations.queuedBatches[0].retired).toBeTruthy();
    expect(note()).toBe("1 batch withdrawn");
    expect(screen.getByTestId("toolbar-save-not-kept")).toHaveAttribute("title", expect.stringContaining("queued batch batch:generated-plan"));
    const id = closeRequest("quit");
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: true }));
  }, 30_000);
});

describe("5: focus after a prompt closes goes to the opener, else what replaced it, else the main region; never the body", () => {
  it("the opener still connected: Escape returns focus to it", async () => {
    await renderSheet();
    await applyEdit();
    fireEvent.click(screen.getByTestId("stage-tab-model-tree"));
    native(true);
    const opener = screen.getByTestId("run-sheet-add-row");
    act(() => opener.focus());
    const id = closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    await waitFor(() => expect(opener).toHaveFocus());
  }, 30_000);

  it("a cell editor the prompt replaced (it commits on losing focus): Escape returns focus to its cell", async () => {
    await renderSheet();
    const { row, input } = typeWithoutCommitting("21.75");
    expect(input).toHaveFocus();
    native(true);
    const id = closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    await waitFor(() => expect(document.activeElement).not.toBe(document.body));
    expect(cell(row, "dx").contains(document.activeElement)).toBe(true);
  }, 30_000);

  it("the quit-while-busy prompt: Keep waiting returns focus to its opener, not the body", async () => {
    await renderSheet();
    queueChange(1);
    fireEvent.click(screen.getByTestId("stage-tab-model-tree"));
    native(true);
    const opener = screen.getByTestId("run-sheet-add-row");
    act(() => opener.focus());
    host.pendingSave = deferred();
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(host.saves).toHaveLength(1));
    await waitFor(() => expect(opener).toHaveFocus());
    act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-close-request", { detail: { requestId: id, attempt: 2, kind: "quit" } })); });
    expect(await screen.findByTestId("quit-while-busy-detail")).toHaveTextContent("work not saved is lost");
    fireEvent.click(screen.getByTestId("quit-while-busy-wait"));
    await waitFor(() => expect(screen.queryByTestId("quit-while-busy-prompt")).not.toBeInTheDocument());
    await waitFor(() => expect(opener).toHaveFocus());
    await act(async () => { host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: true }));
  }, 30_000);
});
