/** DEL-02-05 REQ-028, the window's half: the name of the stored run this session holds for its project (the
 * SHA-256 of the stored texts, as the store's reply gives it). It is taken from a save's or create's reply
 * that stored a run, and from an open whose restored run the session adopts; it survives an edit, an undo,
 * Open State and a solve's start; it is cleared by a reply saying the store holds no run, by an open that
 * commits without a restored run, and by Open Model Document (as an autosave recovery or an MBF adopt). A
 * write sends it only for its project and only when the model changed since it was held (an edit and its
 * undo, or an Open State, count as a change): the store refuses a save of the same model with no result
 * whatever it names. The project's refused-run marker is cleared where a save's reply stores a run.
 * Through the actual workspace session (`test/storedRunGuardSession.tsx`; the store's own rule is
 * `stored_run_guard_tests.rs`); NOT a native UI witness. All data are invented. */
import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock, { nativeReopen: "actual" }) }));
import { resetSessionResultCustodyForTests } from "../../services/previewService";
import { computeModelHash } from "../../services/hashService";
import { REFUSED_OPEN, storedRunGuardSession } from "../../test/storedRunGuardSession";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  invokeMock.mockReset();
  resetSessionResultCustodyForTests();
  window.localStorage.clear();
  delete (window as Json).__TAURI_INTERNALS__;
});

/** A save of the session's run, then the name the store gave it. */
async function savedRun(h: Awaited<ReturnType<typeof storedRunGuardSession>>) {
  await h.solve();
  await h.save();
  const stored = h.writes.at(-1)!;
  expect(stored).toMatchObject({ command: "native:save", result: true, held: null });
  return h.state();
}

const lastHeld = (h: Awaited<ReturnType<typeof storedRunGuardSession>>) => h.writes.at(-1)!.held;

describe("the stored run this session holds, by name", () => {
  it("is taken from a save that stored a run and sent after an edit; a reply that stores no run clears it", async () => {
    const h = await storedRunGuardSession(invokeMock);
    await savedRun(h);
    const named = invokeMock.mock.calls.filter(([command]) => command === "save_preview_mechanics_job_local_project").length;
    expect(named).toBe(1);
    await h.edit();
    await h.save();
    expect(h.writes.at(-1)).toMatchObject({ command: "save_local_project", result: false });
    const held = lastHeld(h);
    expect(held).toEqual({ result_sha256: expect.stringMatching(/^[0-9a-f]{64}$/), record_sha256: expect.stringMatching(/^[0-9a-f]{64}$/) });
    // That save stored no run (its reply names none): the name is gone.
    await h.edit(1);
    await h.save();
    expect(lastHeld(h)).toBeNull();
  }, 90_000);

  it("survives a solve's start, a cancelled solve and an undo; it is sent only once the model changed", async () => {
    const h = await storedRunGuardSession(invokeMock);
    await savedRun(h);
    const { release, done } = await h.startHeldSolve();
    act(() => { h.state().results.handleCancelRun(); });
    await act(async () => { release(); await done.catch(() => undefined); });
    await waitFor(() => expect(h.state().results.running).toBe(false));
    expect(h.state().results.result).toBeNull();
    // The unchanged model after a cancelled re-solve: nothing named, and the store refuses it as the same model's
    // run (answered here as the store answers it; the rule itself is stored_run_guard_tests.rs).
    h.store.refuse = (write) => !write.result && write.held === null ? `STORED-RUN-NOT-REPLACED: Not saved. Project \`${write.projectId}\` holds a stored run of this same model, and this save carries no result to put in its place.` : null;
    await h.save();
    expect(h.writes.at(-1)).toMatchObject({ command: "save_local_project", result: false, held: null });
    expect(h.state().project.projectMessage).toMatch(/^Save failed: Error: STORED-RUN-NOT-REPLACED: /);
    // An edit and its undo: the model is the stored one again, and the name is sent (the store still refuses it).
    await h.edit();
    h.undo();
    await h.save();
    expect(lastHeld(h)).not.toBeNull();
  }, 90_000);

  it("survives Open State, which counts as a change of the model", async () => {
    const h = await storedRunGuardSession(invokeMock);
    await savedRun(h);
    const named = structuredClone(h.state().model.model!);
    named.nodes[1].position.z += 0.25;
    const hash = (await computeModelHash(named))!.value;
    const summary = { project_id: named.project.id, state_id: "state:invented", state_kind: "design_snapshot", created_at: "2026-12-01T00:00:00Z", parent_state_id: null,
      model_hash: hash, record_hash: "sha256:invented", labels_updated_at: "2026-12-01T00:00:00Z", child_state_ids: [], analysis_status: [], state_name: "Invented", tags: [], notes: [], assumptions: [] };
    h.store.states = [summary];
    h.store.readState = () => ({ state: summary, record: {}, model: named, model_document_version: { status: "current", source_schema_version: named.schema_version, target_schema_version: named.schema_version, detail: "" } });
    await act(async () => { await h.state().project.history.refreshStates(named.project.id); });
    await act(async () => { expect(await h.state().project.history.openState("state:invented")).toBe(true); });
    await h.save();
    expect(lastHeld(h)).not.toBeNull();
  }, 90_000);

  it("a refused open's marker is cleared where a save stores a run: refused open, solve, save, edit, save is sent with the name", async () => {
    const h = await storedRunGuardSession(invokeMock);
    await h.open(REFUSED_OPEN.stored_run);
    expect(h.state().project.storedRunNotOpened).toBe(true);
    await h.solve();
    await h.save();
    expect(h.writes.at(-1)).toMatchObject({ command: "native:save", result: true });
    await waitFor(() => expect(h.state().project.storedRunNotOpened).toBe(false));
    await h.edit();
    await h.save();
    expect(h.state().project.projectMessage).not.toMatch(/STORED-RESULT-RESTORE-REFUSED/);
    expect(h.writes.at(-1)).toMatchObject({ command: "save_local_project", result: false });
    expect(lastHeld(h)).not.toBeNull();
  }, 90_000);

  it("is cleared by an open that commits with no restored run, and by Open Model Document of the same project", async () => {
    for (const reopen of ["open", "document"] as const) {
      const h = await storedRunGuardSession(invokeMock);
      await savedRun(h);
      if (reopen === "open") await h.open({ state: "none" });
      else await h.openDocument(h.state().model.model!);
      expect(h.state().model.model!.project.id).toBe(h.model.project.id);
      await h.edit();
      await h.save();
      expect(h.writes.at(-1)!.held, reopen).toBeNull();
      cleanup();
      invokeMock.mockReset();
      resetSessionResultCustodyForTests();
    }
  }, 90_000);

  it("is not changed by an open that was not adopted", async () => {
    const h = await storedRunGuardSession(invokeMock);
    await savedRun(h);
    // The open is read while the person edits the model: it is not adopted, and the name stands.
    let arrived!: () => void;
    const reading = new Promise<void>((resolve) => { arrived = resolve; });
    let finish!: () => void;
    h.native.arrived = arrived;
    h.native.open = new Promise<void>((resolve) => { finish = resolve; });
    h.native.opened = { ...structuredClone(REFUSED_OPEN), model: structuredClone(h.model), summary: { ...REFUSED_OPEN.summary, project_id: h.model.project.id }, stored_run: { state: "none" } };
    let opening!: Promise<void>;
    act(() => { opening = h.state().project.handleOpenProject(h.model.project.id); });
    await reading;
    await h.edit();
    await act(async () => { finish(); await opening; });
    expect(h.state().project.projectOperation).toBe("open_superseded");
    await h.save();
    expect(lastHeld(h)).not.toBeNull();
  }, 90_000);
});
