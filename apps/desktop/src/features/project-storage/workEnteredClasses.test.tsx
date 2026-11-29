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

// DEL-07-11 REQ-006, AC-006, VER-006, by class of failure (round 3 of PR 631's review): every piece of
// entered work is counted by exactly one of the run sheet and the review queue, from the moment it is
// entered until it is in the model, whatever produced it; a cell being typed counts on any row; a save
// that landed is known as landed whatever the interface did after it; and what the guard reads is
// current in the same turn the work changed. The mounted application, the run sheet's invented fixture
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

describe("10: entered work is counted by exactly one of the run sheet and the queue, until it is in the model", () => {
  it("rows Queue rows took, while the batch is checked: the sheet counts them, the queue does not; once registered, the queue does and the sheet does not", async () => {
    const held = deferred<Awaited<ReturnType<typeof batchService.validateOperationBatch>>>();
    const realValidate = batchService.validateOperationBatch;
    const validate = vi.spyOn(batchService, "validateOperationBatch").mockImplementationOnce(() => held.promise);
    await renderSheet();
    typeChain();
    await waitFor(() => expect(screen.getByTestId("run-sheet-queue")).toBeEnabled());
    fireEvent.click(screen.getByTestId("run-sheet-queue"));
    await waitFor(() => expect(store.current().rows.some((row) => row.pending !== null && row.pending.registrationKey === null)).toBe(true));
    // Being checked: the sheet's, and only the sheet's.
    expect(unloadPrevented()).toBe(true);
    native(true);
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-rows")).toHaveTextContent("3 drafted run sheet rows are not queued");
    expect(screen.queryByTestId("unsaved-changes-queued")).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    native(false);
    expect(note()).toBe("3 drafted rows not queued");
    // Checked and registered: the queue's, and only the queue's.
    await act(async () => { held.resolve(await realValidate(...(validate.mock.calls[0] as Parameters<typeof realValidate>))); });
    await waitFor(() => expect(session.operations.queuedBatches).toHaveLength(1));
    const members = session.operations.queuedBatches[0].batch.operations.length;
    await waitFor(() => expect(note()).toBe(`${members} queued change${members === 1 ? "" : "s"} not saved`));
  }, 60_000);

  it("a batch whose registration is in flight (an agent's proposal while the model's hash is computed) is at stake from the moment it is proposed", async () => {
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
    expect(unloadPrevented()).toBe(true);
    native(true);
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not saved");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(note()).toBe("1 queued change not saved");
    await act(async () => { held.resolve(await real(basis)); await registered; });
    expect(session.operations.queuedBatches).toHaveLength(1);
    // Registered: still one queued change, not two.
    expect(note()).toBe("1 queued change not saved");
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
    native(true);
    host.pendingSave = deferred();
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(host.saves).toHaveLength(1));
    native(false);
    await applyEdit(41);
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
      ["a refused change", { ...NO_UNAPPLIED_WORK, enterAgainChanges: 1, refused: [{ reason: "R.", count: 1, unsaved: 0 }] }],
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

  it("a change queued and Open Most Recent in the same turn: the prompt opens, and nothing is read", async () => {
    await renderSheet();
    native(true);
    act(() => {
      session.operations.handleQueueEditorIntent(coordinateIntent(1));
      void session.project.handleOpenProject();
    });
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not saved");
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
    expect(projectMessage()).toContain("1 queued change not confirmed saved");
    expect(screen.getByTestId("toolbar-save-not-kept")).toBeInTheDocument();
    expect(note()).toBe("1 queued change not saved");
  }, 30_000);
});

describe("What the store is known to hold: a requeued stored record is that record", () => {
  it("reopen with a stored record and requeue it: no note and no prompt; queue a second, different change: asked about one", async () => {
    await renderSheet();
    const record = coordinateIntent(3, OTHER);
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) =>
      command === "open_local_project" ? { ...storedEnvelope(OTHER), editor_intents: [record] } : base(command, args));
    native(true);
    menu("file.open-local");
    await waitFor(() => expect(session.model.model?.project.id).toBe(OTHER.project.id));
    await waitFor(() => expect(session.operations.retainedReviewContext).toHaveLength(1));
    await act(async () => { expect(await session.operations.handleRequeueRetainedRecord(record, 0)).toBeNull(); });
    await waitFor(() => expect(session.operations.queuedBatches).toHaveLength(1));
    expect(note()).toBeNull();
    expect(screen.queryByTestId("toolbar-save-not-kept")).not.toBeInTheDocument();
    const quit = closeRequest("quit");
    await waitFor(() => expect(answer(quit)).toEqual({ requestId: quit, proceed: true }));
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
    queueChange(5);
    expect(note()).toBe("1 queued change not saved");
    const again = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^1 queued change is not saved\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(again)).toEqual({ requestId: again, proceed: false }));
  }, 30_000);

  it("the requeued member counts again once a later write no longer holds its record", async () => {
    await renderSheet();
    const record = coordinateIntent(3, OTHER);
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command === "open_local_project") return { ...storedEnvelope(OTHER), editor_intents: [record] };
      if (command === "save_local_project") return verifiedSaveReply((args.request as { model: PreviewModel }).model, [], "Saved without the stored records.");
      return base(command, args);
    });
    native(true);
    menu("file.open-local");
    await waitFor(() => expect(session.operations.retainedReviewContext).toHaveLength(1));
    await act(async () => { await session.operations.handleRequeueRetainedRecord(record, 0); });
    await waitFor(() => expect(session.operations.queuedBatches).toHaveLength(1));
    expect(note()).toBeNull();
    await act(async () => { await session.project.handleSaveProject(); });
    expect(note()).toBe("1 queued change not saved");
  }, 30_000);
});
