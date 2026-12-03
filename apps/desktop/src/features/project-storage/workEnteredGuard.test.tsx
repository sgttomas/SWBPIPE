import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import fixtureJson from "../../../../../fixtures/model_operations/run_sheet_authoring.json";
import mbfRepliesJson from "../../../../../fixtures/caepipe_mbf/invented/desktop_import/import_replies.json";
import { App } from "../../App";
import * as previewService from "../../services/previewService";
import type { EditorOperationIntent, PreviewModel } from "../../types";
import * as workspace from "../workspace/workspaceSession";
import * as sheetStore from "../model-tree/runSheet/runSheetStore";
import { RUN_SHEET_TIMING } from "../model-tree/runSheet/RunSheet";
import { buildGridOperationIntent, type GridColumn } from "../workspace/table/modelTableAdapter";
import { makeRichIntent } from "../rich-authoring/formSupport";
import { useModelledVisibility } from "../../test-support/modelledVisibility";
import { computeModelHash } from "../../services/hashService";
import { deferred, installWorkLossHost, storedEnvelope, type WorkLossHost } from "../../test-support/workLossHost";
import { PROGRESS_WORDS } from "../workspace/outcomeWords";

// DEL-07-11 REQ-006, AC-006, VER-006: no entered work is lost without the person having been
// asked. The prompt opens for every replacing command and window close while anything is at stake
// (unsaved edits, queued changes, run sheet work of every kind); and work entered after the person
// decided (while a save, an open or a create is pending) is never discarded by that decision.
// The mounted application, the run sheet's invented fixture model and a native host whose replies
// the test can hold back.

useModelledVisibility();
const fixture = fixtureJson as unknown as { basis_model: PreviewModel };
const OTHER = (() => { const other = structuredClone(fixture.basis_model); other.project.id = "project:invented-other"; other.project.name = "Invented other system"; return other; })();
const STATE = {
  project_id: fixture.basis_model.project.id, state_id: `state:${"1".repeat(32)}`, state_name: "Basis", state_kind: "as_designed",
  created_at: "2026-10-24T10:00:01.000Z", parent_state_id: null, model_hash: `sha256:${"c".repeat(64)}`, record_hash: "r1",
  labels_updated_at: "2026-10-24T10:00:01.000Z", child_state_ids: [], analysis_status: ["HUMAN_REVIEW_REQUIRED"], notes: [], tags: [], assumptions: []
};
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
let requestId = 100;
function closeRequest(kind: "quit" | "window") {
  const id = ++requestId;
  act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-close-request", { detail: { requestId: id, attempt: 1, kind } })); });
  return id;
}
const answer = (id: number) => host.resolutions.find((item) => item.requestId === id);
const projectMessage = () => screen.getByTestId("local-project-message").textContent ?? "";
const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 30)));

async function renderSheet() {
  Object.defineProperty(window, "innerWidth", { configurable: true, value: 1440 });
  render(<App />);
  await screen.findByTestId("desktop-preview-shell");
  await waitFor(() => expect(session.model.model?.project.id).toBe(fixture.basis_model.project.id));
  toSheet();
  await screen.findByTestId("run-sheet");
  fireEvent.change(screen.getByLabelText("Run sheet source"), { target: { value: "invented run-sheet source" } });
}
function toSheet() {
  fireEvent.click(screen.getByTestId("layout-mode-grid"));
  fireEvent.click(screen.getByTestId("entity-grid-type-run-sheet"));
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
/** A value typed into a new row's dX cell, its editor left open (not committed). */
function typeWithoutCommitting(text = "21.75") {
  const row = addRow();
  const target = cell(row, "dx");
  act(() => target.focus());
  fireEvent.keyDown(target, { key: text[0] });
  fireEvent.change(within(target).getByRole("textbox"), { target: { value: text } });
  return row;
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
function coordinateIntent(sequence: number): EditorOperationIntent {
  const model = session.model.model!;
  const node = model.nodes.find((candidate) => candidate.id === "node:A")!;
  const column: GridColumn = { key: "y", label: "Y", fieldPath: "position.y", objectType: "Node", changeKind: "set_field", dimension: "length", sourceNote: "entered coordinate", unit: () => "m", value: () => String(node.position.y) };
  return buildGridOperationIntent({ column, model, row: { id: node.id, label: node.label, type: "node", raw: node, searchText: "" } as never, sequence, value: String(sequence + 10), interaction: "cell" });
}
const queueChange = (sequence = 1) => act(() => { session.operations.handleQueueEditorIntent(coordinateIntent(sequence)); });
/** A change that writes a value only the person enters: its stored record cannot be queued again. */
const queueEnterAgain = () => act(() => { session.operations.handleQueueEditorIntent(makeRichIntent({ object_type: "Component", ref: "component:C-1" }, "set_field", "modifiers.sif_user_value.value", "TBD", 1.5, "Bend SIF")); });
async function applyEdit() {
  queueChange(40);
  const intent = session.operations.editorIntents.at(-1)!;
  await act(async () => { await session.operations.handleApplyIntent(intent); });
  await waitFor(() => expect(session.project.modelEdited).toBe(true));
}
async function save() {
  native(true);
  await act(async () => { await session.project.handleSaveProject(); });
}
const drafted = () => type(addRow(), "dx", "3");
async function restoredByUndo() {
  const [r2] = typeChain();
  await queueRows();
  await previewAndApply("batch:run-sheet-sheet-1-1");
  fireEvent.click(screen.getByTestId("workspace-undo"));
  await waitFor(() => expect(status(r2)).toBe("draft"));
}
async function editedAppliedRow() {
  const [, r3] = typeChain();
  await queueRows();
  await previewAndApply("batch:run-sheet-sheet-1-1");
  fireEvent.click(screen.getByTestId("workspace-undo"));
  await waitFor(() => expect(status(r3)).toBe("draft"));
  type(r3, "label", "Field change");
  fireEvent.click(screen.getByTestId("workspace-redo"));
  await waitFor(() => expect(status(r3)).toBe("applied"));
  await save();
  native(false);
  await waitFor(() => expect(session.project.modelEdited).toBe(false));
}

type Prepared = { texts: RegExp[]; save: boolean };
const STATES: Array<{ name: string; prepare: () => Promise<Prepared> | Prepared }> = [
  { name: "unsaved edits", prepare: async () => { await applyEdit(); return { texts: [/edits since the last save are not saved/], save: true }; } },
  { name: "a queued change unsaved", prepare: () => { queueChange(); return { texts: [/1 queued change is not in the model\. A save keeps it/], save: true }; } },
  { name: "a queued change saved whose value must be entered again", prepare: async () => { queueEnterAgain(); await save(); native(false); return { texts: [/1 queued change cannot be queued again after reopening; the reopen will say: “This stored record writes a value only you enter/, /Enter the value again in the component inspector\.” A save keeps only its record\. Cancel to go back to it in the review queue and validate it there\./], save: true }; } },
  { name: "a drafted row", prepare: () => { drafted(); return { texts: [/1 drafted run sheet row is not queued, so no save keeps it\. Cancel to go back and queue it/], save: false }; } },
  { name: "rows restored by Undo", prepare: async () => { await restoredByUndo(); return { texts: [/3 drafted run sheet rows are not queued/], save: false }; } },
  { name: "an edited applied row", prepare: async () => { await editedAppliedRow(); return { texts: [/1 applied run sheet row has an edit not applied\. The sheet cannot queue it, so no save keeps it/], save: false }; } },
  { name: "a cell being typed", prepare: () => { typeWithoutCommitting(); return { texts: [/1 drafted run sheet row is not queued/], save: false }; } },
  { name: "unsaved edits, a queued change and a drafted row", prepare: async () => { await applyEdit(); queueChange(2); drafted(); return { texts: [/edits since the last save/, /1 queued change is not in the model/, /1 drafted run sheet row/], save: true }; } },
];

const ENTRY_POINTS: Array<{ name: string; start: () => Promise<number | null> | number | null }> = [
  { name: "Open Most Recent Local Project", start: () => { menu("file.open-local"); return null; } },
  { name: "Open Model Document", start: () => { menu("file.open-model"); return null; } },
  { name: "New Blank", start: () => { menu("file.new-blank"); return null; } },
  { name: "the blank load and reference model", start: () => { act(() => { session.project.requestBlankProject("load_state"); }); return null; } },
  { name: "Open State", start: () => { act(() => { void session.project.history.openState(STATE.state_id); }); return null; } },
  { name: "native Quit", start: () => closeRequest("quit") },
  { name: "window close", start: () => closeRequest("window") },
  { name: "a saved project's row", start: async () => { menu("file.list-local"); const row = await screen.findByTestId(`project-saved-open-${OTHER.project.id}`); await waitFor(() => expect(row).toBeEnabled()); fireEvent.click(row); return null; } },
];

describe("VER-006: every replacing command and window close, in every state with work at stake", () => {
  it.each(STATES)("$name: the prompt opens with Cancel focused, names what is at stake, and Escape keeps everything", async ({ prepare }) => {
    await renderSheet();
    host.states = [STATE];
    const expected = await prepare();
    native(true);
    await act(async () => { await session.project.history.refreshStates(); });
    // The sheet's entered values, a cell's open editor counted with its row: the editor commits what it holds when
    // it loses focus, which keeps the value (no loss), so typed text moving into the row is the same work.
    const sheetRows = () => {
      const editing = (store as { editing?: { current: { rowKey: string; column: string; text: string } | null } }).editing?.current ?? null;
      return JSON.stringify(store.current().rows.map((row) => ({ key: row.key, values: { ...row.restored, ...row.edits, ...(editing?.rowKey === row.key ? { [editing.column]: editing.text } : {}) } })));
    };
    const before = { edited: session.project.modelEdited, rows: sheetRows(), queued: session.operations.editorIntents.length, project: session.model.model!.project.id };
    for (const entry of ENTRY_POINTS) {
      const id = await entry.start();
      const prompt = await screen.findByTestId("unsaved-changes-prompt");
      expect(screen.getByTestId("unsaved-changes-cancel"), entry.name).toHaveFocus();
      for (const text of expected.texts) expect(prompt.textContent, `${entry.name}: ${text}`).toMatch(text);
      expect(Boolean(screen.queryByTestId("unsaved-changes-save")), entry.name).toBe(expected.save);
      fireEvent.keyDown(window, { key: "Escape" });
      await waitFor(() => expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument());
      if (id !== null) await waitFor(() => expect(answer(id), entry.name).toEqual({ requestId: id, proceed: false }));
      expect(session.model.model!.project.id, entry.name).toBe(before.project);
      expect(session.project.modelEdited, entry.name).toBe(before.edited);
      expect(session.operations.editorIntents.length, entry.name).toBe(before.queued);
      expect(sheetRows(), entry.name).toBe(before.rows);
    }
    expect(invokeMock.mock.calls.some(([command]) => ["open_local_project", "open_model_document_file", "read_model_state", "create_local_project"].includes(command as string))).toBe(false);
    native(false);
    const unload = new Event("beforeunload", { cancelable: true });
    act(() => { window.dispatchEvent(unload); });
    expect(unload.defaultPrevented).toBe(true);
  }, 60_000);

  it.each(ENTRY_POINTS)("$name: Discard goes ahead and gives up the queued change", async ({ name, start }) => {
    await renderSheet();
    host.states = [STATE];
    queueChange();
    native(true);
    await act(async () => { await session.project.history.refreshStates(); });
    host.pendingState = deferred();
    host.document = { outcome: "cancelled" };
    const id = await start();
    fireEvent.click(await screen.findByTestId("unsaved-changes-discard"));
    if (id !== null) await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: true }));
    else if (name.includes("Open Most Recent") || name.includes("row")) await waitFor(() => expect(session.model.model!.project.id).toBe(OTHER.project.id));
    else if (name.includes("Model Document")) await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "open_model_document_file")).toBe(true));
    else if (name.includes("Open State")) await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "read_model_state")).toBe(true));
    else expect(await screen.findByTestId("project-units-dialog")).toBeInTheDocument();
  }, 30_000);

  it.each([
    { name: "unsaved edits", prepare: applyEdit, proceeds: true },
    { name: "a queued change", prepare: async () => queueChange(), proceeds: true },
    { name: "a queued change whose value must be entered again", prepare: async () => queueEnterAgain(), proceeds: true },
  ])("Save first with $name: the save keeps it, then the quit goes ahead", async ({ prepare, proceeds }) => {
    await renderSheet();
    await prepare();
    native(true);
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: proceeds }));
    expect(host.saves).toHaveLength(1);
  }, 30_000);

  it("rule 1: a queued change saved and confirmed is still asked about, for as long as it is queued", async () => {
    await renderSheet();
    queueChange();
    await save();
    expect(projectMessage()).toContain("1 queued change saved with the project as a record to queue again after reopening");
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model.");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
  }, 30_000);
});


// The two routes that reach the guard through another dialog (autosave recovery, MBF adoption), and on
// every route the effect of each choice: Discard and Save first go ahead and replace (or close), Save
// first only after its save, and Cancel keeps everything (the matrix above, and below for the two).
const mbfReplies = mbfRepliesJson as { replies: Record<string, string> };
const MBF_ADOPTED = JSON.parse(mbfReplies.replies["bound-adopt"]).document.project.id as string;
const AUTOSAVE = { file_name: "auto-1.json", slot: "slot-1", written_unix_millis: 1790000000000, model_hash: `sha256:${"d".repeat(64)}`, byte_count: 2048 };
/** The state Open State reads: the working project's model with node:A moved, under its own hash. */
async function stateRead() {
  const model = structuredClone(fixture.basis_model);
  model.nodes.find((node) => node.id === "node:A")!.position.y = 9;
  const hash = await computeModelHash(model);
  return { state: { ...STATE, model_hash: hash!.value }, record: {}, model, model_document_version: { status: "current" } };
}
/** The commands every route reaches; autosaves are listed only for the recovery route (a listed autosave
 * is offered at once, and the offer holds the other commands). */
async function installRoutes(autosaves: boolean) {
  const read = await stateRead();
  host.states = [read.state];
  host.document = { outcome: "opened", file_name: "invented-other.json", byte_count: 1, schema_status: "current", document: structuredClone(OTHER) };
  let epoch = 0;
  const base = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case "get_autosave_settings": return { settings: { autosave_minutes: 5, backup_folder: null, backup_keep: null }, source: "default", status: null };
      case "list_project_autosaves": return { outcome: "listed", entries: autosaves ? [AUTOSAVE] : [], not_listed: 0 };
      case "read_project_autosave": return { outcome: "read", ...AUTOSAVE, document: structuredClone(OTHER) };
      case "cancel_mbf_import": return { cancelled: 0, too_late: 0, epoch: ++epoch, retirement_id: args.retirementId };
      case "open_mbf_import": return JSON.parse(mbfReplies.replies["bound-open"]);
      case "adopt_mbf_import": return JSON.parse(mbfReplies.replies["bound-adopt"]);
      case "read_model_state": return structuredClone(read);
      default: return base(command, args);
    }
  });
}
const createBlank = async () => { fireEvent.click(await screen.findByTestId("project-units-create")); };
const ROUTES: Array<{ name: string; start: () => Promise<number | null> | number | null; effect: (id: number | null) => Promise<void> }> = [
  { name: "Open Most Recent Local Project", start: () => { menu("file.open-local"); return null; }, effect: async () => { await waitFor(() => expect(session.model.model!.project.id).toBe(OTHER.project.id)); } },
  { name: "Open Model Document", start: () => { menu("file.open-model"); return null; }, effect: async () => { await waitFor(() => expect(session.model.model!.project.id).toBe(OTHER.project.id)); } },
  { name: "New Blank", start: () => { menu("file.new-blank"); return null; }, effect: async () => { await createBlank(); await waitFor(() => expect(session.model.model!.nodes).toHaveLength(0)); } },
  { name: "the blank load and reference model", start: () => { act(() => { session.project.requestBlankProject("load_state"); }); return null; }, effect: async () => { await createBlank(); await waitFor(() => expect(session.model.model!.project.id).not.toBe(fixture.basis_model.project.id)); } },
  { name: "Open State", start: () => { act(() => { void session.project.history.openState(STATE.state_id); }); return null; }, effect: async () => { await waitFor(() => expect(session.model.model!.nodes.find((node) => node.id === "node:A")!.position.y).toBe(9)); } },
  { name: "native Quit", start: () => closeRequest("quit"), effect: async (id) => { await waitFor(() => expect(answer(id!)).toEqual({ requestId: id, proceed: true })); } },
  { name: "window close", start: () => closeRequest("window"), effect: async (id) => { await waitFor(() => expect(answer(id!)).toEqual({ requestId: id, proceed: true })); } },
  { name: "a saved project's row", start: async () => { menu("file.list-local"); const row = await screen.findByTestId(`project-saved-open-${OTHER.project.id}`); await waitFor(() => expect(row).toBeEnabled()); fireEvent.click(row); return null; }, effect: async () => { await waitFor(() => expect(session.model.model!.project.id).toBe(OTHER.project.id)); } },
  // A listed autosave is offered at once (the offer reads it to describe it); its Open is the route.
  { name: "autosave recovery", start: async () => { if (!screen.queryByTestId("autosave-recovery-open")) { menu("file.list-local"); fireEvent.click(await screen.findByTestId("project-recover-autosave")); } fireEvent.click(await screen.findByTestId("autosave-recovery-open")); return null; }, effect: async () => { await waitFor(() => expect(session.model.model!.project.id).toBe(OTHER.project.id)); } },
  { name: "MBF adoption", start: async () => { menu("file.import-mbf"); const adopt = await screen.findByTestId("mbf-import-adopt"); await waitFor(() => expect(adopt).toBeEnabled()); fireEvent.click(adopt); return null; }, effect: async () => { await waitFor(() => expect(session.model.model!.project.id).toBe(MBF_ADOPTED)); } },
];

describe("VER-006: every route, the effect of each choice (autosave recovery and MBF adoption included)", () => {
  it.each(ROUTES.flatMap((route) => (["discard", "save"] as const).map((choice) => ({ ...route, choice }))))("$name, $choice: the route goes ahead and does what it does", async ({ name, start, effect, choice }) => {
    await renderSheet();
    await installRoutes(name === "autosave recovery");
    queueChange();
    fireEvent.click(screen.getByTestId("stage-tab-model-tree"));
    native(true);
    await act(async () => { await session.project.history.refreshStates(); });
    const id = await start();
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model");
    fireEvent.click(screen.getByTestId(`unsaved-changes-${choice}`));
    await effect(id);
    // Save first saved the queued change before the route went ahead; Discard saved nothing.
    const saves = invokeMock.mock.calls.filter(([command]) => command === "save_local_project");
    expect(saves).toHaveLength(choice === "save" ? 1 : 0);
    if (choice === "save") expect((saves[0][1] as { request: { editor_intents: unknown[] } }).request.editor_intents).toHaveLength(1);
  }, 30_000);

  it.each(ROUTES.filter((route) => route.name === "autosave recovery" || route.name === "MBF adoption"))("$name, Cancel: nothing is read or adopted, and everything is kept", async ({ name, start }) => {
    await renderSheet();
    await installRoutes(name === "autosave recovery");
    queueChange();
    fireEvent.click(screen.getByTestId("stage-tab-model-tree"));
    native(true);
    await start();
    await screen.findByTestId("unsaved-changes-prompt");
    // The recovery offer reads its record to describe it (again once it is shown again); an adoption is
    // the replacing call. Either way the working model and its queue stay.
    const replacing = () => invokeMock.mock.calls.filter(([command]) => command === "adopt_mbf_import").length;
    const before = replacing();
    expect(screen.getByTestId("unsaved-changes-cancel")).toHaveFocus();
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument());
    await settle();
    expect(replacing()).toBe(before);
    expect(session.model.model!.project.id).toBe(fixture.basis_model.project.id);
    expect(session.operations.editorIntents).toHaveLength(1);
  }, 30_000);
});

describe("1a: work entered while Save first runs is never closed or replaced", () => {
  it("a change queued while the save runs: the quit does not proceed, and says why", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    host.pendingSave = deferred();
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(host.saves).toHaveLength(1));
    queueChange(2);
    await act(async () => { host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(projectMessage()).toContain("Not quit: work was entered while the save ran. It was kept, and nothing was closed or replaced.");
    expect(session.operations.editorIntents).toHaveLength(2);
  }, 30_000);

  it("a run sheet value committed while the save runs: Open Most Recent does not replace the model", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    host.pendingSave = deferred();
    menu("file.open-local");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(host.saves).toHaveLength(1));
    drafted();
    await act(async () => { host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(projectMessage()).toContain("Not opened: work was entered while the save ran."));
    expect(invokeMock.mock.calls.some(([command]) => command === "open_local_project")).toBe(false);
    expect(store.current().rows.some((row) => row.edits.dx === "3")).toBe(true);
  }, 30_000);
});

describe("A: a save chosen in the prompt goes ahead only when its reply was verified", () => {
  it("Save first whose reply cannot be verified, with model edits only: the quit does not go ahead and says so; the model stays Edited", async () => {
    await renderSheet();
    await applyEdit();
    native(true);
    const answerCommand = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command !== "save_local_project") return answerCommand(command, args);
      const reply = await answerCommand(command, args) as Record<string, unknown>;
      return { ...reply, project_envelope_hash: { value: `sha256:${"0".repeat(64)}` } };
    });
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(host.saves).toHaveLength(1);
    // C (round four): the reply's hashes did not verify, so the save could not be confirmed and the store may hold it.
    expect(projectMessage()).toBe("Not quit: the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced. Nothing was closed or replaced, and the working model and its unsaved edits were kept. To see whether it does, open File > Open Local Project… and read when this project was last saved.");
    expect(screen.getByTestId("project-edited")).toHaveTextContent("Edited");
  }, 30_000);
});

describe("1b, 1c: work entered while a replacing command reads is kept, and the command says so", () => {
  async function openWithWorkEntered(enter: () => Promise<void> | void) {
    await renderSheet();
    native(true);
    host.pendingOpen = deferred();
    menu("file.open-local");
    await waitFor(() => expect(session.project.projectOperation).toBe("opening"));
    await enter();
    await act(async () => { host.pendingOpen!.resolve(storedEnvelope(OTHER)); });
    await waitFor(() => expect(session.project.projectBusy).toBe(false));
  }

  it.each([
    ["a run sheet value committed", () => drafted()],
    ["a cell being typed", () => { typeWithoutCommitting("23"); }],
    ["a change queued", () => queueChange(3)],
  ])("%s while the project is read: not opened, and the work is kept", async (_label, enter) => {
    await openWithWorkEntered(enter);
    expect(session.model.model!.project.id).toBe(fixture.basis_model.project.id);
    expect(projectMessage()).toBe("Not opened: work was entered while the most recent local project was being read. The working model and that work were kept.");
    expect(screen.queryByTestId("toolbar-opening-status")).not.toBeInTheDocument();
  }, 30_000);

  it("a model edit while the project is read: not opened, and the status is final (not Opening…)", async () => {
    // A change already queued, applied while the open reads (a queueing press then would wait at the gate,
    // C1, and is the "a change queued" case): the open is asked about first and taken without saving.
    await renderSheet();
    queueChange(40);
    native(true);
    host.pendingOpen = deferred();
    menu("file.open-local");
    fireEvent.click(await screen.findByTestId("unsaved-changes-discard"));
    await waitFor(() => expect(session.project.projectOperation).toBe("opening"));
    native(false);
    const intent = session.operations.editorIntents.at(-1)!;
    await act(async () => { await session.operations.handleApplyIntent(intent); });
    await waitFor(() => expect(session.project.modelEdited).toBe(true));
    native(true);
    await act(async () => { host.pendingOpen!.resolve(storedEnvelope(OTHER)); });
    await waitFor(() => expect(session.project.projectBusy).toBe(false));
    expect(session.model.model!.project.id).toBe(fixture.basis_model.project.id);
    expect(projectMessage()).toContain("Not opened: work was entered while the most recent local project was being read.");
    expect(session.project.projectOperation).not.toBe("opening");
  }, 30_000);

  it("a sheet update that enters no value (a blank row, the header's source) does not stop the open", async () => {
    await openWithWorkEntered(() => {
      addRow();
      fireEvent.change(screen.getByLabelText("Run sheet source"), { target: { value: "another invented source" } });
    });
    await waitFor(() => expect(session.model.model!.project.id).toBe(OTHER.project.id));
  }, 30_000);

  it("Open Model Document: a value committed while the document is read keeps the working model", async () => {
    await renderSheet();
    native(true);
    host.pendingDocument = deferred();
    menu("file.open-model");
    await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "open_model_document_file")).toBe(true));
    drafted();
    await act(async () => { host.pendingDocument!.resolve({ outcome: "opened", file_name: "invented.json", byte_count: 10, schema_status: "current", document: structuredClone(OTHER), warnings: [] }); });
    await waitFor(() => expect(projectMessage()).toBe("Not opened: work was entered while the document was being read. The working model and that work were kept."));
    expect(session.model.model!.project.id).toBe(fixture.basis_model.project.id);
  }, 30_000);

  it("New Blank: a value committed while the blank is created: not opened, the work kept, and said", async () => {
    await renderSheet();
    native(true);
    const created = deferred();
    const answerCommand = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command === "create_local_project") { const reply = await answerCommand(command, args); await created.promise; return reply; }
      return answerCommand(command, args);
    });
    menu("file.new-blank");
    fireEvent.click(await screen.findByTestId("project-units-create"));
    await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "create_local_project")).toBe(true));
    drafted();
    await act(async () => { created.resolve(undefined); });
    await waitFor(() => expect(projectMessage()).toContain("because work was entered while it was being created. This session keeps the working model and that work."));
    expect(session.model.model!.project.id).toBe(fixture.basis_model.project.id);
    expect(store.current().rows.some((row) => row.edits.dx === "3")).toBe(true);
  }, 30_000);

  it("Open State: a change queued while the state is read keeps the working model", async () => {
    await renderSheet();
    host.states = [STATE];
    native(true);
    await act(async () => { await session.project.history.refreshStates(); });
    host.pendingState = deferred();
    let opened: Promise<boolean> = Promise.resolve(false);
    act(() => { opened = session.project.history.openState(STATE.state_id); });
    await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "read_model_state")).toBe(true));
    queueChange(5);
    const model = structuredClone(fixture.basis_model);
    const { computeModelHash } = await import("../../services/hashService");
    const hash = (await computeModelHash(model))!.value;
    await act(async () => { host.pendingState!.resolve({ state: { ...STATE, model_hash: hash }, model }); await opened; });
    expect(await opened).toBe(false);
    expect(session.project.history.historyMessage).toBe("Not opened: work was entered while the state was being read. The working model and that work were kept.");
  }, 30_000);
});

describe("2: what counts as run sheet work, in the mounted application", () => {
  it("a value typed in a new dX cell with the editor still open: Quit asks, and the browser asks before unloading", async () => {
    await renderSheet();
    typeWithoutCommitting("21.75");
    const unload = new Event("beforeunload", { cancelable: true });
    act(() => { window.dispatchEvent(unload); });
    expect(unload.defaultPrevented).toBe(true);
    native(true);
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-rows")).toHaveTextContent("1 drafted run sheet row is not queued");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
  }, 30_000);

  it("rows an Undo returned to draft: a save does not keep them, and Quit after the save still asks", async () => {
    await renderSheet();
    await restoredByUndo();
    await save();
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-rows")).toHaveTextContent("3 drafted run sheet rows are not queued");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
  }, 60_000);

  it("an edit to an applied row: the prompt says the sheet cannot queue it, and offers no save", async () => {
    await renderSheet();
    await editedAppliedRow();
    native(true);
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-edited-rows")).toHaveTextContent("1 applied run sheet row has an edit not applied. The sheet cannot queue it, so no save keeps it.");
    expect(screen.queryByTestId("unsaved-changes-rows")).not.toBeInTheDocument();
    expect(screen.queryByTestId("unsaved-changes-save")).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
  }, 60_000);
});

describe("3: Save as a new project keeps the run sheet", () => {
  it("a drafted row survives Save as a new project, the save says it was not kept, and Quit asks", async () => {
    await renderSheet();
    drafted();
    native(true);
    const fixtureId = fixture.basis_model.project.id;
    const stored = { project_id: fixtureId, project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "rev:stored", saved_state_count: 0 };
    const answerCommand = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command === "find_local_project") return args.projectId === fixtureId ? stored : null;
      if (command === "save_local_project" && (args.request as { model: PreviewModel }).model.project.id === fixtureId) throw `PROJECT-ID-EXISTS: project \`${fixtureId}\` is already stored; replacing it needs the user's confirmation.`;
      return answerCommand(command, args);
    });
    menu("file.save-local");
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(session.model.model!.project.id).toMatch(/:copy-/));
    await waitFor(() => expect(session.project.projectOperation).toBe("save"));
    expect(store.current().rows.some((row) => row.edits.dx === "3")).toBe(true);
    expect(projectMessage()).toContain("Not in this save: 1 drafted run sheet row (queue it to keep it).");
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-rows")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
  }, 30_000);
});

describe("4: what a save says, and where", () => {
  it("4a: beside a drafted row the toolbar says what the save did not keep, for as long as it is true", async () => {
    await renderSheet();
    const row = addRow();
    type(row, "dx", "2.5");
    await save();
    const note = await screen.findByTestId("toolbar-save-not-kept");
    // One short line on screen; the full sentence is its title and its accessible text.
    expect(note.querySelector('[aria-hidden="true"]')).toHaveTextContent(/^1 drafted row not queued$/);
    // The toolbar is no question: it names no Cancel (rule b).
    expect(note).toHaveAttribute("title", "1 drafted run sheet row is not queued, so no save keeps it.");
    expect(within(note).getByText("1 drafted run sheet row is not queued, so no save keeps it.")).toHaveClass("visually-hidden");
    expect(screen.getByTestId("run-sheet")).toBeVisible();
    // Cleared: the row no longer holds a value.
    act(() => cell(row, "dx").focus());
    fireEvent.keyDown(cell(row, "dx"), { key: "Delete" });
    await waitFor(() => expect(screen.queryByTestId("toolbar-save-not-kept")).not.toBeInTheDocument());
  }, 30_000);

  it("4a: an open started from the run sheet says it is opening in the toolbar", async () => {
    await renderSheet();
    native(true);
    host.pendingOpen = deferred();
    menu("file.open-local");
    // S2 (Agent 0): the short word, the open's own sentence as the title.
    expect(await screen.findByTestId("toolbar-opening-status")).toHaveTextContent(PROGRESS_WORDS.open!);
    expect(screen.getByTestId("toolbar-opening-status")).toHaveAttribute("title", "Opening the most recent local project…");
    await act(async () => { host.pendingOpen!.resolve(storedEnvelope(OTHER)); });
    await waitFor(() => expect(screen.queryByTestId("toolbar-opening-status")).not.toBeInTheDocument());
  }, 30_000);

  it("4b: a queued change whose value must be entered again is named in the prompt and the save, and stays at stake after the save", async () => {
    await renderSheet();
    queueEnterAgain();
    native(true);
    let id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-enter-again")).toHaveTextContent("1 queued change cannot be queued again after reopening; the reopen will say: “This stored record writes a value only you enter (a flexibility factor k, a SIF or another component modifier), and its author cannot be verified after reopening. Enter the value again in the component inspector.” A save keeps only its record. Cancel to go back to it in the review queue and validate it there.");
    // The Save button keeps its short label and is described by the paragraph that says what a save does not keep.
    expect(screen.getByTestId("unsaved-changes-save")).toHaveTextContent(/^Save Local Project, then quit$/);
    expect(screen.getByTestId("unsaved-changes-save")).toHaveAccessibleDescription(/cannot be queued again after reopening/);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)?.proceed).toBe(false));
    await act(async () => { await session.project.handleSaveProject(); });
    expect(projectMessage()).toContain("1 queued change saved only as a record the reopen will refuse to queue again; it will say: “This stored record writes a value only you enter (a flexibility factor k, a SIF or another component modifier), and its author cannot be verified after reopening. Enter the value again in the component inspector.”");
    expect(projectMessage()).not.toContain("to queue again after reopening, not as part of the model");
    expect(screen.getByTestId("toolbar-save-not-kept")).toHaveAttribute("title", "1 queued change cannot be queued again after reopening; the reopen will say: “This stored record writes a value only you enter (a flexibility factor k, a SIF or another component modifier), and its author cannot be verified after reopening. Enter the value again in the component inspector.” A save keeps only its record.");
    expect(screen.getByTestId("toolbar-save-not-kept").querySelector('[aria-hidden="true"]')).toHaveTextContent(/^1 queued change not in the model$/);
    id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-enter-again")).toBeInTheDocument();
    // Rule 1: still queued, so still asked about, and a save is still offered (it writes the record again).
    expect(screen.getByTestId("unsaved-changes-save")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)?.proceed).toBe(false));
  }, 30_000);

  it("4c: in the browser preview a save to the page's own store does not silence the reload prompt", async () => {
    await renderSheet();
    queueChange();
    await act(async () => { await session.project.handleSaveProject(); });
    expect(projectMessage()).toContain("Saved local browser-preview project snapshot");
    const unload = new Event("beforeunload", { cancelable: true });
    act(() => { window.dispatchEvent(unload); });
    expect(unload.defaultPrevented).toBe(true);
  }, 30_000);
});

describe("5, rule 1: every queued change is asked about, whatever an earlier save wrote", () => {
  it("save A, then queue B: Quit names both queued changes", async () => {
    await renderSheet();
    queueChange(1);
    await save();
    queueChange(2);
    closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("2 queued changes are not in the model.");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
  }, 30_000);

  it("5a: a save whose reply is not verified says so, and Quit asks about the change", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    const answerCommand = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command !== "save_local_project") return answerCommand(command, args);
      const reply = await answerCommand(command, args) as Record<string, unknown>;
      return { ...reply, editor_intents: [], project_envelope_hash: { value: `sha256:${"0".repeat(64)}` } };
    });
    await act(async () => { await session.project.handleSaveProject(); });
    expect(projectMessage()).not.toContain("1 queued change saved");
    // C (round four): a dispatched save whose reply does not verify says so, never "Saved".
    expect(projectMessage()).toBe("The save's reply could not be verified: PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply's hashes do not match what was written. The store may hold this write; the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.");
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model.");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)?.proceed).toBe(false));
  }, 30_000);

  it("5: a verified write whose completion a selection change superseded says what it wrote, and Quit still asks", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    host.pendingSave = deferred();
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = session.project.handleSaveProject() as Promise<void>; });
    await waitFor(() => expect(host.saves).toHaveLength(1));
    act(() => { session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { host.pendingSave!.resolve(undefined); await saving; });
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model.");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)?.proceed).toBe(false));
  }, 30_000);

  it("5b: Save as a new project writes the queue as it stands and says so; Quit still asks", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    const fixtureId = fixture.basis_model.project.id;
    const answerCommand = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
      if (command === "find_local_project") return args.projectId === fixtureId ? { project_id: fixtureId, project_name: "Stored", storage_mode: "local_sqlite", created_at_unix: 1, updated_at_unix: 2, revision: "rev:s", saved_state_count: 0 } : null;
      if (command === "save_local_project" && (args.request as { model: PreviewModel }).model.project.id === fixtureId) throw `PROJECT-ID-EXISTS: project \`${fixtureId}\` is already stored.`;
      return answerCommand(command, args);
    });
    menu("file.save-local");
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(projectMessage()).toContain("1 queued change saved with the project as a record to queue again"));
    expect(host.saves.at(-1)).toHaveLength(1);
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent("1 queued change is not in the model.");
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)?.proceed).toBe(false));
  }, 30_000);

  it("5c: save two queued changes, apply one and undo it: Quit asks about the one still queued", async () => {
    await renderSheet();
    queueChange(1);
    queueChange(2);
    await save();
    native(false);
    await act(async () => { await session.operations.handleApplyIntent(session.operations.editorIntents[0]); });
    await waitFor(() => expect(session.project.modelEdited).toBe(true));
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(session.project.modelEdited).toBe(false));
    native(true);
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(`${session.operations.editorIntents.length} queued change`);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)?.proceed).toBe(false));
  }, 30_000);
});

describe("6: opening feedback and the words of Cancel", () => {
  it("a saved project's row pressed with work at stake: after Discard the row reads opening and is busy; the label never sticks", async () => {
    await renderSheet();
    queueChange();
    native(true);
    menu("file.list-local");
    const row = await screen.findByTestId(`project-saved-open-${OTHER.project.id}`);
    await waitFor(() => expect(row).toBeEnabled());
    host.pendingOpen = deferred();
    fireEvent.click(row);
    expect(await screen.findByTestId("unsaved-changes-detail")).toHaveTextContent(`Opening the saved project ${OTHER.project.name} replaces the working model.`);
    fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
    await waitFor(() => expect(row).toHaveAttribute("aria-busy", "true"));
    expect(row).toHaveTextContent("opening…");
    // Superseded by a model edit: the open ends, and so does the row's opening state.
    native(false);
    await applyEdit();
    native(true);
    await act(async () => { host.pendingOpen!.resolve(storedEnvelope(OTHER)); });
    await waitFor(() => expect(session.project.projectBusy).toBe(false));
    expect(row).not.toHaveAttribute("aria-busy");
    expect(row).not.toHaveTextContent("opening…");
    host.pendingSave = deferred();
    menu("file.save-local");
    await waitFor(() => expect(host.saves).toHaveLength(1));
    expect(row).not.toHaveAttribute("aria-busy");
    expect(row).not.toHaveTextContent("opening…");
    await act(async () => { host.pendingSave!.resolve(undefined); });
  }, 30_000);

  it("Open State's Cancel says what was kept when only a drafted row was at stake", async () => {
    await renderSheet();
    host.states = [STATE];
    drafted();
    native(true);
    await act(async () => { await session.project.history.refreshStates(); });
    act(() => { void session.project.history.openState(STATE.state_id); });
    fireEvent.click(await screen.findByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(session.project.history.historyMessage).toBe("Not opened: the working model and 1 drafted run sheet row were kept."));
  }, 30_000);

  it("where Save first also gives up drafted rows, its short label is described by the paragraph that says so", async () => {
    await renderSheet();
    await applyEdit();
    drafted();
    native(true);
    closeRequest("quit");
    const saveButton = await screen.findByTestId("unsaved-changes-save");
    expect(saveButton).toHaveTextContent(/^Save Local Project, then quit$/);
    expect(saveButton).toHaveAccessibleDescription("1 drafted run sheet row is not queued, so no save keeps it. Cancel to go back and queue it.");
    expect(within(screen.getByTestId("unsaved-changes-actions")).getAllByRole("button").map((button) => button.textContent)).toEqual(["Cancel", "Save Local Project, then quit", "Quit without saving"]);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await settle();
  }, 30_000);
});
