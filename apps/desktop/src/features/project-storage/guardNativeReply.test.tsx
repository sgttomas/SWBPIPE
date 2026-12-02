// The one classification for a native reply delivered and unreadable (PR 644 round four, Agent 0): every error the native
// save readers raise once the host has answered (`NativeReplyUnreadableError`, nativePersistence.ts decodeSave) is read
// after dispatch, so its ending is the unverified one, the base retired and the next save asking. Reader H's H-P1a to
// H-P1c and reader G's native reply case are the given cases, each with its expectation reversed; and the known limit
// of REQ-006's premise for the native writes that hold a result. The harness is reader H's (a reopened run's re-save).
import { act, cleanup, render, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { afterEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock, { nativeReopen: "actual" })
}));

import { nativeMechanicsReplayPair } from "../../test/nativeMechanicsReplay";
import { getLocalStorageCapability } from "../../services/projectService";
import { loadDesignKnowledge, resetSessionResultCustodyForTests } from "../../services/previewService";
import { NATIVE_OPEN_PROJECT_COMMAND, NATIVE_READ_RUN_COMMAND } from "../../services/nativeReopen";
import { NATIVE_SAVE_RESTORED_PROJECT_COMMAND } from "../../services/nativePersistence";
import { NATIVE_CLOSE_REQUEST_DOM_EVENT } from "../../services/nativeMenu";
import { useWorkspaceSession, type WorkspaceSession } from "../workspace/workspaceSession";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const REPLIES = resolve(__dirname, "../../test-support/native-reopen/native_reopen_replies.json");

function substitute(value: unknown, from: string, to: string): unknown {
  if (value === from) return to;
  if (Array.isArray(value)) return value.map((item) => substitute(item, from, to));
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, substitute(v, from, to)]));
  }
  return value;
}

function delivered(reply: Json): unknown {
  if (!reply.ok) throw reply.error;
  if (reply.body === "json") return structuredClone(reply.value);
  const bytes = Buffer.from(reply.base64, "base64");
  return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  invokeMock.mockReset();
  resetSessionResultCustodyForTests();
  delete (window as Json).__TAURI_INTERNALS__;
});

async function openRestoredSession(handle: string, onRestoredSave: (args: Json) => unknown) {
  const document = JSON.parse(readFileSync(REPLIES, "utf8")) as Json;
  const { model } = nativeMechanicsReplayPair("sparse_interactive", { profile: "pressure" });
  const storage = await getLocalStorageCapability();
  const knowledge = await loadDesignKnowledge();
  const openReply = substitute(document.open.reply.value, "$HANDLE", handle) as Json;
  const readReply = substitute(document.read.reply.value, "$HANDLE", `${handle}-read`) as Json;
  const closeAnswers: Array<{ requestId: number; proceed: boolean }> = [];
  invokeMock.mockImplementation(async (command: string, args: Json) => {
    switch (command) {
      case "get_local_storage_capability": return storage;
      case "load_design_knowledge": return knowledge;
      case "sync_native_shell_state": return null;
      case "check_model_library_refs": return [];
      case "load_preview_model": return structuredClone(model);
      case "dispose_all_preview_mechanics_results": return { released_results: 0, released_bytes: 0, abandoned_jobs: 0 };
      case "list_model_states": return [];
      case "list_analysis_runs": return [readReply.run];
      case "list_local_projects": return [];
      case "dispose_preview_mechanics_result": return { job_id: args.jobId, released: true, released_bytes: 1, delivered: false };
      case "acknowledge_close_request": return true;
      case "resolve_close_request": closeAnswers.push(args); return null;
      case "get_autosave_settings": return { settings: { autosave_minutes: 0, backup_folder: null, backup_keep: 10 }, status: null };
      case "list_project_autosaves": return { outcome: "listed", entries: [] };
      case NATIVE_OPEN_PROJECT_COMMAND: return structuredClone(openReply);
      case NATIVE_READ_RUN_COMMAND: return structuredClone(readReply);
      case NATIVE_SAVE_RESTORED_PROJECT_COMMAND: return onRestoredSave(args);
    }
    if (args?.jobId === handle) {
      const request = substitute(args, handle, "$HANDLE");
      const found = (document.requests as Json[]).find((entry) => entry.command === command && isDeepStrictEqual(entry.args, request));
      if (found) return found.reply.body === "json" ? substitute(delivered(found.reply), "$HANDLE", handle) : delivered(found.reply);
    }
    return null;
  });
  (window as Json).__TAURI_INTERNALS__ = {};
  let current!: WorkspaceSession;
  function Probe() {
    current = useWorkspaceSession();
    return null;
  }
  const view = render(<Probe />);
  await waitFor(() => expect(current.model.model).not.toBeNull());
  await act(async () => { await current.project.handleOpenProject(openReply.model.project.id); });
  await waitFor(() => expect(current.results.historicalRun?.restored?.handle).toBe(handle));
  return { state: () => current, openReply, closeAnswers, view, document };
}


const recordedSaveReply = (handle: string) => {
  const doc = JSON.parse(readFileSync(REPLIES, "utf8")) as Json;
  return structuredClone(substitute((doc.requests as Json[]).find((e) => e.command === NATIVE_SAVE_RESTORED_PROJECT_COMMAND)!.reply.value, "$HANDLE", handle)) as Json;
};
const unverified = (kind: "save" | "create", reason: string) => `The ${kind}'s reply could not be verified: ${reason}. The store may hold this write; the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.`;

describe("a native reply delivered and unreadable ends as unverified (readers G and H, reversed)", () => {
  it("H-P1a: a direct Save whose reply carries a malformed envelope hash: its reply could not be verified", async () => {
    const handle = "restored-stored-result-h-p1a";
    const { state } = await openRestoredSession(handle, () => {
      const bad = recordedSaveReply(handle);
      bad.restored.envelope_basis_kept = false;
      bad.project_envelope_hash = { value: "not-a-valid-hash" };
      return bad;
    });
    await act(async () => { await state().project.handleSaveProject(); });
    expect(state().project.projectOperation).toBe("save_reply_unverified");
    expect(state().project.projectMessage).toBe(unverified("save", "NATIVE-PROJECT-SAVE-MALFORMED: the envelope hash is not the store's for the project"));
  }, 30_000);

  it("reader G: a direct Save whose reply is not an object: its reply could not be verified", async () => {
    const handle = "restored-stored-result-g-null";
    const { state } = await openRestoredSession(handle, () => null);
    await act(async () => { await state().project.handleSaveProject(); });
    expect(state().project.projectMessage).toBe(unverified("save", "NATIVE-PROJECT-SAVE-MALFORMED: the reply is not an object"));
  }, 30_000);

  it("H-P1b: Save, then Quit, whose reply cannot be read: the save could not be confirmed, never \"the local project was not saved\"", async () => {
    const handle = "restored-stored-result-h-p1b";
    const { state, openReply, closeAnswers } = await openRestoredSession(handle, () => null);
    const queued = {
      operation_id: "op:h-p1b", operation_kind: "modify", operation_status: "proposed", author_type: "user",
      target: { object_type: "Node", ref: openReply.model.nodes[0].id },
      source: { source_ref: "desktop-editor:1", source_channel: "local_desktop_preview", source_role: "gui_editor" },
      change: { change_id: "chg:h-p1b", change_kind: "set_field", field_label: "Y", field_path: "position.y", before: "0", after: "0.75", unit: "m" }
    };
    act(() => { state().operations.handleQueueEditorIntent(queued as never); });
    act(() => {
      window.dispatchEvent(new CustomEvent(NATIVE_CLOSE_REQUEST_DOM_EVENT, { detail: { requestId: 42, attempt: 1, kind: "quit" } }));
    });
    await waitFor(() => expect(state().project.unsavedChangesPrompt).not.toBeNull());
    act(() => { state().project.unsavedChangesPrompt!.choose("save"); });
    await waitFor(() => expect(closeAnswers).toHaveLength(1));
    expect(closeAnswers[0]).toEqual({ requestId: 42, proceed: false });
    await waitFor(() => expect(state().project.projectMessage).toBe(
      "Not quit: the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced. Nothing was closed or replaced, and the working model and 1 queued change were kept. To see whether it does, open File > Open Local Project… and read when this project was last saved."
    ));
  }, 30_000);

  it("H-P1c: a direct Create whose reply cannot be read: the create's reply could not be verified", async () => {
    const handle = "restored-stored-result-h-p1c";
    const { state } = await openRestoredSession(handle, () => null);
    await act(async () => { await state().project.handleCreateProject(); });
    expect(state().project.projectOperation).toBe("create_reply_unverified");
    expect(state().project.projectMessage).toBe(unverified("create", "NATIVE-PROJECT-SAVE-MALFORMED: the reply is not an object"));
  }, 30_000);
});

describe("Known limit (REQ-006's premise): for a native write that holds a result the window computes neither envelope hash", () => {
  // REQ-006: where the window computes neither envelope hash (over what was sent, over what the reply returns), the reply
  // is taken as its own when it is verified and confirms the write.
  it("KNOWN LIMIT, not covered: a reopened run's re-save answered with another revision's verified reply (the same model) is taken as its base", async () => {
    const handle = "restored-stored-result-known-limit";
    const other = `sha256:${"b".repeat(64)}`;
    const bases: Array<string | null> = [];
    const { state } = await openRestoredSession(handle, (args) => {
      bases.push((args.expectedBase ?? null) as string | null);
      const reply = recordedSaveReply(handle);
      reply.restored.envelope_basis_kept = false;
      reply.restored.envelope_payload_hash = other;
      reply.project_envelope_hash = { ...reply.project_envelope_hash, value: other };
      return reply;
    });
    await act(async () => { await state().project.handleSaveProject(); });
    expect(state().project.projectOperation).toBe("save");
    await act(async () => { await state().project.handleSaveProject(); });
    expect(bases).toHaveLength(2);
    // The second save names the other revision as its base: the premise's limit, stated so that nobody reads the suite
    // as covering it.
    expect(bases[1]).toBe(other);
  }, 30_000);
});
