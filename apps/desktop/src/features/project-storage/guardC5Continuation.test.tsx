import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as hashService from "../../services/hashService";
import { FIXTURE_ID, OTHER, guardHarness } from "../../test-support/guardHarness";

// C5, save-then-continue continues only when everything at stake was written (DEL-07-11 REQ-006; review B's B1
// and P7). One decision, `saveContinuation` in workspaceSession.ts, read by the guard's Save first for every
// guarded command. The family: every way a save chosen in the unsaved-changes prompt can end, against every kind of
// continuation (Quit, window close, a replacing open, a create), reading what each continuation then did and what
// the window says.
const g = guardHarness(invokeMock);
const { h } = g;

type Ending = { name: string; proceeds: boolean; says?: RegExp; prepare?: () => Promise<void>; arm?: () => void; during?: () => Promise<void> };
const COPY_ID = (args: Record<string, unknown>) => (args.request as { model: { project: { id: string } } }).model.project.id;
const ENDINGS: Ending[] = [
  { name: "the save landed, verified and confirmed", proceeds: true },
  { name: "the write was refused", proceeds: false, says: /the local project was not saved/,
    arm: () => g.overlayHost((command, _args, next) => { if (command === "save_local_project") throw new Error("STORE-WRITE-FAILED: invented"); return next(); }) },
  { name: "the storage conflict was cancelled", proceeds: false, says: /the local project was not saved/,
    arm: () => g.collideOnSave(), during: async () => { fireEvent.click(await screen.findByTestId("replace-project-cancel")); } },
  { name: "the reply did not verify", proceeds: false, says: /: the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced\. Nothing was closed or replaced, and the working model and 1 queued change were kept\. To see whether it does, open File > Open Local Project… and read when this project was last saved\.$/,
    arm: () => g.overlayHost(async (command, _args, next) => command === "save_local_project" ? { ...(await next() as object), project_envelope_hash: { value: `sha256:${"0".repeat(64)}` } } : next()) },
  { name: "the copy withdrew a batch bound to the model", proceeds: false, says: /the save withdrew queued batch batch:c5-bound, prepared on the old project's model/,
    prepare: async () => { const hash = await hashService.computeModelHash(h.session.model.model!); await act(async () => { await h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c5-bound", 52, hash!.value)); }); },
    arm: () => g.collideOnSave(), during: async () => { fireEvent.click(await screen.findByTestId("replace-project-save-as-new")); } },
  { name: "the copy kept everything", proceeds: true,
    prepare: async () => { await act(async () => { await h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c5-unbound", 53)); }); },
    arm: () => g.collideOnSave(), during: async () => { fireEvent.click(await screen.findByTestId("replace-project-save-as-new")); } },
  { name: "work was entered while it ran (a queued change applied)", proceeds: false, says: /work was entered while the save ran/,
    prepare: async () => { g.queueChange(54); },
    arm: () => { h.host.pendingSave = g.deferred(); },
    during: async () => {
      await waitFor(() => expect(h.host.saves.length).toBeGreaterThan(0));
      g.native(false);
      const intent = h.session.operations.editorIntents.find((candidate) => candidate.operation_id === g.coordinateIntent(54).operation_id)!;
      await act(async () => { await h.session.operations.handleApplyIntent(intent); });
      g.native(true);
      await act(async () => { h.host.pendingSave!.resolve(undefined); });
    } },
  { name: "a change was submitted while the question was open", proceeds: false, says: /a change was submitted while the question was open/,
    arm: () => { act(() => { h.session.operations.handleQueueEditorIntent(g.coordinateIntent(55)); }); } }
];
type Continuation = { name: string; start: () => number | null; went: (id: number | null) => boolean; refused: string };
const CONTINUATIONS: Continuation[] = [
  { name: "Quit", start: () => g.closeRequest("quit"), went: (id) => g.answer(id!)?.proceed === true, refused: "Not quit" },
  { name: "window close", start: () => g.closeRequest("window"), went: (id) => g.answer(id!)?.proceed === true, refused: "Window not closed" },
  { name: "Open Most Recent Local Project", start: () => { g.menu("file.open-local"); return null; }, went: () => h.session.model.model!.project.id === OTHER.project.id, refused: "Not opened" },
  { name: "New Blank Project", start: () => { g.menu("file.new-blank"); return null; }, went: () => screen.queryByTestId("project-units-dialog") !== null, refused: "Not created" }
];

describe("C5 family: every save ending × every continuation", () => {
  const cases = ENDINGS.flatMap((ending) => CONTINUATIONS.map((continuation) => ({ ending, continuation, label: `${ending.name} × ${continuation.name}` })));
  it.each(cases)("$label", async ({ ending, continuation }) => {
    await g.render();
    g.queueChange(51);
    await ending.prepare?.();
    g.native(true);
    const id = continuation.start();
    await screen.findByTestId("unsaved-changes-prompt");
    ending.arm?.();
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    await ending.during?.();
    if (id !== null) await waitFor(() => expect(g.answer(id)).toBeDefined());
    else await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle(80);
    expect(continuation.went(id)).toBe(ending.proceeds);
    if (!ending.proceeds) {
      expect(g.projectMessage()).toMatch(new RegExp(`^${continuation.refused}: `));
      expect(g.projectMessage()).toMatch(ending.says!);
      // Words follow state (rule b): "unsaved edits" is said only while the working model has them.
      if (g.projectMessage().includes("unsaved edits")) expect(h.session.project.modelEdited).toBe(true);
      // Nothing at stake was lost: the queued change is still in the window.
      expect(h.session.operations.editorIntents.some((intent) => intent.operation_id === g.coordinateIntent(51).operation_id)).toBe(true);
    }
  }, 30_000);
});

describe("C5: the decision is made in one place", () => {
  it("saveContinuation is the only reader of a landed save for the guard's Save first", async () => {
    const { readFileSync } = await import("node:fs");
    const { resolve } = await import("node:path");
    const session = readFileSync(resolve(__dirname, "../workspace/workspaceSession.ts"), "utf8");
    // The guard's Save first is given the save and the decision together, and nothing else decides it.
    // (DEL-07-11 REQ-011: the save-first continues the guarded command, `guardedCommand`; the anchor follows the call.)
    expect(session).toMatch(/saveLocalProject: async \(stake\) => saveContinuation\(stake, await saveLocalProjectFirst\(false, guardedCommand\.current\)\)/);
    expect(session.match(/saveContinuation\(/g)).toHaveLength(2);
    const guard = readFileSync(resolve(__dirname, "unsavedChangesGuard.ts"), "utf8");
    expect(guard).not.toMatch(/thisWriteConfirmed|landed\.verified|projectSaveLanded/);
  });
});
export { FIXTURE_ID };

describe("C5: a change submitted while the question is open stops the command; the command chosen again asks about it, and Save then completes", () => {
  it.each(CONTINUATIONS)("$name", async (continuation) => {
    await g.render();
    g.queueChange(51);
    g.native(true);
    const first = continuation.start();
    await screen.findByTestId("unsaved-changes-prompt");
    // Pressed while the question is open: held at the gate (C1).
    let outcome: string | undefined;
    act(() => { outcome = h.session.operations.handleQueueEditorIntent(g.coordinateIntent(56)); });
    expect(outcome).toBe("held");
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    if (first !== null) await waitFor(() => expect(g.answer(first)).toBeDefined());
    else await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle(80);
    // The command stops, and says why; the change is then added.
    expect(continuation.went(first)).toBe(false);
    expect(g.projectMessage()).toMatch(new RegExp(`^${continuation.refused}: a change was submitted while the question was open\\.`));
    await waitFor(() => expect(h.session.operations.editorIntents.some((intent) => intent.operation_id === g.coordinateIntent(56).operation_id)).toBe(true));
    // The same command chosen again asks, counting the added change as work at stake.
    const again = continuation.start();
    expect(await screen.findByTestId("unsaved-changes-queued")).toHaveTextContent(/^2 queued changes are not in the model\./);
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    if (again !== null) await waitFor(() => expect(g.answer(again)).toBeDefined());
    else await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle(80);
    // Save and continue completes, and the save carried both changes.
    expect(continuation.went(again)).toBe(true);
    expect(JSON.stringify(h.host.saves.at(-1))).toContain(g.coordinateIntent(56).operation_id);
  }, 30_000);
});
