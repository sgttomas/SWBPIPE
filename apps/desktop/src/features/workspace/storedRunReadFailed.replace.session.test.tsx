/** DEL-02-05 REQ-028 for a stored run whose read failed at open (STORED-RESULT-READ-FAILED), against the
 * store's stored-run rule: the session holds no run after such an open (no name is kept, so no write ever
 * names the run), a save in place is refused by the window before anything is sent, and File > Save as New
 * Local Project under the stored id, then Replace, reaches the store with no result and no name, before and
 * after an edit; the store's refusal is shown after "Create failed: ". The open is the store's actual
 * restored-open reply (`native_reopen_replies.json`, its handle re-pointed), and its first read (the verdict)
 * is failed as the native command rejects, with a plain string. Through the actual workspace session
 * (`test/storedRunGuardSession.tsx`); the store's answers are given as the store gives them, and the store's
 * own refusal of these writes, with the store's bytes unchanged, is `stored_custody_tests.rs`
 * `a_run_whose_read_failed_at_open_is_kept_by_the_store_at_save_as_new_then_replace`. NOT a native UI witness.
 * All data are invented. */
import { act, cleanup, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, expect, it, vi } from "vitest";
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock, { nativeReopen: "actual" }) }));
import { isNativeJobLive } from "../../services/nativeResult";
import { resetSessionResultCustodyForTests } from "../../services/previewService";
import { storedRunGuardSession } from "../../test/storedRunGuardSession";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  invokeMock.mockReset();
  resetSessionResultCustodyForTests();
  window.localStorage.clear();
  delete (window as Json).__TAURI_INTERNALS__;
});

const REPLIES = JSON.parse(readFileSync(resolve(__dirname, "../../test-support/native-reopen/native_reopen_replies.json"), "utf8"));
const HANDLE = "restored-stored-result-invented-read-failed-1";
const VERDICT = "read_preview_mechanics_job_verdict";

it("after a failed read: no name is held, Save is refused by the window, and Save as New then Replace sends no name and shows the store's refusal", async () => {
  const h = await storedRunGuardSession(invokeMock);
  const id = h.model.project.id;
  // The store's actual restored run for this project, its handle re-pointed; its verdict read fails.
  const restored = { ...structuredClone(REPLIES.open.reply.value.stored_run), handle: HANDLE };
  expect(restored.source.project_id).toBe(id);
  const sent: { command: string; args: Json }[] = [];
  const store = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation((command: string, args: Json, options?: unknown) => {
    sent.push({ command, args });
    if (args?.jobId === HANDLE) {
      if (command === VERDICT) return Promise.reject("NATIVE-VERDICT-READ-FAILED");
      if (command === "dispose_preview_mechanics_result") return Promise.resolve({ job_id: HANDLE, released: true, released_bytes: 0, delivered: false });
      throw new Error(`unexpected ${command} for the restored handle`);
    }
    return store(command, args, options);
  });

  // (a) The open: the project's model, the sentence, the handle released, no run held.
  await h.open(restored);
  expect(h.state().model.model?.project.id).toBe(id);
  expect(h.state().project.projectMessage).toContain(
    `STORED-RESULT-READ-FAILED: project \`${id}\`'s stored run was not opened: its numerical verdict could not be read (NATIVE-VERDICT-READ-FAILED). The stored run is kept unchanged and the model is open for editing.`
  );
  expect(h.state().results.historicalRun).toBeNull();
  expect(h.state().project.storedRunNotOpened).toBe(true);
  await waitFor(() => expect(sent.filter(({ command, args }) => command === "dispose_preview_mechanics_result" && args?.jobId === HANDLE)).toHaveLength(1));
  expect(isNativeJobLive(HANDLE)).toBe(false);

  // (b) Save Local Project in place: refused by the window, nothing sent to the store.
  await h.save();
  // The window's refusal, under the save's "Save failed: " (the save's catch puts the error as it is; it is not
  // this change's to word).
  expect(h.state().project.projectMessage).toMatch(/^Save failed: /);
  expect(h.state().project.projectMessage).toContain(`STORED-RESULT-READ-FAILED: Not saved. Project \`${id}\`'s stored run was not opened, and saving the project in place would replace it with no result. The stored run is kept unchanged.`);
  expect(h.writes).toEqual([]);

  // (c) Save as New Local Project under the stored id, then Replace: the store answers as its rule does for a
  // create with no result (PROJECT-ID-EXISTS first; then, with the confirmed revision, by whether the model is
  // the stored one and whether the request names the run).
  let edited = false;
  const notReplaced = `STORED-RUN-NOT-REPLACED: Not saved. Project \`${id}\` holds a stored run of this same model, and this save carries no result to put in its place. The stored run is kept unchanged. Run mechanics and save when it has finished; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, "Save as a new project".`;
  const notHeld = `STORED-RUN-NOT-HELD: Not saved. Project \`${id}\` holds a stored run that is not the run this session holds, and this save carries no result to put in its place. The stored run is kept unchanged. Model edits can be kept with File > Save Model Document…; a new solve replaces the stored run when the project is saved; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, "Save as a new project".`;
  h.store.find = (projectId) => projectId === id
    ? { project_id: id, project_name: "Invented stored", storage_mode: "sqlite_local", created_at_unix: 1, updated_at_unix: 2, revision: "invented-revision" } : null;
  h.store.refuse = (write) => write.projectId !== id ? null
    : write.confirmed === null ? `PROJECT-ID-EXISTS: project \`${id}\` is already stored; replacing it needs the user's confirmation.`
    : write.result || write.record ? null : edited && write.held !== null ? null : edited ? notHeld : notReplaced;
  async function saveAsNewThenReplace() {
    let creating!: Promise<void>;
    act(() => { creating = h.state().project.handleCreateProject(); });
    await waitFor(() => expect(h.state().project.replaceProjectPrompt).not.toBeNull());
    await act(async () => { h.state().project.replaceProjectPrompt!.choose("replace"); await creating; });
  }
  await saveAsNewThenReplace();
  expect(h.state().project.projectMessage).toBe(`Create failed: ${notReplaced}`);
  expect(h.writes.map(({ command, confirmed, held, result, record }) => ({ command, confirmed, held, result, record }))).toEqual([
    { command: "create_local_project", confirmed: null, held: null, result: false, record: false },
    { command: "create_local_project", confirmed: "invented-revision", held: null, result: false, record: false }
  ]);
  // After one edit the model is no longer the stored one: the window still names no run (the session holds
  // none), so the store refuses it as a run not held.
  await h.edit();
  edited = true;
  await saveAsNewThenReplace();
  expect(h.state().project.projectMessage).toBe(`Create failed: ${notHeld}`);
  expect(h.writes.slice(2).map(({ command, confirmed, held, result }) => ({ command, confirmed, held, result }))).toEqual([
    { command: "create_local_project", confirmed: null, held: null, result: false },
    { command: "create_local_project", confirmed: "invented-revision", held: null, result: false }
  ]);
  // And a save in place after the edit is still refused by the window, with nothing sent.
  const writes = h.writes.length;
  await h.save();
  expect(h.state().project.projectMessage).toMatch(/^Save failed: /);
  expect(h.state().project.projectMessage).toContain("STORED-RESULT-READ-FAILED: Not saved.");
  expect(h.writes).toHaveLength(writes);
}, 90_000);
