/** DEL-02-05 REQ-028, the window's half: a project save or create while a solve runs would store no result
 * (the solve's start cleared it), so it is refused before anything is sent, in every mode: Save Local Project
 * (the menu and the shortcut), Save as New Local Project, the copy chosen at the Replace prompt, and the
 * unsaved-changes prompt's Save first, whose command then does not go ahead. "A solve runs" is read from the
 * solve gate at the call: the bundled reference's load holds the gate too, and a save then is not refused by
 * this check. Through the actual workspace session (`test/storedRunGuardSession.tsx`); NOT a native UI
 * witness. All data are invented. */
import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
const invokeMock = vi.hoisted(() => vi.fn());
const reference = vi.hoisted(() => ({ hold: null as Promise<void> | null, arrived: null as (() => void) | null }));
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock, { nativeReopen: "actual" }) }));
vi.mock("../../services/previewService", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../services/previewService")>();
  return {
    ...actual,
    loadBundledMechanicsReference: async (...args: Parameters<typeof actual.loadBundledMechanicsReference>) => {
      reference.arrived?.();
      if (reference.hold) await reference.hold;
      return actual.loadBundledMechanicsReference(...args);
    }
  };
});
import { resetSessionResultCustodyForTests } from "../../services/previewService";
import { NATIVE_OPEN_PROJECT_COMMAND } from "../../services/nativeReopen";
import { PROJECT_SAVE_SOLVE_RUNNING, storedRunGuardSession } from "../../test/storedRunGuardSession";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  invokeMock.mockReset();
  resetSessionResultCustodyForTests();
  window.localStorage.clear();
  reference.hold = null;
  reference.arrived = null;
  delete (window as Json).__TAURI_INTERNALS__;
});

describe("a project save or create while a solve runs is refused before anything is sent", () => {
  it("Save Local Project and Save as New Local Project; once the solve has finished, the save carries its result", async () => {
    const h = await storedRunGuardSession(invokeMock);
    await h.solve();
    await h.save();
    expect(h.writes.map((write) => write.command)).toEqual(["native:save"]);
    const { release, done } = await h.startHeldSolve();
    await h.save();
    expect(h.state().project.projectMessage).toBe(PROJECT_SAVE_SOLVE_RUNNING);
    expect(h.state().project.projectOperation).toBe("save_failed");
    await h.create();
    expect(h.state().project.projectMessage).toBe(PROJECT_SAVE_SOLVE_RUNNING);
    expect(h.state().project.projectOperation).toBe("create_failed");
    expect(h.writes).toHaveLength(1);
    await act(async () => { release(); await done; });
    await waitFor(() => expect(h.state().results.running).toBe(false));
    await h.save();
    expect(h.writes.map((write) => [write.command, write.result])).toEqual([["native:save", true], ["native:save", true]]);
  }, 90_000);

  it("the copy chosen at the Replace prompt (\"Save as a new project\")", async () => {
    const h = await storedRunGuardSession(invokeMock);
    const id = h.model.project.id;
    h.store.find = (projectId) => projectId === id
      ? { project_id: id, project_name: "Invented stored", storage_mode: "sqlite_local", created_at_unix: 1, updated_at_unix: 2, revision: "invented-revision" } : null;
    h.store.refuse = (write) => write.projectId === id && write.confirmed === null ? `PROJECT-ID-EXISTS: project \`${id}\` is already stored; replacing it needs the user's confirmation.` : null;
    let saving!: Promise<void>;
    act(() => { saving = h.state().project.handleSaveProject(); });
    await waitFor(() => expect(h.state().project.replaceProjectPrompt).not.toBeNull());
    const { release, done } = await h.startHeldSolve();
    await act(async () => { h.state().project.replaceProjectPrompt!.choose("save-as-new"); await saving; });
    expect(h.state().project.projectMessage).toBe(PROJECT_SAVE_SOLVE_RUNNING);
    expect(h.state().project.projectOperation).toBe("save_as_new_failed");
    expect(h.writes.map((write) => write.projectId)).toEqual([id]);
    expect(h.state().model.model!.project.id).toBe(id);
    await act(async () => { release(); await done; });
  }, 90_000);

  it("a solve started while the conflicting project is fetched, or while the Replace prompt is open: Replace sends nothing", async () => {
    for (const when of ["fetching", "prompt open"] as const) {
      const h = await storedRunGuardSession(invokeMock);
      const id = h.model.project.id;
      let fetched!: () => void;
      const fetching = new Promise<void>((resolve) => { fetched = resolve; });
      const entry = { project_id: id, project_name: "Invented stored", storage_mode: "sqlite_local", created_at_unix: 1, updated_at_unix: 2, revision: "invented-revision" };
      h.store.find = async (projectId) => {
        if (projectId !== id) return null;
        if (when === "fetching") await fetching;
        return entry;
      };
      h.store.refuse = (write) => write.projectId === id && write.confirmed === null ? `PROJECT-ID-EXISTS: project \`${id}\` is already stored; replacing it needs the user's confirmation.` : null;
      let saving!: Promise<void>;
      act(() => { saving = h.state().project.handleSaveProject(); });
      await waitFor(() => expect(h.writes).toHaveLength(1));
      if (when === "prompt open") await waitFor(() => expect(h.state().project.replaceProjectPrompt).not.toBeNull());
      const { release, done } = await h.startHeldSolve();
      if (when === "fetching") { await act(async () => { fetched(); }); await waitFor(() => expect(h.state().project.replaceProjectPrompt).not.toBeNull()); }
      await act(async () => { h.state().project.replaceProjectPrompt!.choose("replace"); await saving; });
      expect(h.state().project.projectMessage, when).toBe(PROJECT_SAVE_SOLVE_RUNNING);
      expect(h.state().project.projectOperation, when).toBe("save_failed");
      expect(h.state().project.replaceProjectPrompt, when).toBeNull();
      expect(h.writes.map((write) => write.confirmed), when).toEqual([null]);
      await act(async () => { release(); await done; });
      cleanup();
      invokeMock.mockReset();
      resetSessionResultCustodyForTests();
    }
  }, 90_000);

  it("a solve started while the conflicting project is fetched, which is then gone: the write is not sent", async () => {
    const h = await storedRunGuardSession(invokeMock);
    const id = h.model.project.id;
    let fetched!: () => void;
    const fetching = new Promise<void>((resolve) => { fetched = resolve; });
    h.store.find = async (projectId) => { if (projectId === id) await fetching; return null; };
    h.store.refuse = (write) => write.projectId === id && write.confirmed === null && h.writes.length === 1 ? `PROJECT-ID-EXISTS: project \`${id}\` is already stored; replacing it needs the user's confirmation.` : null;
    let saving!: Promise<void>;
    act(() => { saving = h.state().project.handleSaveProject(); });
    await waitFor(() => expect(h.writes).toHaveLength(1));
    const { release, done } = await h.startHeldSolve();
    await act(async () => { fetched(); await saving; });
    expect(h.state().project.projectMessage).toBe(PROJECT_SAVE_SOLVE_RUNNING);
    expect(h.writes).toHaveLength(1);
    await act(async () => { release(); await done; });
  }, 90_000);

  it("the unsaved-changes prompt's Save first: refused, and the open it was for does not go ahead", async () => {
    const h = await storedRunGuardSession(invokeMock);
    await h.solve();
    await h.save();
    await h.edit();
    const { release, done } = await h.startHeldSolve();
    let opening!: Promise<void>;
    act(() => { opening = h.state().project.handleOpenProject("project:invented-other"); });
    await waitFor(() => expect(h.state().project.unsavedChangesPrompt).not.toBeNull());
    await act(async () => { h.state().project.unsavedChangesPrompt!.choose("save"); await opening; });
    expect(h.writes).toHaveLength(1);
    expect(invokeMock.mock.calls.filter(([command]) => command === NATIVE_OPEN_PROJECT_COMMAND)).toHaveLength(0);
    expect(h.state().model.model!.project.id).toBe(h.model.project.id);
    expect(h.state().project.projectMessage).toMatch(/^Not opened: the local project was not saved/);
    await act(async () => { release(); await done; });
  }, 90_000);

  it("a Run that was stopped, at once or while its solve ran, leaves nothing refused: the next save is sent", async () => {
    const h = await storedRunGuardSession(invokeMock);
    // Cancelled in the same turn as the press (the Solve request's check may still be pending).
    let done!: Promise<unknown>;
    act(() => { done = h.state().results.handleRun(); h.state().results.handleCancelRun(); });
    await act(async () => { await done; });
    await waitFor(() => expect(h.state().results.running).toBe(false));
    await h.save();
    expect(h.state().project.projectMessage).not.toBe(PROJECT_SAVE_SOLVE_RUNNING);
    expect(h.writes).toHaveLength(1);
    // Cancelled while its solve ran.
    const held = await h.startHeldSolve();
    act(() => { h.state().results.handleCancelRun(); });
    await act(async () => { held.release(); await held.done.catch(() => undefined); });
    await waitFor(() => expect(h.state().results.running).toBe(false));
    await h.save();
    expect(h.state().project.projectMessage).not.toBe(PROJECT_SAVE_SOLVE_RUNNING);
    expect(h.writes).toHaveLength(2);
  }, 90_000);

  it("is not the check that answers a save while the bundled reference loads (no solve runs then)", async () => {
    const h = await storedRunGuardSession(invokeMock);
    let releaseReference!: () => void;
    reference.hold = new Promise<void>((resolve) => { releaseReference = resolve; });
    const arrived = new Promise<void>((resolve) => { reference.arrived = resolve; });
    let inspecting!: Promise<void>;
    act(() => { inspecting = h.state().results.handleInspectBundledReference(); });
    await arrived;
    await h.save();
    expect(h.state().project.projectMessage).not.toBe(PROJECT_SAVE_SOLVE_RUNNING);
    expect(h.writes).toHaveLength(1);
    await act(async () => { releaseReference(); await inspecting; });
  }, 90_000);

  it("a headroom refusal, then a solve started in the ingress's pause: the request is retired, nothing more is sent, and the base stands", async () => {
    // The ingress re-sends a write refused with the pool's typed headroom_insufficient (nativeIngress.ts); before each
    // re-send it asks the session whether a solve runs. The refusal is made before the command reaches its store
    // (stored_run_guard_tests: a_headroom_refusal_of_a_project_write_never_reaches_the_store), so the retired
    // request wrote nothing and the base it carried is put back.
    const h = await storedRunGuardSession(invokeMock);
    await h.solve();
    await h.save();
    const stored = h.writes.length;
    const forward = invokeMock.getMockImplementation()!;
    const writeCommands = new Set(["create_local_project", "save_local_project", "save_preview_mechanics_job_local_project", "save_restored_result_local_project"]);
    const attempts: { command: string; base: string | null }[] = [];
    let refuseNext = true;
    let arrived!: () => void;
    let refuse!: () => void;
    const atIngress = new Promise<void>((resolve) => { arrived = resolve; });
    const refused = new Promise<void>((resolve) => { refuse = resolve; });
    invokeMock.mockImplementation(async (command: string, args: Json, options?: unknown) => {
      if (writeCommands.has(command)) {
        attempts.push({ command, base: args.expectedBase ?? args.request?.expected_base ?? null });
        if (refuseNext) {
          refuseNext = false;
          arrived();
          await refused;
          throw { code: "RESOURCE_UNAVAILABLE", refusal: { kind: "headroom_insufficient", required_bytes: 2, available_bytes: 1 }, pool: null };
        }
      }
      return forward(command, args, options);
    });
    let saving!: Promise<void>;
    act(() => { saving = h.state().project.handleSaveProject(); });
    await atIngress;
    const held = await h.startHeldSolve();
    try {
      await act(async () => { refuse(); await saving; });
      expect(attempts).toHaveLength(1);
      expect(h.writes).toHaveLength(stored);
      expect(h.state().project.projectMessage).toBe(PROJECT_SAVE_SOLVE_RUNNING);
      expect(h.state().project.projectOperation).toBe("save_failed");
      expect(h.state().project.replaceProjectPrompt).toBeNull();
    } finally {
      await act(async () => { held.release(); await held.done; });
    }
    await waitFor(() => expect(h.state().results.running).toBe(false));
    // The solve has ended: the next save is sent with the base the retired request carried, opens no prompt, and is written.
    await h.save();
    expect(attempts).toHaveLength(2);
    expect(attempts[0]!.base).not.toBeNull();
    expect(attempts[1]!.base).toBe(attempts[0]!.base);
    expect(h.state().project.replaceProjectPrompt).toBeNull();
    expect(h.writes).toHaveLength(stored + 1);
    expect(h.writes.at(-1)).toMatchObject({ confirmed: null, base: attempts[0]!.base, result: true });
    expect(h.state().project.projectMessage).not.toBe(PROJECT_SAVE_SOLVE_RUNNING);
  }, 90_000);
});
