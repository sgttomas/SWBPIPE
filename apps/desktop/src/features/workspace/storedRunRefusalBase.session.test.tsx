/** DEL-02-05 REQ-028, the window's half: a save the store refused by one of its stored-run codes wrote nothing
 * (the code comes from inside the write's transaction, after the base check passed under the store's write
 * lock), so the base that write carried is put back, and the ordinary recovery from the same-model refusal
 * (Run to its end, then Save) is a save in place with that base and no prompt. A write whose reply was read but
 * cannot be verified may have been stored: its base stays retired and the next save asks, as on main.
 * Through the actual workspace session (`test/storedRunGuardSession.tsx`; the store's answers are given as the
 * store gives them, its rule being `stored_run_guard_tests.rs`); NOT a native UI witness. All data are invented. */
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

it("refused by STORED-RUN-NOT-REPLACED, then Run to its end, then Save: sent with the base it had, no prompt, written", async () => {
  const h = await storedRunGuardSession(invokeMock);
  await h.solve();
  await h.save();
  const cancelled = await h.startHeldSolve();
  act(() => { h.state().results.handleCancelRun(); });
  await act(async () => { cancelled.release(); await cancelled.done.catch(() => undefined); });
  await waitFor(() => expect(h.state().results.running).toBe(false));
  // The same model with no result: the store refuses it, writing nothing.
  h.store.refuse = (write) => !write.result && write.held === null ? `STORED-RUN-NOT-REPLACED: Not saved. Project \`${write.projectId}\` holds a stored run of this same model, and this save carries no result to put in its place.` : null;
  await h.save();
  const refused = h.writes.at(-1)!;
  expect(refused).toMatchObject({ command: "save_local_project", result: false });
  expect(refused.base).not.toBeNull();
  expect(h.state().project.projectMessage).toMatch(/^Save failed: STORED-RUN-NOT-REPLACED: /);
  h.store.refuse = null;
  await h.solve();
  await h.save();
  const recovered = h.writes.at(-1)!;
  expect(recovered).toMatchObject({ command: "native:save", result: true, confirmed: null, base: refused.base });
  expect(h.state().project.replaceProjectPrompt).toBeNull();
  expect(h.state().project.projectMessage).toContain("Saved current project model snapshot");
}, 90_000);

it("a reply that was read and cannot be verified leaves the base retired: the next save carries none", async () => {
  const h = await storedRunGuardSession(invokeMock);
  await h.solve();
  await h.save();
  await h.edit();
  h.store.mangle = () => null;
  await h.save();
  expect(h.writes.at(-1)!.base).not.toBeNull();
  h.store.mangle = null;
  await h.edit(1);
  await h.save();
  expect(h.writes.at(-1)!.base).toBeNull();
}, 90_000);

it("a store refusal by any other code leaves the base retired: the next save carries none", async () => {
  const h = await storedRunGuardSession(invokeMock);
  await h.solve();
  await h.save();
  await h.edit();
  // Not one of the stored-run codes: the base is not put back (the next save asks, as on main).
  h.store.refuse = () => "PROJECT-SAVE-TOO-LARGE: invented refusal of this write; nothing was saved.";
  await h.save();
  expect(h.writes.at(-1)!.base).not.toBeNull();
  expect(h.state().project.projectMessage).toMatch(/^Save failed: PROJECT-SAVE-TOO-LARGE: /);
  h.store.refuse = null;
  await h.edit(1);
  await h.save();
  expect(h.writes.at(-1)!.base).toBeNull();
}, 90_000);
