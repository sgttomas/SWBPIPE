// The mounted application over the run sheet's invented fixture model and a native host whose replies the test can
// hold back (workLossHost), for the guard's family tests (DEL-07-11 REQ-006; PR 644's constructions C1 to C5 and the
// rules a and b). Each test file mocks `@tauri-apps/api/core` with its own `invokeMock` and calls `guardHarness`.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, vi, type Mock } from "vitest";
import fixtureJson from "../../../../fixtures/model_operations/run_sheet_authoring.json";
import { App } from "../App";
import * as previewService from "../services/previewService";
import * as hashService from "../services/hashService";
import type { EditorOperationIntent, PreviewModel } from "../types";
import type { OperationBatch } from "../services/operationBatchService";
import * as workspace from "../features/workspace/workspaceSession";
import * as sheetStore from "../features/model-tree/runSheet/runSheetStore";
import { RUN_SHEET_TIMING } from "../features/model-tree/runSheet/RunSheet";
import { buildGridOperationIntent, type GridColumn } from "../features/workspace/table/modelTableAdapter";
import { useModelledVisibility } from "./modelledVisibility";
import { deferred, installWorkLossHost, storedEnvelope, type WorkLossHost } from "./workLossHost";

export const fixture = fixtureJson as unknown as { basis_model: PreviewModel };
export const OTHER = (() => { const other = structuredClone(fixture.basis_model); other.project.id = "project:invented-other"; other.project.name = "Invented other system"; return other; })();
export const FIXTURE_ID = fixture.basis_model.project.id;
// The real model hash, taken once: a second hold wraps this, never an earlier hold.
const realComputeModelHash = hashService.computeModelHash;

export type Harness = ReturnType<typeof guardHarness>;

export function guardHarness(invokeMock: Mock) {
  useModelledVisibility();
  const h = {
    session: null as unknown as ReturnType<typeof workspace.useWorkspaceSession>,
    store: null as unknown as sheetStore.RunSheetStore,
    host: null as unknown as WorkLossHost
  };
  const initialInnerWidth = window.innerWidth;
  beforeEach(() => {
    vi.spyOn(previewService, "loadPreviewModel").mockResolvedValue(structuredClone(fixture.basis_model));
    const realSession = workspace.useWorkspaceSession;
    vi.spyOn(workspace, "useWorkspaceSession").mockImplementation(() => (h.session = realSession()));
    const realStore = sheetStore.useRunSheetStore;
    vi.spyOn(sheetStore, "useRunSheetStore").mockImplementation((...args) => (h.store = realStore(...args)));
    RUN_SHEET_TIMING.engineCheckDelayMs = 60_000;
    h.host = installWorkLossHost(invokeMock, OTHER);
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
  let requestId = 5000;
  /** A close request; `repeatOf` repeats an unanswered one (the native host's next attempt of the same request). */
  const attempts = new Map<number, number>();
  const closeRequest = (kind: "quit" | "window", repeatOf?: number) => {
    const id = repeatOf ?? ++requestId;
    const attempt = (attempts.get(id) ?? 0) + 1;
    attempts.set(id, attempt);
    act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-close-request", { detail: { requestId: id, attempt, kind } })); });
    return id;
  };
  const answer = (id: number) => h.host.resolutions.find((item) => item.requestId === id);
  const projectMessage = () => screen.queryByTestId("local-project-message")?.textContent ?? "";
  const settle = (ms = 40) => act(() => new Promise((resolve) => setTimeout(resolve, ms)));
  async function render_() {
    Object.defineProperty(window, "innerWidth", { configurable: true, value: 1440 });
    render(<App />);
    await screen.findByTestId("desktop-preview-shell");
    await waitFor(() => expect(h.session.model.model?.project.id).toBe(FIXTURE_ID));
  }
  /** A change of node:A's y. */
  function coordinateIntent(sequence: number, model: PreviewModel = h.session.model.model!): EditorOperationIntent {
    const node = model.nodes.find((candidate) => candidate.id === "node:A")!;
    const column: GridColumn = { key: "y", label: "Y", fieldPath: "position.y", objectType: "Node", changeKind: "set_field", dimension: "length", sourceNote: "entered coordinate", unit: () => "m", value: () => String(node.position.y) };
    return buildGridOperationIntent({ column, model, row: { id: node.id, label: node.label, type: "node", raw: node, searchText: "" } as never, sequence, value: String(sequence + 10), interaction: "cell" });
  }
  const queueChange = (sequence = 1) => act(() => { h.session.operations.handleQueueEditorIntent(coordinateIntent(sequence)); });
  async function applyEdit(sequence = 40) {
    queueChange(sequence);
    const intent = h.session.operations.editorIntents.at(-1)!;
    await act(async () => { await h.session.operations.handleApplyIntent(intent); });
    await waitFor(() => expect(h.session.project.modelEdited).toBe(true));
  }
  /** A batch of one coordinate change; `bound` binds it to the model's hash (as a generated plan is). */
  const plainBatch = (id: string, sequence: number, sourceModelHash?: string): OperationBatch => ({
    batch_id: id,
    operations: [{ ...coordinateIntent(sequence) }],
    ...(sourceModelHash ? { source_model_hash: sourceModelHash } : {})
  } as unknown as OperationBatch);
  function overlayHost(answerWith: (command: string, args: Record<string, any>, next: () => unknown) => unknown) { // eslint-disable-line @typescript-eslint/no-explicit-any
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation((command: string, args: Record<string, unknown> = {}) => answerWith(command, args, () => base(command, args)));
  }
  /** The project's id taken by a stored project: a save meets the storage-conflict dialog. */
  function collideOnSave() {
    const stored = { project_id: FIXTURE_ID, project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "rev:stored", saved_state_count: 0 };
    overlayHost((command, args, next) => {
      if (command === "find_local_project") return args.projectId === FIXTURE_ID ? stored : null;
      if ((command === "save_local_project" && (args.request as { model: PreviewModel }).model.project.id === FIXTURE_ID)
        || (command === "create_local_project" && (args.model as PreviewModel).project.id === FIXTURE_ID)) {
        throw `PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`;
      }
      return next();
    });
  }
  /** Holds the next model hash until `release`. */
  function holdNextHash() {
    const real = realComputeModelHash;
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
  return { h, native, menu, closeRequest, answer, projectMessage, settle, render: render_, coordinateIntent, queueChange, applyEdit, plainBatch, overlayHost, collideOnSave, holdNextHash, deferred, storedEnvelope };
}
