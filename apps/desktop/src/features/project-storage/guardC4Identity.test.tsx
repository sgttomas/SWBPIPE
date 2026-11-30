import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as hashService from "../../services/hashService";
import { createLocalProject, openLocalProject } from "../../services/projectService";
import { FIXTURE_ID, guardHarness } from "../../test-support/guardHarness";
import { workEnteredSince, type WorkStake } from "./unsavedChangesGuard";

// C4, identity is the registration key (DEL-07-11 REQ-006; review A's finding 1, review B's B1). The family: two
// batches with the same batch_id (one bound to the model's hash, one not) and two identical single changes, through
// every path that saves, copies, withdraws, counts, stakes or backs stop, with the browser preview's store read back.
// Each registration is one: identical records are two, and a shared batch_id never joins or drops two batches.
const g = guardHarness(invokeMock);
const { h } = g;
const SAME_ID = "batch:same-id";

/** The four registrations: two identical singles, and two batches named alike, one bound and one not. */
async function queueFour() {
  const single = g.coordinateIntent(61);
  act(() => { h.session.operations.handleQueueEditorIntent(structuredClone(single)); });
  act(() => { h.session.operations.handleQueueEditorIntent(structuredClone(single)); });
  const hash = await hashService.computeModelHash(h.session.model.model!);
  await act(async () => {
    expect(await h.session.operations.handleQueueOperationBatch(g.plainBatch(SAME_ID, 62, hash!.value))).toBe(true);
    expect(await h.session.operations.handleQueueOperationBatch(g.plainBatch(SAME_ID, 63))).toBe(true);
  });
  return { single: single.operation_id, bound: g.coordinateIntent(62).operation_id, unbound: g.coordinateIntent(63).operation_id };
}
const operationIds = (records: unknown[] | undefined) => (records ?? []).map((record) => (record as { operation_id: string }).operation_id).sort();
/** Takes the fixture's id in the store: a save of it meets the storage conflict. */
async function takeTheId() { await createLocalProject(structuredClone(h.session.model.model!)); }

describe("C4 family: every path keys by registration", () => {
  it("count: the prompt and the toolbar count four registrations (identical singles are two)", async () => {
    await g.render();
    await queueFour();
    expect(h.session.operations.editorIntents).toHaveLength(2);
    expect(h.session.operations.queuedBatches.filter((entry) => !entry.retired)).toHaveLength(2);
    await waitFor(() => expect(screen.getByTestId("toolbar-save-not-kept")).toHaveTextContent("4 queued changes not in the model"));
  }, 30_000);

  it("save: Save Local Project writes each registration once, and the store reads back four records", async () => {
    await g.render();
    const ids = await queueFour();
    await act(async () => { await h.session.project.handleSaveProject(); });
    const stored = await openLocalProject(FIXTURE_ID);
    expect(operationIds(stored!.editor_intents as unknown[])).toEqual([ids.single, ids.single, ids.bound, ids.unbound].sort());
  }, 30_000);

  it("copy and withdraw: Save as a new project withdraws only the bound batch (by key), keeps the unbound one of the same batch_id, and the copy reads back three records", async () => {
    await g.render();
    const ids = await queueFour();
    await takeTheId();
    let saving: Promise<void> = Promise.resolve();
    act(() => { saving = h.session.project.handleSaveProject(); });
    // The dialog names the one withdrawal (its batch_id once, not once per batch of that name).
    const withdraws = await screen.findByTestId("replace-project-save-as-new-withdraws");
    expect(withdraws.textContent!.match(new RegExp(SAME_ID, "g"))).toHaveLength(1);
    expect(withdraws).toHaveTextContent(/withdraws queued batch batch:same-id:/);
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await act(async () => { await saving; });
    const copyId = h.session.model.model!.project.id;
    expect(copyId).toMatch(new RegExp(`^${FIXTURE_ID}:copy-`));
    expect(h.session.operations.queuedBatches.map((entry) => [entry.batch.operations[0].operation_id, Boolean(entry.retired)])).toEqual([[ids.bound, true], [ids.unbound, false]]);
    const copied = await openLocalProject(copyId);
    expect(operationIds(copied!.editor_intents as unknown[])).toEqual([ids.single, ids.single, ids.unbound].sort());
    // The source's stored project is as it was.
    expect(operationIds((await openLocalProject(FIXTURE_ID))!.editor_intents as unknown[])).toEqual([]);
    // Dismissing the withdrawn notice removes that registration only.
    const retired = h.session.operations.queuedBatches.find((entry) => entry.retired)!;
    act(() => { h.session.operations.handleDismissRetiredBatch(retired.key); });
    expect(h.session.operations.queuedBatches.map((entry) => entry.batch.operations[0].operation_id)).toEqual([ids.unbound]);
  }, 30_000);

  it("stake and continuation: Save, then quit, through the copy: the withdrawn registration is missing from the write, so the quit stops and names it", async () => {
    await g.render();
    await queueFour();
    await takeTheId();
    g.native(true);
    // The browser route's store answers this native-flagged session's storage commands.
    g.overlayHost(async (command, args, next) => {
      if (command === "find_local_project") return (args.projectId === FIXTURE_ID) ? { project_id: FIXTURE_ID, project_name: "Stored", storage_mode: "local_sqlite", created_at_unix: 1, updated_at_unix: 2, revision: "rev:stored", saved_state_count: 0 } : null;
      if (command === "save_local_project" && (args.request as { model: { project: { id: string } } }).model.project.id === FIXTURE_ID) throw `PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`;
      return next();
    });
    const id = g.closeRequest("quit");
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^4 queued changes are not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(g.answer(id)).toEqual({ requestId: id, proceed: false }));
    // Said once the session has rendered the adopted copy (rule b: no claim of edits the copy does not have).
    // The copy is the project now open, and the sentence names it (repair e).
    await waitFor(() => expect(g.projectMessage()).toMatch(/the save withdrew queued batch batch:same-id, prepared on the old project's model; nothing was closed\. The window is now on the saved copy, ".+" \(project:run-sheet-authoring:copy-[^)]+\)/));
    // The copy carried the other three (the singles both, the unbound batch).
    expect(h.host.saves.at(-1)).toHaveLength(3);
  }, 30_000);

  it("stake: two identical records are two registrations, and a third identical one is entered work (by key, not by content)", () => {
    const stake = (queued: string[]): WorkStake => ({ model: "m", edited: false, queued, sheet: new Set() });
    const decided = stake(["intent:editor-intent-1", "intent:editor-intent-2", "batch:operation-batch-1#0", "batch:operation-batch-2#0"]);
    expect(workEnteredSince(decided, stake([...decided.queued]))).toBe(false);
    // A further single change identical in content to the first two has its own queue id.
    expect(workEnteredSince(decided, stake([...decided.queued, "intent:editor-intent-3"]))).toBe(true);
    // A second batch named like the first is its own registration key.
    expect(workEnteredSince(decided, stake([...decided.queued, "batch:operation-batch-3#0"]))).toBe(true);
    // Removing one registration is not entered work.
    expect(workEnteredSince(decided, stake(decided.queued.slice(1)))).toBe(false);
  });
});
