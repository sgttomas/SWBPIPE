/** DEL-02-05 REQ-028 (STORED-RESULT-READ-FAILED): a saved project whose stored run the native open restores,
 * but whose numerical verdict, results summary or recovery record the window then cannot read, opens with its
 * model and its saved states; the run is withheld and kept as a refused one is (its handle released, nothing of
 * it left bound, a save in place refused with nothing sent), the status line says which read failed and with
 * what, and a later open with nothing failing reads the run as an open that never failed. An open that still
 * fails says its failure in the product's plain form (DEL-02-05 REQ-011). Through the actual workspace session,
 * with the native job transport replay of committed producer bytes and the native reopen's unit emulation
 * (`nativeReopenEmulation.ts`: the restored handle's verdict and summary are the actual commands' recorded
 * replies), each failure injected at the Tauri invoke boundary for the restored handle's command only (unit
 * transport replay; NOT a native UI witness; the store's bytes are compared natively by
 * `stored_custody_tests.rs` `a_read_refused_after_the_restore_by_another_holder_leaves_the_store_untouched_and_a_later_open_reads`).
 * All data are invented. */
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { isDeepStrictEqual } from "node:util";
import { afterEach, describe, expect, it, vi } from "vitest";
const invokeMock = vi.hoisted(() => vi.fn());
/** What the boundary does to the restored handle's commands (`fail`, `alter`) or to any command (`failAny`),
 * and every call that crossed it. */
const boundary = vi.hoisted(() => ({
  fail: null as null | { command: string; error: unknown },
  alter: null as null | { command: string; reply: (value: unknown) => unknown },
  failAny: null as null | { command: string; error: unknown },
  calls: [] as { command: string; text: string }[]
}));
vi.mock("@tauri-apps/api/core", async () => {
  const real = (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock);
  return {
    invoke: (command: string, body: unknown, options: unknown) => {
      let text = "";
      if (ArrayBuffer.isView(body)) text = new TextDecoder().decode(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
      else if (Object.prototype.toString.call(body) === "[object ArrayBuffer]") text = new TextDecoder().decode(new Uint8Array(body as ArrayBuffer));
      else if (body && typeof body === "object") text = JSON.stringify(body);
      boundary.calls.push({ command, text });
      const restored = text.includes("restored-stored-result-");
      if (boundary.failAny && command === boundary.failAny.command) return Promise.reject(boundary.failAny.error);
      if (restored && boundary.fail && command === boundary.fail.command) return Promise.reject(boundary.fail.error);
      const reply = real(command, body, options);
      const alter = boundary.alter;
      return restored && alter && command === alter.command ? Promise.resolve(reply).then(alter.reply) : reply;
    }
  };
});
import { createSolveJobTransport, nativeMechanicsReplayPair } from "../../test/nativeMechanicsReplay";
import { createNativePersistenceFake } from "../../test/nativePersistenceFake";
import { NATIVE_RECORD_RUN_COMMAND, NATIVE_SAVE_PROJECT_COMMAND } from "../../services/nativePersistence";
import { getLocalStorageCapability } from "../../services/projectService";
import { disposePreviewMechanicsResult, loadDesignKnowledge, nativeHeldMechanicsResultJob, resetSessionResultCustodyForTests } from "../../services/previewService";
import { isNativeJobLive, nativeCustody, readNativeSummary, readNativeVerdict, type NativeResult } from "../../services/nativeResult";
import { describeStoredRunReadFailed, plainFailureText, StoredRunReadFailed } from "../../services/nativeReopen";
import { ResourceUnavailableError } from "../../services/memoryPool";
import { computeModelHash } from "../../services/hashService";
import { ProjectStorageAuditPanel, STORED_RUN_NOT_OPENED } from "../project-storage/ProjectStorageAuditPanel";
import { useWorkspaceSession, type WorkspaceSession } from "./workspaceSession";
import type { LocalProjectEnvelope } from "../../types";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  invokeMock.mockReset();
  resetSessionResultCustodyForTests();
  window.localStorage.clear();
  boundary.fail = null;
  boundary.alter = null;
  boundary.failAny = null;
  boundary.calls = [];
  delete (window as Json).__TAURI_INTERNALS__;
});

const VERDICT = "read_preview_mechanics_job_verdict";
const SUMMARY = "read_preview_mechanics_job_summary";
const RECOVERY = "query_preview_mechanics_job_source_recovery";
const OPEN = "open_local_project_in_native_custody";
const SAVED = "Saved current project model snapshot without external file copies.";
/** A command that writes the project store (or any store). */
const WRITES = /^(save|create|record|delete|write|replace|rename|import|adopt)_/;
/** The memory pool's refusal as the native command rejects with it (`SolveJobError::ResourceUnavailable`). */
const POOL_REFUSAL = { code: "RESOURCE_UNAVAILABLE", refusal: { kind: "pool_exhausted", requested_bytes: 734003200, reserved_bytes: 11811160064, pool_bytes: 12884901888 }, pool: null };
const POOL_PLAIN = "Refused by the native memory pool: The memory pool is fully reserved: this request needs 700 MiB, and 11 GiB of the 12 GiB pool is already reserved";

/** The sentence the brief fixes, for the read named and the plain form given (none: no parentheses). */
function sentence(projectId: string, read: string, plain: string | null): string {
  return `STORED-RESULT-READ-FAILED: project \`${projectId}\`'s stored run was not opened: its ${read} could not be read${plain === null ? "" : ` (${plain})`}. The stored run is kept unchanged and the model is open for editing. Opening the project again may read the run; saving the project in place is refused until a new solve replaces the run (model edits can be kept with File > Save Model Document…).`;
}

let sequence = 0;
/** recordRun.session.test.tsx's session: the replayed pressure solve, saved natively, and a store that answers
 * the legacy open with the last saved envelope (bridged to the native reopen) and lists `states` for it. */
async function session() {
  const { model, bytes } = nativeMechanicsReplayPair("sparse_interactive", { profile: "pressure" });
  const storage = await getLocalStorageCapability(), knowledge = await loadDesignKnowledge();
  const transport = createSolveJobTransport((request) => {
    if (!isDeepStrictEqual({ model: request.model, mode: request.mode }, { model, mode: "sparse_interactive" })) throw new Error("REPLAY_REQUEST_MISMATCH");
    return bytes;
  }, { jobIdPrefix: `unit-stored-run-read-failed:${++sequence}` });
  const saved: LocalProjectEnvelope[] = [];
  const store = { states: [] as Json[] };
  const saveProject = (request: Json): LocalProjectEnvelope => {
    const id = request.model.project.id as string;
    const envelope = {
      summary: { project_id: id, project_name: request.model.project.name, message: SAVED },
      model: request.model, editor_intents: [], proposal: null, selected_review_target: null, mechanics_result: request.mechanics_result ?? null,
      analysis_run: request.analysis_run ?? null, model_hash: request.model_hash, project_envelope_hash: request.project_envelope_hash ?? null, model_document_version: null
    } as unknown as LocalProjectEnvelope;
    saved.push(envelope);
    return envelope;
  };
  const fake = createNativePersistenceFake({ heldBytes: transport.heldBytes, heldIntake: transport.heldIntake, save: ({ request }) => saveProject(request), record: async () => { throw new Error("not used"); } });
  invokeMock.mockImplementation(async (command: string, args: Json, options?: unknown) => {
    switch (command) {
      case "get_local_storage_capability": return storage;
      case "load_design_knowledge": return knowledge;
      case "sync_native_shell_state": return null;
      case "check_model_library_refs": return [];
      case "load_preview_model": if (args === undefined) return structuredClone(model); break;
      case "find_local_project": return null;
      case NATIVE_SAVE_PROJECT_COMMAND:
      case NATIVE_RECORD_RUN_COMMAND: return fake.invoke(command, args);
      case "open_local_project": return structuredClone(saved.at(-1)!);
      case "list_model_states": return store.states.filter((state) => state.project_id === args?.projectId);
      case "list_analysis_runs": return [];
    }
    return transport.invoke(command, args, options);
  });
  (window as Json).__TAURI_INTERNALS__ = {};
  let current!: WorkspaceSession;
  function Harness() { current = useWorkspaceSession(); return null; }
  render(<Harness />);
  await waitFor(() => expect(current.model.model).not.toBeNull());
  await waitFor(() => expect(current.model.modelHash).not.toBeNull());
  await act(async () => { await current.results.handleRun(); });
  await waitFor(() => expect(current.results.solveJob.state).toBe("completed"));
  await act(async () => { await current.project.handleSaveProject(); });
  expect(saved).toHaveLength(1);
  const projectId = current.model.model!.project.id;
  /** A state the store holds for the project (saved by another window): the open lists it. */
  const state = {
    project_id: projectId, state_id: `state:${"7".padStart(32, "0")}`, state_kind: "design_snapshot", created_at: "2026-12-01T10:00:01.000Z",
    parent_state_id: null, model_hash: (await computeModelHash(saved[0].model))!.value, record_hash: "r", labels_updated_at: "2026-12-01T10:00:01.000Z",
    child_state_ids: [], recorded_run_count: 0, analysis_status: ["HUMAN_REVIEW_REQUIRED"], state_name: "Invented saved state", tags: [], notes: [], assumptions: []
  };
  return { state: () => current, saved, store, projectId, savedState: state };
}

/** The restored handles the open was given, by the commands sent for them. */
const restoredHandles = () => [...new Set(boundary.calls.flatMap(({ text }) => text.match(/restored-stored-result-[\w:-]+/g) ?? []))];
const sentFor = (handle: string) => boundary.calls.filter(({ text }) => text.includes(handle)).map(({ command }) => command);

async function open(state: () => WorkspaceSession, projectId: string) {
  await act(async () => { await state().project.handleOpenProject(projectId, "Invented project"); });
}

/** A summary's identity across handles: the decoded S with the handle's own id left out. */
const summaryOf = (result: unknown) => JSON.parse(JSON.stringify(nativeCustody(result as NativeResult).summary, (key, value) => key === "job_id" ? undefined : value));

/** The Project page's lines for the session (snapshot and envelope hash integrity). */
function projectPage(state: () => WorkspaceSession) {
  const { project, model } = state();
  const { unmount } = render(
    <ProjectStorageAuditPanel model={model.model!} storageCapability={project.storageCapability} projectSummary={project.projectSummary} projectIndex={null}
      projectMessage={project.projectMessage} projectOperation={project.projectOperation} editorIntents={[]} proposal={null} storedRunNotOpened={project.storedRunNotOpened}
      projectEnvelopeHashIntegrity={project.projectEnvelopeHashIntegrity} />
  );
  const lines = { snapshot: screen.getByTestId("project-storage-snapshot").textContent ?? "", envelope: screen.getByTestId("project-envelope-hash-integrity").textContent ?? "" };
  unmount();
  return lines;
}

/** Opens the saved project with `fail` applied, then holds everything the brief asks of the withheld state. */
async function openWithReadFailing(fail: { command: string; error: unknown } | null, read: string, plain: string | null, alter: typeof boundary.alter = null) {
  const s = await session();
  const { state, projectId } = s;
  // The control: the same project opened with nothing failing (its summary is what a later open must read).
  await open(state, projectId);
  const control = state().results.historicalRun;
  expect(control?.designation, state().project.projectMessage).toBe("historical_saved_run");
  const controlSummary = summaryOf(control!.mechanicsResult);
  const controlIntegrity = state().project.projectEnvelopeHashIntegrity?.integrity_status;
  // The person is elsewhere; the store now holds a saved state for the project.
  act(() => state().chrome.setActiveSection(null));
  s.store.states = [s.savedState];
  const before = { model: state().model.model, generation: state().model.projectSessionGeneration };
  boundary.calls = [];
  boundary.fail = fail;
  boundary.alter = alter;
  await open(state, projectId);
  // The handle this open was given (the control's, released as the open replaces it, sends only its disposal).
  const handles = restoredHandles().filter((handle) => sentFor(handle).includes(VERDICT));
  expect(handles).toHaveLength(1);
  const [handle] = handles;

  // The project opens: its model is the session's (adopted afresh, in a new project session), its saved states are listed.
  expect(state().model.model).not.toBe(before.model);
  expect(state().model.model).toEqual(s.saved[0].model);
  expect(state().model.projectSessionGeneration).toBeGreaterThan(before.generation);
  await waitFor(() => expect(state().project.history.states?.map((listed: Json) => listed.state_id)).toEqual([s.savedState.state_id]));
  // The status line: the summary's message and the sentence, naming the read that failed.
  expect(state().project.projectMessage).toBe(`${SAVED} ${sentence(projectId, read, plain)}`);
  expect(state().project.projectOperation).toBe("open_by_id");
  // No historical run, no current result, no jump to Results; the Project page says the run was not opened.
  expect(state().results.historicalRun).toBeNull();
  expect(state().results.result).toBeNull();
  expect(state().chrome.activeSection).toBeNull();
  expect(state().project.storedRunNotOpened).toBe(true);
  const page = projectPage(state);
  expect(page.snapshot).toContain(STORED_RUN_NOT_OPENED);
  // Integrity: the restored run's own payload hash (computed natively over the stored values), as for the control.
  expect(state().project.projectEnvelopeHashIntegrity?.integrity_status).toBe(controlIntegrity);
  expect(controlIntegrity).not.toBe("hash_recompute_unavailable");
  expect(page.envelope).toContain(`integrity_status=${controlIntegrity}`);

  // The handle is released (the dispose command sent for it, the job forgotten), and nothing of the run stays bound:
  // no reading is kept (a later read is refused as disposed, with nothing sent), the release is recorded (a second
  // one sends nothing), and the session holds no result of it.
  await waitFor(() => expect(sentFor(handle)).toContain("dispose_preview_mechanics_result"));
  expect(sentFor(handle).filter((command) => command === "dispose_preview_mechanics_result")).toHaveLength(1);
  expect(isNativeJobLive(handle)).toBe(false);
  const sentBefore = boundary.calls.length;
  await expect(Promise.resolve().then(() => readNativeVerdict(handle, {}))).rejects.toThrow("NATIVE-RESULT-DISPOSED");
  await expect(Promise.resolve().then(() => readNativeSummary(handle, "null", null))).rejects.toThrow("NATIVE-RESULT-DISPOSED");
  await expect(disposePreviewMechanicsResult(handle)).resolves.toBe(false);
  expect(boundary.calls.length).toBe(sentBefore);
  expect(nativeHeldMechanicsResultJob(state().results.result)).toBeNull();
  expect(nativeHeldMechanicsResultJob(state().results.historicalRun?.mechanicsResult)).toBeNull();
  // Nothing written during the open.
  expect(boundary.calls.map(({ command }) => command).filter((command) => WRITES.test(command))).toEqual([]);

  // A save in place is refused under the open's code, with nothing sent to the native side.
  boundary.fail = null;
  boundary.alter = null;
  boundary.calls = [];
  await act(async () => { await state().project.handleSaveProject(); });
  expect(state().project.projectMessage).toContain(`STORED-RESULT-READ-FAILED: Not saved. Project \`${projectId}\`'s stored run was not opened, and saving the project in place would replace it with no result.`);
  expect(boundary.calls.map(({ command }) => command).filter((command) => WRITES.test(command))).toEqual([]);
  expect(s.saved).toHaveLength(1);
  expect(state().project.storedRunNotOpened).toBe(true);

  // Afterwards an open with nothing failing reads the run, with the summary of the open that never failed.
  await open(state, projectId);
  const reopened = state().results.historicalRun;
  expect(reopened?.designation, state().project.projectMessage).toBe("historical_saved_run");
  expect(summaryOf(reopened!.mechanicsResult)).toEqual(controlSummary);
  expect(state().project.projectMessage).toBe(SAVED);
  expect(state().project.storedRunNotOpened).toBe(false);
  return s;
}

describe("a stored run restored at open whose read fails (STORED-RESULT-READ-FAILED)", () => {
  it("the numerical verdict fails with a native string: the project opens and the run is withheld and kept", async () => {
    await openWithReadFailing({ command: VERDICT, error: "NATIVE-VERDICT-READ-FAILED" }, "numerical verdict", "NATIVE-VERDICT-READ-FAILED");
  });

  it("the results summary fails with a native string: the same, naming the summary", async () => {
    await openWithReadFailing({ command: SUMMARY, error: "RESULT-SUMMARY-READ-FAILED" }, "results summary", "RESULT-SUMMARY-READ-FAILED");
  });

  // ALTERED REPLY: no pressure-source stored run is recorded (the replay corpus holds no restored-handle verdict or
  // summary for a pressure_source source, and this profile's S keeps source_block_recovery, so the recovery query
  // is never sent). The recorded verdict reply for the restored handle is read with its route as "pressure_source";
  // its standing is unchanged, so the summary request and its recorded reply are unchanged, and the window then
  // asks for the recovery record, which fails. What is held is the window's handling of that failure, not a route.
  it("the recovery record fails with a native string (altered reply: the verdict's route read as pressure_source)", async () => {
    await openWithReadFailing({ command: RECOVERY, error: "RESULT-DETAIL-READ-FAILED" }, "recovery record", "RESULT-DETAIL-READ-FAILED",
      { command: VERDICT, reply: (value) => ({ ...(value as Json), route: "pressure_source" }) });
  });

  it("the results summary refused by the memory pool: the pool's sentence in the parentheses, without its period", async () => {
    await openWithReadFailing({ command: SUMMARY, error: POOL_REFUSAL }, "results summary", POOL_PLAIN);
  });

  it("a malformed verdict reply (a window-side Error): its message, without the class name", async () => {
    // The verdict is answered with text where the parsed dispatch belongs: the window's decoder refuses it.
    await openWithReadFailing(null, "numerical verdict", "NATIVE-VERDICT-MALFORMED: the delivery is text, not the parsed dispatch",
      { command: VERDICT, reply: () => "not a dispatch" });
  });

  it("no plain form: an Error without a message drops the parentheses", async () => {
    await openWithReadFailing({ command: SUMMARY, error: new Error("") }, "results summary", null);
  });

  it("no plain form: a rejection that is an object of no known shape", async () => {
    await openWithReadFailing({ command: VERDICT, error: { code: "INVENTED" } }, "numerical verdict", null);
  });
});

describe("an open that still fails says its failure in the product's plain form (REQ-011)", () => {
  async function failedOpen(error: unknown) {
    const { state, projectId } = await session();
    const before = { model: state().model.model, result: state().results.result };
    boundary.failAny = { command: OPEN, error };
    await open(state, projectId);
    expect(state().project.projectOperation).toBe("open_failed");
    // Nothing is adopted (as before).
    expect(state().model.model).toBe(before.model);
    expect(state().results.result).toBe(before.result);
    return state().project.projectMessage;
  }

  it("a native string rejection: as it is", async () => {
    expect(await failedOpen("STORE-READ-FAILED: invented")).toBe("Open failed: STORE-READ-FAILED: invented");
  });
  it("an Error: its message, no class name", async () => {
    expect(await failedOpen(new Error("Invented native open failure"))).toBe("Open failed: Invented native open failure");
  });
  it("the memory pool's refusal: its sentence, no class name", async () => {
    expect(await failedOpen(POOL_REFUSAL)).toBe(`Open failed: ${POOL_PLAIN}.`);
  });
  it("no plain form: \"Open failed.\"", async () => {
    expect(await failedOpen({ code: "INVENTED" })).toBe("Open failed.");
  });
});

describe("the save's and the create's lines say a failure in the same plain form", () => {
  it("a memory refusal of the native save and of the native create reads as the pool's sentence, as it did", async () => {
    const { state } = await session();
    boundary.failAny = { command: NATIVE_SAVE_PROJECT_COMMAND, error: POOL_REFUSAL };
    boundary.calls = [];
    await act(async () => { await state().project.handleSaveProject(); });
    expect(state().project.projectMessage).toBe(`Save failed: ${POOL_PLAIN}.`);
    await act(async () => { await state().project.handleCreateProject(); });
    expect(state().project.projectMessage).toBe(`Create failed: ${POOL_PLAIN}.`);
    expect(boundary.calls.filter(({ command }) => command === NATIVE_SAVE_PROJECT_COMMAND)).toHaveLength(2);
  });
});

describe("the plain form and the sentence", () => {
  const failed = (read: "verdict" | "summary" | "recovery", failure: unknown) => describeStoredRunReadFailed("project:p", new StoredRunReadFailed(read, failure));
  it("a memory refusal is its refusal sentence; an Error its message; a string itself", () => {
    const refusal = new ResourceUnavailableError({ kind: "pool_exhausted", requested_bytes: 734003200, reserved_bytes: 11811160064, pool_bytes: 12884901888 }, null);
    expect(plainFailureText(refusal)).toBe(`${POOL_PLAIN}.`);
    expect(plainFailureText(new Error("  NATIVE-VERDICT-MALFORMED: a message that begins with a code  "))).toBe("NATIVE-VERDICT-MALFORMED: a message that begins with a code");
    expect(plainFailureText(" RESULT-SUMMARY-READ-FAILED ")).toBe("RESULT-SUMMARY-READ-FAILED");
  });
  it("each case with no plain form gives none, and the sentence drops its parentheses", () => {
    for (const none of [new Error(""), new Error("   "), new TypeError(""), "", "   ", { code: "INVENTED" }, {}, undefined, null, 7]) {
      expect(plainFailureText(none), String(none)).toBeNull();
      expect(failed("summary", none)).toBe(sentence("project:p", "results summary", null));
    }
  });
  it("names each read, and drops only one final period inside the parentheses", () => {
    expect(failed("verdict", "A.")).toBe(sentence("project:p", "numerical verdict", "A"));
    expect(failed("summary", "B..")).toBe(sentence("project:p", "results summary", "B."));
    expect(failed("recovery", "C")).toBe(sentence("project:p", "recovery record", "C"));
  });
});
