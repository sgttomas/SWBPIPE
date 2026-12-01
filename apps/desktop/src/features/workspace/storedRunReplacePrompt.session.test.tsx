/** DEL-02-05 REQ-028, route B in the window: File > Save as New Local Project under a stored id. The create
 * carries no base, so the store answers PROJECT-ID-EXISTS first and the Replace prompt opens; the Replace (the
 * confirmed revision) is refused by the store's stored-run rule, whose sentence the status line shows after
 * "Create failed: " (the prompt does not route it); the prompt's middle button ("Save as a new project") writes
 * the model under a new id. The store's answers are given here as the store gives them (its rule is
 * `stored_run_guard_tests.rs`). Through the actual workspace session; NOT a native UI witness. All data are
 * invented. */
import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock, { nativeReopen: "actual" }) }));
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

it("the prompt opens; Replace is refused by the store's sentence; Save as a new project writes a new id", async () => {
  const h = await storedRunGuardSession(invokeMock);
  const id = h.model.project.id;
  const held = `STORED-RUN-NOT-HELD: Not saved. Project \`${id}\` holds a stored run that is not the run this session holds, and this save carries no result to put in its place.`;
  h.store.find = (projectId) => projectId === id
    ? { project_id: id, project_name: "Invented stored", storage_mode: "sqlite_local", created_at_unix: 1, updated_at_unix: 2, revision: "invented-revision" } : null;
  h.store.refuse = (write) => write.projectId !== id ? null
    : write.confirmed === null ? `PROJECT-ID-EXISTS: project \`${id}\` is already stored; replacing it needs the user's confirmation.` : held;
  let creating!: Promise<void>;
  act(() => { creating = h.state().project.handleCreateProject(); });
  await waitFor(() => expect(h.state().project.replaceProjectPrompt).not.toBeNull());
  await act(async () => { h.state().project.replaceProjectPrompt!.choose("replace"); await creating; });
  expect(h.state().project.projectMessage).toBe(`Create failed: Error: ${held}`);
  expect(h.writes.map((write) => [write.projectId, write.confirmed])).toEqual([[id, null], [id, "invented-revision"]]);
  act(() => { creating = h.state().project.handleCreateProject(); });
  await waitFor(() => expect(h.state().project.replaceProjectPrompt).not.toBeNull());
  await act(async () => { h.state().project.replaceProjectPrompt!.choose("save-as-new"); await creating; });
  const copy = h.writes.at(-1)!;
  expect(copy.command).toBe("create_local_project");
  expect(copy.projectId).toMatch(new RegExp(`^${id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}:copy-`));
  expect(copy.held).toBeNull();
}, 90_000);
