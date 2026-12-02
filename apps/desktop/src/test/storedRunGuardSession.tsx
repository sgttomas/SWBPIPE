/** A workspace session for the window's half of DEL-02-05 REQ-028 (`heldStoredRun.session.test.tsx`,
 * `projectSaveWhileSolving.session.test.tsx`), NOT a native UI witness: the native job transport replay of
 * committed producer bytes (a second solve held on request), the operation applier compiled to wasm for
 * edits, the native persistence fake for the session's native saves, and a fake of the store's plain save,
 * create and find that records what each request carried and names the run it stores the way the store's
 * reply does (`stored_run_name`; here a SHA-256 of the result's and record's JSON). The store's own rule is
 * not run here: its tests are `stored_run_guard_tests.rs`. All data are invented. */
import { act, render, waitFor } from "@testing-library/react";
import type { ReactElement } from "react";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { expect, type Mock } from "vitest";
import { createSolveJobTransport, nativeMechanicsReplayPair } from "./nativeMechanicsReplay";
import { createNativePersistenceFake } from "./nativePersistenceFake";
import { NATIVE_SAVE_PROJECT_COMMAND } from "../services/nativePersistence";
import { NATIVE_OPEN_PROJECT_COMMAND } from "../services/nativeReopen";
import { getLocalStorageCapability } from "../services/projectService";
import { loadDesignKnowledge } from "../services/previewService";
import { loadWasmEngine } from "../services/wasmEngine/loadWasmEngine";
import type { ModelDocumentSource } from "../services/modelDocumentFile";
import { buildGridOperationIntent, type GridColumn } from "../features/workspace/table/modelTableAdapter";
import type { EditorBuilder } from "../services/operationAuthorship";
import { useWorkspaceSession } from "../features/workspace/workspaceSession";
import type { LocalProjectEnvelope, PreviewModel, StoredRunName } from "../types";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
type WorkspaceSession = ReturnType<typeof useWorkspaceSession>;

export const PROJECT_SAVE_SOLVE_RUNNING = "Not saved: a solve was running. Save the project when it has finished.";

const REPLIES = JSON.parse(readFileSync(resolve(__dirname, "../test-support/native-reopen/native_reopen_replies.json"), "utf8"));
/** The store's actual refused-open reply (its run not admitted). */
export const REFUSED_OPEN = REPLIES.open_refused.reply.value;

const digest = (value: unknown) => createHash("sha256").update(JSON.stringify(value ?? null)).digest("hex");
/** The name this fake store gives the run it holds. */
export const nameOf = (result: unknown, record: unknown): StoredRunName => ({ result_sha256: digest(result), record_sha256: digest(record) });

type CoordinateInput = { nodeId: string; value: string };
/** The grid cell's own builder for a node's z coordinate, on typed values. */
const coordinate: EditorBuilder<CoordinateInput> = {
  name: "grid-cell",
  role: "gui_editor",
  input: { members: ["nodeId", "value"], check: (input) => typeof input.nodeId === "string" && typeof input.value === "string" ? null : "The grid cell takes a node and a value." },
  build: (model, input, id) => {
    const target = model.nodes.find((node) => node.id === input.nodeId)!;
    const column: GridColumn = { key: "z", label: "Z", fieldPath: "position.z", objectType: "Node", changeKind: "set_field", dimension: "length",
      sourceNote: "entered coordinate", unit: () => model.project.units.length, value: () => String(target.position.z) };
    return { intent: buildGridOperationIntent({ column, model, row: { id: target.id, label: target.label, type: "node", raw: target, searchText: "" }, sequence: id.sequence, value: input.value, interaction: "cell" }) };
  }
};

let sequence = 0;

/** A write the fake store received: the command and what it carried. */
export type StoreWrite = { command: string; held: StoredRunName | null; result: boolean; record: boolean; confirmed: string | null; projectId: string; base: string | null };

/** `view`: what the test renders of the session, beside it (the rail and the band), to read what is shown. */
export async function storedRunGuardSession(invokeMock: Mock, options: { view?: (session: WorkspaceSession) => ReactElement | null } = {}) {
  const pair = nativeMechanicsReplayPair("sparse_interactive", { profile: "pressure" });
  const storage = await getLocalStorageCapability(), knowledge = await loadDesignKnowledge();
  const engine = loadWasmEngine();
  let hold: Promise<void> | null = null;
  const transport = createSolveJobTransport(async (request) => {
    if (!isDeepStrictEqual(request.model, pair.model) && (request.model as Json)?.project?.id !== pair.model.project.id) throw new Error("REPLAY_REQUEST_MISMATCH");
    if (hold) await hold;
    return pair.bytes;
  }, { jobIdPrefix: `unit-stored-run-guard:${++sequence}` });
  const writes: StoreWrite[] = [];
  /** What `find_local_project` answers (the Replace prompt's stored entry), and what the next write refuses. */
  const store: {
    find: ((projectId: string) => Json | null | Promise<Json | null>) | null;
    refuse: ((write: StoreWrite) => string | null) | null;
    /** Changes the plain save's reply before it is returned (an unverifiable reply). */
    mangle: ((reply: Json) => Json) | null;
    states: Json[];
    readState: ((stateId: string) => Json) | null;
  } = { find: null, refuse: null, mangle: null, states: [], readState: null };
  let row = 0;
  const envelopeOf = (model: Json, result: Json, record: Json, modelHash: Json, message: string): LocalProjectEnvelope => ({
    summary: { ...REFUSED_OPEN.summary, project_id: model.project.id, project_name: model.project.name, message,
      persisted_mechanics_result_count: result ? 1 : 0, persisted_analysis_run_count: record ? 1 : 0,
      persisted_analysis_run_ref: record?.analysis_run?.run_id ?? "not_persisted" },
    model, editor_intents: [], proposal: null, selected_review_target: null, mechanics_result: result ?? null, analysis_run: record ?? null, model_hash: modelHash,
    project_envelope_hash: { algorithm: "sha256", canonicalization: "rfc8785_jcs", payload_scope: "project_envelope_payload", payload_excludes: "storage_summary_and_envelope_hash_carrier_fields",
      payload_ref: model.project.id, value: `sha256:${createHash("sha256").update(`row#${++row}`).digest("hex")}`, hash_status: "computed_local_preview" },
    model_document_version: null,
    ...(result || record ? { stored_run_name: nameOf(result, record) } : {})
  }) as unknown as LocalProjectEnvelope;
  const write = (entry: StoreWrite) => {
    writes.push(entry);
    const refusal = store.refuse?.(entry);
    // As the product's command rejects: with the plain string (command_ingress.rs), not an Error.
    if (refusal) throw refusal;
  };
  const fake = createNativePersistenceFake({
    heldBytes: transport.heldBytes,
    heldIntake: transport.heldIntake,
    save: ({ mode, request }) => {
      const model = request.model;
      write({ command: `native:${mode}`, held: request.held_run ?? request.heldRun ?? null, result: true, record: true, confirmed: request.confirmed_revision ?? request.confirmedRevision ?? null, projectId: model.project.id, base: request.expected_base ?? null });
      return envelopeOf(model, request.mechanics_result ?? request.mechanicsResult, request.analysis_run ?? request.analysisRun, request.model_hash ?? request.modelHash, "Saved current project model snapshot without external file copies.");
    }
  });
  const native: { opened: Json | null; arrived?: () => void; open?: Promise<void> } = { opened: null };
  invokeMock.mockImplementation(async (command: string, args: Json, options?: unknown) => {
    switch (command) {
      case "get_local_storage_capability": return storage;
      case "load_design_knowledge": return knowledge;
      case "sync_native_shell_state": return null;
      case "check_model_library_refs": return [];
      case "load_preview_model": if (args === undefined) return structuredClone(pair.model); break;
      case "find_local_project": return structuredClone(await (store.find?.(args.projectId) ?? null));
      case "list_autosaves": return [];
      case "list_model_states": return structuredClone(store.states);
      case "read_model_state": return structuredClone(store.readState!(args.stateId));
      case "list_analysis_runs": return [];
      case "cancel_model_checks": return null;
      case "write_project_autosave": return null;
      case "dispose_all_preview_mechanics_results": return { released_results: 0, released_bytes: 0, abandoned_jobs: 0 };
      case NATIVE_OPEN_PROJECT_COMMAND: {
        native.arrived?.();
        if (native.open) await native.open;
        return structuredClone(native.opened);
      }
      case "save_local_project": {
        const request = args.request;
        write({ command, held: request.held_run ?? null, result: request.mechanics_result != null, record: request.analysis_run != null, confirmed: request.confirmed_revision ?? null, projectId: request.project_id, base: request.expected_base ?? null });
        const reply = envelopeOf(request.model, request.mechanics_result, request.analysis_run, request.model_hash, "Saved current project model snapshot without external file copies.");
        return store.mangle ? store.mangle(reply) : reply;
      }
      case "create_local_project": {
        write({ command, held: args.heldRun ?? null, result: args.mechanicsResult != null, record: args.analysisRun != null, confirmed: args.confirmedRevision ?? null, projectId: args.model.project.id, base: null });
        return envelopeOf(args.model, args.mechanicsResult, args.analysisRun, args.modelHash, "Created local SQLite project snapshot without external file copies.");
      }
      case NATIVE_SAVE_PROJECT_COMMAND: return fake.invoke(command, args);
      case "validate_model_operation_batch":
      case "apply_model_operation_batch": {
        const run = (await engine)[command === "apply_model_operation_batch" ? "applyOperationBatchJson" : "validateOperationBatchJson"];
        return JSON.parse(run(JSON.stringify(args.model), JSON.stringify(args.batch), JSON.stringify(args.claimedModelHash)));
      }
    }
    return transport.invoke(command, args, options);
  });
  (window as Json).__TAURI_INTERNALS__ = {};
  let current!: WorkspaceSession;
  function Harness() { current = useWorkspaceSession(); return options.view ? options.view(current) : null; }
  render(<Harness />);
  await waitFor(() => expect(current.model.modelHash).not.toBeNull());
  const state = () => current;
  return {
    state, writes, store, native, model: pair.model as PreviewModel,
    /** The next solve waits until the returned release is called. */
    holdSolve(): () => void {
      let release!: () => void;
      hold = new Promise<void>((resolve) => { release = () => { hold = null; resolve(); }; });
      return release;
    },
    async solve() {
      await act(async () => { await current.results.handleRun(); });
      await waitFor(() => expect(current.results.analysisRun).not.toBeNull(), { timeout: 20000 });
    },
    /** Starts a solve that is held, and waits until it runs. */
    async startHeldSolve(): Promise<{ release: () => void; done: Promise<unknown> }> {
      const release = this.holdSolve();
      let done!: Promise<unknown>;
      act(() => { done = current.results.handleRun(); });
      await waitFor(() => expect(current.results.running).toBe(true));
      await waitFor(() => expect(current.results.result).toBeNull());
      return { release, done };
    },
    async save() { await act(async () => { await current.project.handleSaveProject(); }); },
    async create() { await act(async () => { await current.project.handleCreateProject(); }); },
    /** A real edit: a node's z coordinate, committed through the operation applier. */
    async edit(by = 0.5) {
      const node = current.model.model!.nodes[1];
      let outcome: Json;
      await act(async () => { outcome = await current.editorBinding.bindCommit(coordinate)({ nodeId: node.id, value: String(node.position.z + by) }); });
      expect(outcome).toMatchObject({ status: "committed" });
    },
    undo() { act(() => current.operations.handleUndoSessionModelEdit()); },
    /** The store's open of the session's project with `storedRun`, adopted. */
    async open(storedRun: Json, id = pair.model.project.id) {
      native.opened = { ...structuredClone(REFUSED_OPEN), model: { ...structuredClone(pair.model), project: { ...structuredClone(pair.model.project), id } },
        summary: { ...REFUSED_OPEN.summary, project_id: id, project_name: pair.model.project.name }, stored_run: storedRun };
      await act(async () => { await current.project.handleOpenProject(id); });
      expect(current.model.model?.project.id).toBe(id);
    },
    /** Open Model Document of `document` (as an autosave recovery or an MBF adopt is adopted). */
    async openDocument(document: PreviewModel) {
      const source: ModelDocumentSource = {
        action: "Opening a model document",
        read: async () => ({ outcome: "opened", file_name: "invented.model.json", byte_count: 1, schema_status: "current", document: structuredClone(document), warnings: [] }) as Json,
        opened: () => "Opened model document invented.model.json.",
        operation: "open_model"
      };
      await act(async () => { await current.project.handleOpenModelDocument(source); });
    }
  };
}
