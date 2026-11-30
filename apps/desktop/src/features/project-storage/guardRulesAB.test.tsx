import { act, fireEvent, render as renderComponent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as bulkChangeModule from "../bulk-change/bulkChange";
import { FIXTURE_ID, OTHER, guardHarness } from "../../test-support/guardHarness";
import { QuitWhileBusyPrompt, UnsavedChangesPrompt } from "./UnsavedChangesPrompt";
import { HAND_OVER_TITLE, NO_UNAPPLIED_WORK, atStakeSentences, type UnappliedWork } from "./unsavedChangesGuard";

// The repair's rules a and b (DEL-07-11 REQ-006; review A's findings 8, 9 and 11, review B's F2, F4 and N1).
// a. One question at a time: only the foreground question takes keys, and a press on a backdrop does not move focus.
// b. Words follow state: the busy question's words track the running operation and close when it ends; the toolbar
//    names no Cancel; a "Not queued" report is said only in the project session it was raised in; a form in a hidden
//    tab panel is not "shown", so what it did not queue is said beside the review queue.
const g = guardHarness(invokeMock);
const { h } = g;

describe("rule a: one question at a time", () => {
  it("the storage conflict of a chosen save closes the busy question waiting on it (as Keep waiting); only one question is modal, and Escape answers it", async () => {
    await g.render();
    await g.applyEdit(41);
    g.native(true);
    // The save chosen in the prompt is held at its write, then refused for the stored id: the conflict dialog.
    const refusal = g.deferred<never>();
    const stored = { project_id: FIXTURE_ID, project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1, updated_at_unix: 2, revision: "rev:stored", saved_state_count: 0 };
    g.overlayHost((command, args, next) => {
      if (command === "find_local_project") return args.projectId === FIXTURE_ID ? stored : null;
      if (command === "save_local_project" && (args.request as { confirmed_revision?: string | null }).confirmed_revision == null) return refusal.promise;
      return next();
    });
    const first = g.closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "save_local_project")).toBe(true));
    g.closeRequest("quit", first);
    expect(await screen.findByTestId("quit-while-busy-prompt")).toBeInTheDocument();
    await act(async () => { refusal.reject(`PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`); });
    await screen.findByTestId("replace-project-prompt");
    await waitFor(() => expect(screen.queryByTestId("quit-while-busy-prompt")).not.toBeInTheDocument());
    expect(document.querySelectorAll('[aria-modal="true"]')).toHaveLength(1);
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByTestId("replace-project-prompt")).not.toBeInTheDocument());
    await waitFor(() => expect(g.answer(first)).toEqual({ requestId: first, proceed: false }));
  }, 30_000);

  it("two questions in the document: only the foreground one takes Escape and Tab, and the older one takes them again once it is the foreground", () => {
    const older = vi.fn();
    const newer = vi.fn();
    const unapplied: UnappliedWork = { ...NO_UNAPPLIED_WORK, queuedChanges: 1 };
    const view = renderComponent(<UnsavedChangesPrompt prompt={{ action: "Quitting SWBPIPE", verb: "quit", edited: false, unapplied, opener: null, choose: older }} />);
    const busy = renderComponent(<QuitWhileBusyPrompt prompt={{ verb: "quit", running: "The save", opener: null, choose: newer }} />);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(newer).toHaveBeenCalledWith("wait");
    expect(older).not.toHaveBeenCalled();
    busy.unmount();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(older).toHaveBeenCalledWith("cancel");
    view.unmount();
  });

  it("a press on a question's backdrop does not move focus from its default button", () => {
    const choose = vi.fn();
    renderComponent(<UnsavedChangesPrompt prompt={{ action: "Quitting SWBPIPE", verb: "quit", edited: true, unapplied: NO_UNAPPLIED_WORK, opener: null, choose }} />);
    const cancel = screen.getByTestId("unsaved-changes-cancel");
    expect(cancel).toHaveFocus();
    const allowed = fireEvent.mouseDown(screen.getByTestId("unsaved-changes-backdrop"));
    expect(allowed).toBe(false);
    expect(cancel).toHaveFocus();
    // A press on the dialog itself is not held back.
    expect(fireEvent.mouseDown(screen.getByTestId("unsaved-changes-prompt"))).toBe(true);
    expect(choose).not.toHaveBeenCalled();
  });
});

describe("rule b: words follow state", () => {
  it.each([
    { kind: "a save", hold: () => { h.host.pendingSave = g.deferred(); }, start: () => g.menu("file.save-local"), release: async () => { await act(async () => { h.host.pendingSave!.resolve(undefined); }); }, title: "A save of the local project is still running", running: /^The save has not finished\./ },
    { kind: "an open", hold: () => { h.host.pendingOpen = g.deferred(); }, start: () => g.menu("file.open-local"), release: async () => { await act(async () => { h.host.pendingOpen!.resolve(g.storedEnvelope(structuredClone(OTHER))); }); }, title: "A project is still being opened", running: /^The open has not finished\./ }
  ])("the busy question names $kind while it runs, and closes when it ends; the message then says it ended", async ({ hold, start, release, title, running }) => {
    await g.render();
    g.native(true);
    hold();
    start();
    await waitFor(() => expect(h.session.project.projectBusy).toBe(true));
    const id = g.closeRequest("quit");
    expect(await screen.findByTestId("quit-while-busy-prompt")).toHaveAccessibleName(title);
    expect(screen.getByTestId("quit-while-busy-detail")).toHaveTextContent(running);
    expect(screen.getByTestId("quit-while-busy-detail")).toHaveTextContent("If you keep waiting, this question closes when it ends");
    await release();
    await waitFor(() => expect(screen.queryByTestId("quit-while-busy-prompt")).not.toBeInTheDocument());
    await waitFor(() => expect(g.answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(g.projectMessage()).toBe("Not quit: the project operation ended; nothing was closed. Quit again to be asked about what is at stake.");
  }, 30_000);

  it("the hand-over question says the change is not in the queue yet, and closes once it is", async () => {
    await g.render();
    g.native(true);
    const hold = g.holdNextHash();
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:b-hand-over", 31)); });
    await waitFor(() => expect(hold.requested()).toBe(true));
    const id = g.closeRequest("quit");
    expect(await screen.findByTestId("quit-while-busy-prompt")).toHaveAccessibleName(HAND_OVER_TITLE);
    expect(screen.getByTestId("quit-while-busy-detail")).toHaveTextContent("It is not in the queue or the model yet. If you keep waiting, this question closes once it is, or once it is refused, and quitting again asks about what is at stake then.");
    await act(async () => { await hold.release(); expect(await registered).toBe(true); });
    await waitFor(() => expect(screen.queryByTestId("quit-while-busy-prompt")).not.toBeInTheDocument());
    await waitFor(() => expect(g.answer(id)).toEqual({ requestId: id, proceed: false }));
    expect(g.projectMessage()).toMatch(/the change is no longer being added to the review queue or applied to the working model; nothing was closed\. Quit again to be asked about what is at stake\./);
  }, 30_000);

  it("the toolbar's text names no Cancel, whatever is at stake", () => {
    const refused = [{ reason: "R.", count: 1, standing: "passed" as const }, { reason: "S.", count: 2, standing: "refused" as const }, { reason: "T.", count: 1, standing: "unknown" as const }];
    for (const rows of [0, 1, 2]) for (const edited of [0, 1]) for (const groups of [[], refused.slice(0, 1), refused]) {
      const work: UnappliedWork = { ...NO_UNAPPLIED_WORK, runSheetRows: rows, runSheetEditedRows: edited, enterAgainChanges: groups.reduce((sum, group) => sum + group.count, 0), refused: groups };
      for (const sentence of atStakeSentences(work, false)) expect(sentence).not.toMatch(/Cancel/);
    }
  });

  it("a \"Not queued\" report is said only in the project session it was raised in", async () => {
    await g.render();
    g.native(true);
    const handOvers = () => h.session.project.handOvers;
    const raisedIn = handOvers().generation();
    g.menu("file.open-local");
    await waitFor(() => expect(h.session.model.model!.project.id).toBe(OTHER.project.id));
    expect(handOvers().generation()).not.toBe(raisedIn);
    act(() => { handOvers().report("Not queued: invented, from the earlier project.", raisedIn); });
    expect(h.session.operations.operationMessage ?? "").not.toContain("from the earlier project");
    act(() => { handOvers().report("Not queued: invented, from this project.", handOvers().generation()); });
    expect(h.session.operations.operationMessage).toBe("Not queued: invented, from this project.");
  }, 30_000);

  it("a form in a hidden tab panel is not shown: what it did not queue is said beside the review queue (review B's F2)", async () => {
    await g.render();
    fireEvent.click(screen.getByTestId("workspace-review"));
    fireEvent.click(screen.getByTestId("operation-tab-bulk"));
    await screen.findByTestId("bulk-change");
    act(() => { h.session.selection.handleSelectEntity({ type: "pipe", id: h.session.model.model!.pipe_segments[0].id }); });
    fireEvent.change(screen.getByTestId("bulk-change-kind"), { target: { value: "tag" } });
    fireEvent.change(screen.getByLabelText("Tag"), { target: { value: "hidden-tag" } });
    const realBuild = bulkChangeModule.buildBulkChangeBatch;
    const held = g.deferred<Awaited<ReturnType<typeof realBuild>>>();
    let captured: Parameters<typeof realBuild> | null = null;
    vi.spyOn(bulkChangeModule, "buildBulkChangeBatch").mockImplementationOnce((...args) => { captured = args; return held.promise; });
    const queue = await screen.findByTestId("bulk-change-queue");
    await waitFor(() => expect(queue).toBeEnabled());
    fireEvent.click(queue);
    await waitFor(() => expect(captured).not.toBeNull());
    // The Bulk change tab is hidden (its panel stays mounted), and the selection changes while the batch builds.
    fireEvent.click(screen.getByTestId("operation-tab-review"));
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    const built = await realBuild(...captured!);
    await act(async () => { held.resolve(built); });
    await waitFor(() => expect(h.session.project.handOvers.active()).toBe(false));
    expect(h.session.operations.queuedBatches).toHaveLength(0);
    expect(h.session.operations.operationMessage).toBe("Not queued: The model or the selection changed. Review the preview and queue again.");
  }, 30_000);
});
