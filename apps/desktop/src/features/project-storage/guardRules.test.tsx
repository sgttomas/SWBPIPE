import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import fixtureJson from "../../../../../fixtures/model_operations/run_sheet_authoring.json";
import mbfRepliesJson from "../../../../../fixtures/caepipe_mbf/invented/desktop_import/import_replies.json";
import { App } from "../../App";
import * as previewService from "../../services/previewService";
import * as hashService from "../../services/hashService";
import * as batchService from "../../services/operationBatchService";
import * as operationService from "../../services/operationService";
import type { EditorOperationIntent, PreviewModel } from "../../types";
import * as workspace from "../workspace/workspaceSession";
import * as sheetStore from "../model-tree/runSheet/runSheetStore";
import { RUN_SHEET_TIMING } from "../model-tree/runSheet/RunSheet";
import { buildGridOperationIntent, type GridColumn } from "../workspace/table/modelTableAdapter";
import { useModelledVisibility } from "../../test-support/modelledVisibility";
import { deferred, installWorkLossHost, storedEnvelope, verifiedSaveReply, type WorkLossHost } from "../../test-support/workLossHost";
import { focusReturn } from "./UnsavedChangesPrompt";
import { HAND_OVER_BUSY, HAND_OVER_TITLE } from "./unsavedChangesGuard";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

// DEL-07-11 REQ-006, AC-006, VER-006: the guard by two rules, attacked directly, and the losses the
// reviews of PR 631's last rounds reproduced.
// Rule 1: no memory decides whether to ask. A queued change that exists is asked about by every
//   replacing command, Quit, window close and reload, before a save and after any save.
// Rule 2: a change being handed over to the review queue makes the session busy: no replacing command
//   starts, Quit and window close get the quit-while-busy question, a reload asks, and nothing arrives
//   while a question is open.
// The mounted application, the run sheet's invented fixture model and a native host whose replies the
// test can hold back.

useModelledVisibility();
const fixture = fixtureJson as unknown as { basis_model: PreviewModel };
const OTHER = (() => { const other = structuredClone(fixture.basis_model); other.project.id = "project:invented-other"; other.project.name = "Invented other system"; return other; })();
const STATE = {
  project_id: fixture.basis_model.project.id, state_id: `state:${"1".repeat(32)}`, state_name: "Basis", state_kind: "as_designed",
  created_at: "2026-10-24T10:00:01.000Z", parent_state_id: null, model_hash: `sha256:${"c".repeat(64)}`, record_hash: "r1",
  labels_updated_at: "2026-10-24T10:00:01.000Z", child_state_ids: [], analysis_status: ["HUMAN_REVIEW_REQUIRED"], notes: [], tags: [], assumptions: []
};
const mbfReplies = mbfRepliesJson as { replies: Record<string, string> };
const AUTOSAVE = { file_name: "auto-1.json", slot: "slot-1", written_unix_millis: 1790000000000, model_hash: `sha256:${"d".repeat(64)}`, byte_count: 2048 };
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
let requestId = 900;
function closeRequest(kind: "quit" | "window") {
  const id = ++requestId;
  act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-close-request", { detail: { requestId: id, attempt: 1, kind } })); });
  return id;
}
const answer = (id: number) => host.resolutions.find((item) => item.requestId === id);
const projectMessage = () => screen.getByTestId("local-project-message").textContent ?? "";
const settle = (ms = 40) => act(() => new Promise((resolve) => setTimeout(resolve, ms)));
const note = () => screen.queryByTestId("toolbar-save-not-kept")?.querySelector('[aria-hidden="true"]')?.textContent ?? null;
const unloadPrevented = () => { const unload = new Event("beforeunload", { cancelable: true }); act(() => { window.dispatchEvent(unload); }); return unload.defaultPrevented; };
/** Every command the queue invoked that reads or writes another model. */
const replacingCalls = () => invokeMock.mock.calls.filter(([command]) => ["open_local_project", "open_model_document_file", "read_model_state", "create_local_project", "adopt_mbf_import"].includes(command as string)).length;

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
function typeChain() {
  code("r1", "kind", "f");
  type("r1", "node", "node:E");
  const r2 = addRow();
  type(r2, "dx", "3"); type(r2, "od", "0.1143"); type(r2, "wall", "0.00602"); type(r2, "material", "material:steel"); type(r2, "orientation", "0 0 1");
  const r3 = addRow();
  type(r3, "dy", "2"); code(r3, "support", "a"); type(r3, "restraints", "*");
}
/** A change of node:A's y, queued for review. */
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
const agentBatch = (id: string, sequence: number) => ({
  batch_id: id,
  operations: [{ ...coordinateIntent(sequence), author_type: "agent" as const, source: { source_ref: `agent:turn-${sequence}`, source_channel: "embedded_agent", source_role: "agent" } }]
});
function overlayHost(answerWith: (command: string, args: Record<string, any>, next: () => unknown) => unknown) { // eslint-disable-line @typescript-eslint/no-explicit-any
  const base = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation((command: string, args: Record<string, unknown> = {}) => answerWith(command, args, () => base(command, args)));
}
/** The project's id taken by a stored project: a save meets the storage-conflict dialog. */
function collideOnSave() {
  const fixtureId = fixture.basis_model.project.id;
  const stored = { project_id: fixtureId, project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "rev:stored", saved_state_count: 0 };
  overlayHost((command, args, next) => {
    if (command === "find_local_project") return args.projectId === fixtureId ? stored : null;
    if (command === "save_local_project" && (args.request as { model: PreviewModel }).model.project.id === fixtureId) {
      throw `PROJECT-ID-EXISTS: project \`${fixtureId}\` is already stored; replacing it needs the user's confirmation.`;
    }
    return next();
  });
}

/** Holds the next model hash (the start of a batch's registration) until `release`. */
function holdNextHash() {
  const real = hashService.computeModelHash;
  const held = deferred<Awaited<ReturnType<typeof real>>>();
  let armed = true;
  let basis: PreviewModel | null = null;
  vi.spyOn(hashService, "computeModelHash").mockImplementation((model) => {
    if (!armed) return real(model);
    armed = false;
    basis = model;
    return held.promise;
  });
  return { requested: () => basis !== null, release: async () => { held.resolve(await real(basis!)); }, fail: () => { held.reject(new Error("invented hash failure")); } };
}

// The routes that replace the working model or close the window, as in the VER-006 matrix. An autosave is
// listed once the recovery route asks for it: a listed autosave is offered at once, and the offer is a
// question (it holds the hand-over gate).
const autosaveListing = { on: false };
async function installRoutes(autosaves: boolean) {
  autosaveListing.on = autosaves;
  const model = structuredClone(fixture.basis_model);
  model.nodes.find((node) => node.id === "node:A")!.position.y = 9;
  const hash = await hashService.computeModelHash(model);
  const read = { state: { ...STATE, model_hash: hash!.value }, record: {}, model, model_document_version: { status: "current" } };
  host.states = [read.state];
  host.document = { outcome: "opened", file_name: "invented-other.json", byte_count: 1, schema_status: "current", document: structuredClone(OTHER) };
  let epoch = 0;
  overlayHost((command, args, next) => {
    switch (command) {
      case "get_autosave_settings": return { settings: { autosave_minutes: 5, backup_folder: null, backup_keep: null }, source: "default", status: null };
      case "list_project_autosaves": return { outcome: "listed", entries: autosaveListing.on ? [AUTOSAVE] : [], not_listed: 0 };
      case "read_project_autosave": return { outcome: "read", ...AUTOSAVE, document: structuredClone(OTHER) };
      case "cancel_mbf_import": return { cancelled: 0, too_late: 0, epoch: ++epoch, retirement_id: args.retirementId };
      case "open_mbf_import": return JSON.parse(mbfReplies.replies["bound-open"]);
      case "adopt_mbf_import": return JSON.parse(mbfReplies.replies["bound-adopt"]);
      case "read_model_state": return structuredClone(read);
      default: return next();
    }
  });
}
type Command = { name: string; replacing: boolean; start: () => Promise<number | null> | number | null };
const COMMANDS: Command[] = [
  { name: "Open Most Recent Local Project", replacing: true, start: () => { menu("file.open-local"); return null; } },
  { name: "Open Model Document", replacing: true, start: () => { menu("file.open-model"); return null; } },
  { name: "New Blank", replacing: true, start: () => { menu("file.new-blank"); return null; } },
  { name: "the blank load and reference model", replacing: true, start: () => { act(() => { session.project.requestBlankProject("load_state"); }); return null; } },
  { name: "Open State", replacing: true, start: () => { act(() => { void session.project.history.openState(STATE.state_id); }); return null; } },
  { name: "a saved project's row", replacing: true, start: async () => { menu("file.list-local"); const row = await screen.findByTestId(`project-saved-open-${OTHER.project.id}`); await waitFor(() => expect(row).toBeEnabled()); fireEvent.click(row); return null; } },
  { name: "autosave recovery", replacing: true, start: async () => { autosaveListing.on = true; if (!screen.queryByTestId("autosave-recovery-open")) { menu("file.list-local"); fireEvent.click(await screen.findByTestId("project-recover-autosave")); } fireEvent.click(await screen.findByTestId("autosave-recovery-open")); return null; } },
  { name: "MBF adoption", replacing: true, start: async () => { menu("file.import-mbf"); const adopt = await screen.findByTestId("mbf-import-adopt"); await waitFor(() => expect(adopt).toBeEnabled()); fireEvent.click(adopt); return null; } },
  { name: "native Quit", replacing: false, start: () => closeRequest("quit") },
  { name: "window close", replacing: false, start: () => closeRequest("window") },
  { name: "reload", replacing: false, start: () => -1 },
];
async function prepareCommands(command: Command) {
  await installRoutes(command.name === "autosave recovery");
  native(true);
  await act(async () => { await session.project.history.refreshStates(); });
}

describe("Rule 1, attacked: a queued change that exists is asked about, whatever any save wrote", () => {
  const STATES: Array<{ name: string; prepare: () => Promise<void> }> = [
    { name: "before any save", prepare: async () => { queueChange(1); } },
    { name: "after a confirmed save", prepare: async () => { queueChange(1); await save(); expect(projectMessage()).toContain("1 queued change saved with the project"); } },
    { name: "after an unconfirmed save", prepare: async () => {
      queueChange(1);
      overlayHost(async (command, args, next) => command === "save_local_project" ? { ...(await next() as object), editor_intents: [], project_envelope_hash: { value: `sha256:${"0".repeat(64)}` } } : next());
      await save();
      // C (round four): a dispatched write whose reply does not verify is never said to be saved.
      expect(projectMessage()).toBe("The save's reply could not be verified: PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply's hashes do not match what was written. The store may hold this write; the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.");
    } },
    { name: "after a save by another writer (the store holds none of it)", prepare: async () => {
      queueChange(1);
      await save();
      // Another writer replaced the stored project with the same model and no records: nothing in this
      // session learns of it, and nothing in this session needs to.
      overlayHost((command, args, next) => command === "find_local_project" && args.projectId === fixture.basis_model.project.id
        ? { project_id: fixture.basis_model.project.id, project_name: "Elsewhere", storage_mode: "local_sqlite", created_at_unix: 1, updated_at_unix: 3, revision: "rev:other-writer", saved_state_count: 0 }
        : next());
    } },
    { name: "after a rename (Save as a new project)", prepare: async () => {
      queueChange(1);
      native(true);
      collideOnSave();
      menu("file.save-local");
      fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
      await waitFor(() => expect(session.model.model!.project.id).toMatch(/:copy-/));
      await waitFor(() => expect(session.project.projectOperation).toBe("save"));
      expect(projectMessage()).toContain("1 queued change saved with the project");
    } },
  ];
  it.each(STATES.flatMap((state) => COMMANDS.map((command) => [`${state.name}, ${command.name}`, { state, command }] as const)))("%s", async (_label, { state, command }) => {
    await renderSheet();
    await state.prepare();
    await prepareCommands(command);
    const before = { project: session.model.model!.project.id, queued: session.operations.editorIntents.length, calls: replacingCalls() };
    expect(note()).toBe("1 queued change not in the model");
    if (command.name === "reload") {
      native(false);
      expect(unloadPrevented()).toBe(true);
      return;
    }
    const id = await command.start();
    expect(await screen.findByTestId("unsaved-changes-queued"), command.name).toHaveTextContent(/^1 queued change is not in the model\./);
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument());
    if (id !== null) await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(session.model.model!.project.id).toBe(before.project);
    expect(session.operations.editorIntents).toHaveLength(before.queued);
    expect(replacingCalls()).toBe(before.calls);
  }, 30_000);
});

// Producers, each held in the middle of its hand-over; `release` lets it finish.
type Producer = { name: string; start: () => Promise<{ release: () => Promise<void> }> };
const PRODUCERS: Producer[] = [
  { name: "a batch being registered (an intake, a form's plan)", start: async () => {
    const held = holdNextHash();
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = session.operations.handleQueueOperationBatch(agentBatch("batch:in-flight", 85)); });
    return { release: async () => { await act(async () => { await held.release(); await registered; }); } };
  } },
  { name: "a stored record being requeued", start: async () => {
    const held = holdNextHash();
    let requeued: Promise<string | null> = Promise.resolve(null);
    act(() => { requeued = session.operations.handleRequeueRetainedRecord(coordinateIntent(3), 0); });
    return { release: async () => { await act(async () => { await held.release(); await requeued; }); } };
  } },
  { name: "a batch being built from single changes", start: async () => {
    queueChange(1); queueChange(2);
    const held = holdNextHash();
    let moved: Promise<void> = Promise.resolve();
    act(() => { moved = session.operations.handleReviewQueuedIntentsAsBatch(); });
    return { release: async () => { await act(async () => { await held.release(); await moved; }); } };
  } },
  { name: "the run sheet's Queue rows, while the batch is checked", start: async () => {
    const real = batchService.validateOperationBatch;
    const held = deferred<Awaited<ReturnType<typeof real>>>();
    const validate = vi.spyOn(batchService, "validateOperationBatch").mockImplementationOnce(() => held.promise);
    typeChain();
    await waitFor(() => expect(screen.getByTestId("run-sheet-queue")).toBeEnabled());
    fireEvent.click(screen.getByTestId("run-sheet-queue"));
    await waitFor(() => expect(validate).toHaveBeenCalled());
    return { release: async () => {
      const wasNative = Boolean((window as unknown as Record<string, unknown>).__TAURI_INTERNALS__);
      native(false);
      const outcome = await real(...(validate.mock.calls[0] as Parameters<typeof real>));
      native(wasNative);
      await act(async () => { held.resolve(outcome); });
      await settle();
    } };
  } },
  { name: "a single change pressed Queue, while the engine checks it (E16)", start: async () => {
    const model = session.model.model!;
    act(() => { session.selection.handleSelectEntity({ type: "project", id: model.project.id }); });
    const toggle = screen.getByTestId("toggle-inspector");
    if (toggle.getAttribute("aria-expanded") !== "true") fireEvent.click(toggle);
    const details = await screen.findByTestId("model-settings-details");
    fireEvent.click(details.querySelector("summary")!);
    const real = operationService.validateModelOperation;
    const held = deferred<Awaited<ReturnType<typeof real>>>();
    const validation = vi.spyOn(operationService, "validateModelOperation").mockImplementationOnce(() => held.promise);
    fireEvent.change(screen.getByTestId("model-settings-node-proximity-value"), { target: { value: "0.2345" } });
    fireEvent.click(screen.getByTestId("model-settings-node-proximity-queue"));
    await waitFor(() => expect(validation).toHaveBeenCalled());
    return { release: async () => {
      const wasNative = Boolean((window as unknown as Record<string, unknown>).__TAURI_INTERNALS__);
      native(false);
      const outcome = await real(...(validation.mock.calls[0] as Parameters<typeof real>));
      native(wasNative);
      await act(async () => { held.resolve(outcome); });
      await settle();
    } };
  } },
];

// RENDERED_FOLLOWS_LIVE: a registration resolves true once the session's live queue holds the batch (registerBatch,
// workspaceSession.ts, appends through useLiveState's setter, which sets the live value at once, before it returns
// the key); `session.operations.queuedBatches` is the rendered queue, which follows at React's next commit. A
// producer released by the gate completes on the gate's timer turn, outside the test's act scope, so that commit
// is scheduled by React's scheduler and can come after the test's next act: the rendered queue is waited for.
describe("Rule 2, attacked: no replacing command, Quit, close or reload gets past work in hand-over", () => {
  it.each(PRODUCERS.flatMap((producer) => COMMANDS.map((command) => [`${producer.name}, ${command.name}`, { producer, command }] as const)))("%s", async (_label, { producer, command }) => {
    await renderSheet();
    await installRoutes(false);
    native(true);
    await act(async () => { await session.project.history.refreshStates(); });
    const held = await producer.start();
    await waitFor(() => expect(session.project.handOvers.active()).toBe(true));
    const before = { project: session.model.model!.project.id, calls: replacingCalls() };
    if (command.name === "reload") {
      native(false);
      expect(unloadPrevented()).toBe(true);
    } else if (command.replacing) {
      await command.start();
      // Said where the command reports: the project line, or the history panel for Open State.
      await waitFor(() => expect(`${projectMessage()} ${session.project.history.historyMessage ?? ""}`).toContain(HAND_OVER_BUSY));
      expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
      expect(session.model.model!.project.id).toBe(before.project);
      expect(replacingCalls()).toBe(before.calls);
    } else {
      const id = (await command.start())!;
      expect(await screen.findByTestId("quit-while-busy-prompt")).toHaveAccessibleName(HAND_OVER_TITLE);
      expect(answer(id)).toBeUndefined();
      // The hand-over ends: the question closes as Keep waiting, and nothing was closed.
      await held.release();
      await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
      expect(session.project.handOvers.active()).toBe(false);
      return;
    }
    await held.release();
    await waitFor(() => expect(session.project.handOvers.active()).toBe(false));
  }, 30_000);

  it("while the prompt is open no hand-over begins: a producer waits at the gate until the question is answered", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    const id = closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = session.operations.handleQueueOperationBatch(agentBatch("batch:waits", 8)); });
    await settle(120);
    expect(session.project.handOvers.active()).toBe(false);
    expect(session.operations.queuedBatches).toHaveLength(0);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    await act(async () => { expect(await registered).toBe(true); });
    // The rendered queue follows the live one at the next commit (see RENDERED_FOLLOWS_LIVE).
    await waitFor(() => expect(session.operations.queuedBatches.map((entry) => entry.batch.batch_id)).toEqual(["batch:waits"]));
  }, 30_000);

  it("a registration that says true has put the batch in the live queue: in the turn it resolves, before any render, a save writes it; the rendered queue follows with no further call", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    const id = closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    const held = holdNextHash();
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = session.operations.handleQueueOperationBatch(agentBatch("batch:live", 8)); });
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    await waitFor(() => expect(held.requested()).toBe(true));
    // The order is forced: the registration completes here, outside any act scope, so the commit it schedules
    // waits for React's scheduler while this turn goes on.
    await held.release();
    expect(await registered).toBe(true);
    // In the turn it resolved: not rendered yet (the forced order holds) ...
    expect(session.operations.queuedBatches).toHaveLength(0);
    // ... and already in the queue a save writes (the save reads the live queue).
    const saving = session.project.handleSaveProject() as Promise<void>;
    await act(async () => { await saving; });
    expect((host.saves.at(-1) as Array<{ source?: { source_ref?: string } }>).map((intent) => intent.source?.source_ref)).toContain("agent:turn-8");
    // The rendered queue shows it at the next commit; nothing else is called.
    await waitFor(() => expect(session.operations.queuedBatches.map((entry) => entry.batch.batch_id)).toEqual(["batch:live"]));
  }, 30_000);

  it("a batch submitted while the open's question is open waits at the gate; Discard does not go on past it, so the model is not replaced and the batch joins its own model (C1, C2)", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    menu("file.open-local");
    await screen.findByTestId("unsaved-changes-prompt");
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = session.operations.handleQueueOperationBatch(agentBatch("batch:old-model", 9)); });
    fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
    await act(async () => { expect(await registered).toBe(true); });
    expect(session.model.model!.project.id).toBe(fixture.basis_model.project.id);
    // The rendered queue follows the live one at the next commit (see RENDERED_FOLLOWS_LIVE).
    await waitFor(() => expect(session.operations.queuedBatches.map((entry) => entry.batch.batch_id)).toEqual(["batch:old-model"]));
    // Repair e: said as added once the queue holds it (it is said as waiting until then).
    await waitFor(() => expect(projectMessage()).toBe("Not opened: a change was submitted while the question was open. It was added to the review queue, and nothing was closed or replaced."));
  }, 30_000);
});

describe("Reproductions of PR 631's third and fourth rounds", () => {
  it("E1 (mounted): a proposal saved while a node is selected, the batch cleared and the empty queue saved, the same proposal queued again: opening the project asks", async () => {
    await renderSheet();
    native(true);
    host.pendingSave = deferred();
    act(() => { session.operations.handleQueueEditorIntent(coordinateIntent(61)); });
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = session.project.handleSaveProject() as Promise<void>; });
    await waitFor(() => expect(host.saves).toHaveLength(1));
    act(() => { session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { host.pendingSave!.resolve(undefined); await saving; });
    host.pendingSave = null;
    // Clear pending changes and batches, then save the empty queue.
    act(() => { session.operations.handleClearReviewQueue(); });
    expect(session.operations.editorIntents).toHaveLength(0);
    await act(async () => { await session.project.handleSaveProject(); });
    expect(host.saves.at(-1)).toHaveLength(0);
    act(() => { session.operations.handleQueueEditorIntent(coordinateIntent(61)); });
    expect(note()).toBe("1 queued change not in the model");
    menu("file.open-local");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^1 queued change is not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    expect(session.operations.editorIntents).toHaveLength(1);
  }, 30_000);

  it("E2: Cancel on a storage conflict (another writer saved the project with no records), then open the project: it asks", async () => {
    await renderSheet();
    queueChange(55);
    await save();
    native(true);
    overlayHost((command, args, next) => {
      if (command === "save_local_project") throw `PROJECT-BASE-MOVED: project \`${fixture.basis_model.project.id}\` was saved since this session last saw it.`;
      if (command === "find_local_project") return { project_id: fixture.basis_model.project.id, project_name: "Elsewhere", storage_mode: "local_sqlite", created_at_unix: 1, updated_at_unix: 3, revision: "rev:other-writer", saved_state_count: 0 };
      return next();
    });
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = session.project.handleSaveProject() as Promise<void>; });
    fireEvent.click(await screen.findByTestId("replace-project-cancel"));
    await act(async () => { await saving; });
    menu("file.open-local");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^1 queued change is not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    expect(session.operations.editorIntents).toHaveLength(1);
  }, 30_000);

  it("E3 / F5: a generated plan submitted while the copy dialog is open waits at the gate; Save as a new project writes what the dialog showed; with the plan waiting the session does not switch to the copy, and the plan joins the model it was prepared on (C3)", async () => {
    await renderSheet();
    native(true);
    collideOnSave();
    menu("file.save-local");
    await screen.findByTestId("replace-project-save-as-new");
    const hash = await hashService.computeModelHash(session.model.model!);
    let registered: Promise<boolean> = Promise.resolve(true);
    act(() => { registered = session.operations.handleQueueOperationBatch({ ...agentBatch("batch:plan-while-dialog", 70), source_model_hash: hash!.value }); });
    await settle(120);
    expect(session.operations.queuedBatches).toHaveLength(0);
    expect(screen.queryByTestId("replace-project-save-as-new-withdraws")).not.toBeInTheDocument();
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(session.project.projectOperation).toBe("save_as_new_not_adopted"));
    // The copy holds what the dialog showed; the plan, entered while the copy was chosen and written, is kept here.
    expect(host.saves.at(-1)).toHaveLength(0);
    expect(projectMessage()).toMatch(/this session did not switch to it: work was entered while it was written/);
    await act(async () => { expect(await registered).toBe(true); });
    expect(session.model.model!.project.id).toBe(fixture.basis_model.project.id);
    // The rendered queue follows the live one at the next commit (see RENDERED_FOLLOWS_LIVE).
    await waitFor(() => expect(session.operations.queuedBatches.map((entry) => entry.batch.batch_id)).toEqual(["batch:plan-while-dialog"]));
  }, 30_000);

  it("E3 (C1): a hand-over begun before the save ends before the copy dialog opens, so the dialog says its withdrawal from the start", async () => {
    await renderSheet();
    native(true);
    collideOnSave();
    // The only way a batch reaches the queue during a save: a hand-over already live when the save is
    // pressed. The save waits for it (idle) before it takes the queue, so the dialog opens after it.
    const token = session.project.handOvers.tryBegin()!;
    expect(token).not.toBeNull();
    menu("file.save-local");
    await settle(60);
    expect(screen.queryByTestId("replace-project-prompt")).not.toBeInTheDocument();
    const hash = await hashService.computeModelHash(session.model.model!);
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = session.project.handOvers.within(token, () => session.operations.handleQueueOperationBatch({ ...agentBatch("batch:plan-arrived", 71), source_model_hash: hash!.value })); });
    await act(async () => { expect(await registered).toBe(true); });
    token();
    expect(await screen.findByTestId("replace-project-save-as-new-withdraws")).toHaveTextContent("batch:plan-arrived");
    fireEvent.click(screen.getByTestId("replace-project-cancel"));
  }, 30_000);

  it("E4 / F1: with a batch registering, Save then quit is not offered: Quit gets the busy question; a save waits and writes the batch", async () => {
    await renderSheet();
    native(true);
    const held = holdNextHash();
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = session.operations.handleQueueOperationBatch(agentBatch("in-flight", 85)); });
    const id = closeRequest("quit");
    expect(await screen.findByTestId("quit-while-busy-prompt")).toHaveAccessibleName(HAND_OVER_TITLE);
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = session.project.handleSaveProject() as Promise<void>; });
    await act(async () => { await held.release(); await registered; await saving; });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(host.saves.at(-1)).toHaveLength(1);
  }, 30_000);

  it("E8: Quit while a batch registers, and the registration fails: the busy question closes, the message claims nothing was queued, and the next Quit asks about nothing that went away", async () => {
    await renderSheet();
    native(true);
    const held = holdNextHash();
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = session.operations.handleQueueOperationBatch(agentBatch("failing", 86)); });
    const id = closeRequest("quit");
    expect(await screen.findByTestId("quit-while-busy-prompt")).toHaveAccessibleName(HAND_OVER_TITLE);
    await act(async () => { held.fail(); await registered.catch(() => false); });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(screen.queryByTestId("quit-while-busy-prompt")).not.toBeInTheDocument();
    expect(session.operations.queuedBatches).toHaveLength(0);
    expect(projectMessage()).toBe("Not quit: the change is no longer being added to the review queue or applied to the working model; nothing was closed. Quit again to be asked about what is at stake.");
    const again = closeRequest("quit");
    await waitFor(() => expect(answer(again)).toEqual({ requestId: again, proceed: true }));
    expect(screen.queryByTestId("unsaved-changes-prompt")).not.toBeInTheDocument();
  }, 30_000);

  it("E5 / E23: Quit while the engine validates a proposal the scripted provider submitted gets the busy question, and the proposal is kept", async () => {
    await renderSheet();
    native(true);
    let basis: Record<string, unknown> = {};
    let announced = false;
    const ref = "invented-review:1";
    const { operation_id, operation_kind, target, change, rationale } = coordinateIntent(61);
    const validation = deferred<void>();
    const checking = deferred<void>();
    overlayHost((command, args, next) => {
      if (command === "validate_model_operation_batch") { checking.resolve(); return validation.promise.then(() => ({ validation: { batch_validation_status: "passed" }, diagnostics: [], operation_outcomes: [] })); }
      if (command !== "embedded_agent_host") return next();
      const request = args.request as Record<string, unknown>;
      if (request.kind === "register") { basis = { workspaceHandle: "workspace-invented", applicationGeneration: 1, ...(request.basis as object) }; return { ...basis, ownerCapability: "invented-test-only" }; }
      if (request.kind === "start") return { status: "starting" };
      if (request.kind === "poll") { const notices = announced ? [] : [ref]; announced = true; return { status: "ready", notices, messages: [], closed: false, turnActive: false, turnStatus: "none" }; }
      if (request.kind === "claim") return { raw: JSON.stringify({ requestRef: ref, threadId: "invented-1", turnId: "turn-1", callId: "call-1", basis, tool: "swbpipe_propose_operations", arguments: { operations: [{ operation_id, operation_kind, target, change, rationale }], assumptions: [] } }) };
      if (request.kind === "complete") return { delivery: "queued" };
      return {};
    });
    await act(async () => { await session.agent.start("scripted", "observed-codex"); });
    let polled: Promise<unknown> = Promise.resolve();
    act(() => { polled = session.agent.poll(); });
    await act(async () => { await checking.promise; });
    expect(session.project.handOvers.active()).toBe(true);
    const id = closeRequest("quit");
    // The question follows one host round trip (the close request's acknowledgement) and a render. Any other ending
    // fails at once by name: no unsaved-changes question instead, and no answer before the busy question.
    const busy = await waitFor(() => {
      expect(screen.queryByTestId("unsaved-changes-prompt"), "the unsaved-changes question opened instead").toBeNull();
      expect(answer(id), "the close request was answered before the question").toBeUndefined();
      return screen.getByTestId("quit-while-busy-prompt");
    }, { timeout: 5_000 });
    expect(busy).toHaveAccessibleName(HAND_OVER_TITLE);
    await act(async () => { validation.resolve(); await polled; });
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
    await waitFor(() => expect(session.operations.queuedBatches.at(-1)?.agentContext).toBeTruthy());
    await act(async () => { await session.agent.close(); });
  }, 30_000);

  it("E6: a reply that returns another model and no records: the save is refused, and the open asks about the change still queued", async () => {
    await renderSheet();
    queueChange(1);
    await save();
    overlayHost(async (command, args, next) => {
      if (command !== "save_local_project") return next();
      const changed = structuredClone((args.request as { model: PreviewModel }).model);
      changed.project.name = "Rewritten by the store";
      return verifiedSaveReply(changed, [], "Saved another model.");
    });
    await act(async () => { await session.project.handleSaveProject(); });
    expect(projectMessage()).toContain("PROJECT-PERSISTENCE-RESPONSE-INTEGRITY");
    menu("file.open-local");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^1 queued change is not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
  }, 30_000);

  it("F3: a saved model state opened, then a change with a saved change's content queued: Quit asks", async () => {
    await renderSheet();
    queueChange(1);
    await save();
    await installRoutes(false);
    await act(async () => { await session.project.history.refreshStates(); });
    act(() => { void session.project.history.openState(STATE.state_id); });
    fireEvent.click(await screen.findByTestId("unsaved-changes-discard"));
    await waitFor(() => expect(session.model.model!.nodes.find((node) => node.id === "node:A")!.position.y).toBe(9));
    act(() => { session.operations.handleQueueEditorIntent(coordinateIntent(1)); });
    const id = closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^1 queued change is not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await waitFor(() => expect(answer(id)).toEqual({ requestId: id, proceed: false }));
  }, 30_000);

  it("F4: Save as a new project with a generated plan queued: the copy writes exactly the batches it keeps, and the sentence says exactly that", async () => {
    await renderSheet();
    queueChange(1);
    const hash = await hashService.computeModelHash(session.model.model!);
    await act(async () => { expect(await session.operations.handleQueueOperationBatch({ ...agentBatch("batch:generated-plan", 30), source_model_hash: hash!.value })).toBe(true); });
    native(true);
    collideOnSave();
    menu("file.save-local");
    expect(await screen.findByTestId("replace-project-save-as-new-withdraws")).toHaveTextContent("batch:generated-plan");
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(session.model.model!.project.id).toMatch(/:copy-/));
    await waitFor(() => expect(session.project.projectOperation).toBe("save"));
    // The copy's write carried the single change only, not the withdrawn plan.
    expect(host.saves.at(-1)).toHaveLength(1);
    expect(JSON.stringify(host.saves.at(-1))).not.toContain("embedded_agent");
    expect(projectMessage()).toBe("Saved current project model snapshot without external file copies. 1 queued change saved with the project as a record to queue again after reopening, not as part of the model. Withdrawn when the project was saved as a new project: queued batch batch:generated-plan, prepared on the old project's model; prepare it again.");
  }, 30_000);

  it("F6: a native reply this function cannot read whole confirms nothing (covered with native replies in nativeReopen.session.test.tsx); a plain reply whose records differ from what was sent is not confirmed", async () => {
    await renderSheet();
    queueChange(1);
    queueChange(2);
    overlayHost(async (command, args, next) => {
      if (command !== "save_local_project") return next();
      const request = args.request as { model: PreviewModel; editor_intents: unknown[] };
      return verifiedSaveReply(request.model, request.editor_intents.slice(0, 1), "Saved part of the queue.");
    });
    await save();
    // Not this write's own (its records are not the two sent): the third class (PR 644; the sentence for changes "not
    // confirmed saved" was removed, reached by no write).
    expect(projectMessage()).toBe("The save's reply is not this write's own: the store may hold this write, and the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.");
  }, 30_000);

  it("F7: the storage-conflict dialog opened from a cell editor: Cancel returns focus to the cell, never the body", async () => {
    await renderSheet();
    native(true);
    collideOnSave();
    queueChange(1);
    fireEvent.click(screen.getByTestId("stage-tab-model-tree"));
    const row = addRow();
    const target = cell(row, "dx");
    act(() => target.focus());
    fireEvent.keyDown(target, { key: "2" });
    fireEvent.change(within(target).getByRole("textbox"), { target: { value: "2.5" } });
    menu("file.save-local");
    fireEvent.click(await screen.findByTestId("replace-project-cancel"));
    await waitFor(() => expect(document.activeElement).not.toBe(document.body));
    expect(cell(row, "dx").contains(document.activeElement)).toBe(true);
  }, 30_000);

  it("F7: the storage-conflict dialog opened by the prompt's Save: Cancel leaves focus on the main region, never the body", async () => {
    await renderSheet();
    native(true);
    collideOnSave();
    queueChange(1);
    const id = closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    fireEvent.click(await screen.findByTestId("replace-project-cancel"));
    await waitFor(() => expect(answer(id)).toBeDefined());
    await waitFor(() => expect(document.activeElement).not.toBe(document.body));
  }, 30_000);

  it("E7: an opener that is the document's body returns focus to the main region", async () => {
    await renderSheet();
    const main = document.querySelector("main")!;
    act(() => { (document.activeElement as HTMLElement | null)?.blur(); });
    expect(document.activeElement).toBe(document.body);
    act(() => { focusReturn(document.body)(); });
    expect(document.activeElement).toBe(main);
  }, 30_000);

  it("F8: a save in the same turn as an apply writes the applied model", async () => {
    await renderSheet();
    queueChange(5);
    const intent = session.operations.editorIntents.at(-1)!;
    native(true);
    await act(async () => {
      native(false);
      expect((await session.operations.handleApplyIntent(intent)).kind === "applied").toBe(true);
      native(true);
      await session.project.handleSaveProject();
    });
    const written = invokeMock.mock.calls.filter(([command]) => command === "save_local_project").at(-1)![1] as { request: { model: PreviewModel } };
    expect(written.request.model.nodes.find((node) => node.id === "node:A")!.position.y).toEqual(session.model.model!.nodes.find((node) => node.id === "node:A")!.position.y);
    expect(written.request.model).not.toEqual(fixture.basis_model);
  }, 30_000);

  it("G1 (guard-real-store, launched): a node selected while the save is prepared (its model's hash still computing): the save writes and says what it wrote", async () => {
    await renderSheet();
    queueChange(1);
    native(true);
    const held = holdNextHash();
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = session.project.handleSaveProject() as Promise<void>; });
    await waitFor(() => expect(held.requested()).toBe(true));
    act(() => { session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { await held.release(); await saving; });
    expect(host.saves).toHaveLength(1);
    expect(host.saves[0]).toHaveLength(1);
    expect(projectMessage()).toContain("1 queued change saved with the project");
  }, 30_000);

  it("G1: the working model changed while the save is prepared: nothing is written, and the save says so", async () => {
    await renderSheet();
    queueChange(1);
    queueChange(2);
    const intent = session.operations.editorIntents.at(-1)!;
    native(true);
    const held = holdNextHash();
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = session.project.handleSaveProject() as Promise<void>; });
    await waitFor(() => expect(held.requested()).toBe(true));
    let applied: Promise<boolean> = Promise.resolve(false);
    native(false);
    act(() => { applied = session.operations.handleApplyIntent(intent).then((outcome) => outcome.kind === "applied"); });
    const didApply = await act(async () => applied);
    native(true);
    await act(async () => { await held.release(); await saving; });
    if (didApply) {
      expect(host.saves).toHaveLength(0);
      expect(projectMessage()).toBe("Not saved: the working model changed while the save was being prepared; nothing was written. Save again.");
    } else {
      expect(host.saves).toHaveLength(1);
    }
    expect(didApply).toBe(true);
  }, 30_000);

  it("E9: \"Edited\" is a status beside the name, outside the box that cuts the name with an ellipsis", async () => {
    await renderSheet();
    await applyEdit();
    const edited = screen.getByTestId("project-edited");
    expect(screen.getByTestId("toolbar-project-name").contains(edited)).toBe(false);
    expect(edited).toHaveTextContent("Edited");
  }, 30_000);

  it("rule 1: the toolbar's queue note reads whole (\"1 queued change not in the model\"); the name and the save's status give way first", async () => {
    await renderSheet();
    queueChange(1);
    const note = await screen.findByTestId("toolbar-save-not-kept");
    expect(note.querySelector('[aria-hidden="true"]')).toHaveTextContent(/^1 queued change not in the model$/);
    expect(note).toHaveClass("shell-at-stake");
    // jsdom lays nothing out; the launched journeys' seenText marks any text cut by an ellipsis.
    const stylesheet = readFileSync(resolve(process.cwd(), "src/styles.css"), "utf8");
    const rule = (selector: string) => stylesheet.match(new RegExp(`${selector.replace(/[.>]/g, (c) => `\\${c}`)} \\{([^}]*)\\}`))?.[1] ?? "";
    expect(rule(".app-shell .shell-toolbar-identity > .shell-at-stake")).toMatch(/flex: 0 0 auto;.*max-width: none;/);
    expect(rule(".app-shell .shell-toolbar-identity > .shell-project-name")).toMatch(/flex-shrink: 1;/);
    expect(rule(".app-shell .shell-toolbar-identity > .shell-autosave-status")).toMatch(/flex-shrink: 1;/);
  }, 30_000);
});
