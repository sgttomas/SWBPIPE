import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as hashService from "../../services/hashService";
import { FIXTURE_ID, guardHarness } from "../../test-support/guardHarness";

// C3, write then adopt (DEL-07-11 REQ-006; review A's findings 2 and 3). The family is a fault table: the copy
// chosen at a storage conflict ("Save as a new project"), from Save Local Project and from New Local Project, with
// a single change and two batches queued (one bound to the model's hash, one not) and an edit in the undo history.
// For each fault the session is read before the choice and after the operation has ended: nothing in it has
// changed (project id, queue and its withdrawals, undo, summary, envelope hash, integrity cells), and the message
// says what happened. The last row is the control: a verified reply is adopted.
const g = guardHarness(invokeMock);
const { h } = g;
const COPY = new RegExp(`^${FIXTURE_ID}:copy-`);
const copyId = (args: Record<string, unknown>) => ((args.request as { model?: { project: { id: string } } } | undefined)?.model ?? (args.model as { project: { id: string } } | undefined))?.project.id ?? "";
const isCopyWrite = (command: string, args: Record<string, unknown>) => (command === "save_local_project" || command === "create_local_project") && COPY.test(copyId(args));

const snapshot = () => ({
  projectId: h.session.model.model!.project.id,
  batches: h.session.operations.queuedBatches.map((entry) => `${entry.batch.batch_id}:${entry.retired ? "retired" : "live"}`),
  intents: h.session.operations.editorIntents.map((intent) => intent.operation_id),
  undo: h.session.operations.undoStack.length,
  summary: h.session.project.projectSummary?.project_id ?? null,
  envelope: h.session.project.projectEnvelopeHash?.value ?? null,
  modelIntegrity: h.session.project.modelHashIntegrity?.integrity_status ?? null,
  envelopeIntegrity: h.session.project.projectEnvelopeHashIntegrity?.integrity_status ?? null
});

type Fault = { name: string; arm: () => void; says: RegExp; adopted?: boolean };
// C (round four): a copy whose reply does not verify is named by the id it asked for, whole.
const COPY_UNVERIFIED = new RegExp(`^A copy was sent to be saved as a new local project, "Invented run-sheet authoring basis" \\(${FIXTURE_ID}:copy-[0-9a-z]+\\), but its reply could not be verified, so this session did not switch to it\\. The store may hold this copy; the working model was kept\\. To check, look in File > Open Local Project… for "Invented run-sheet authoring basis" saved at about \\d{4}-\\d{2}-\\d{2} \\d{2}:\\d{2}\\. More than one project can match a name and a time\\.$`);
const FAULTS: Fault[] = [
  { name: "the copy's model hash is null", arm: () => { vi.spyOn(hashService, "computeModelHash").mockImplementationOnce(async () => null); },
    says: /the copy's model hash could not be computed, so nothing was written and this command changed nothing/ },
  { name: "the copy's model hash fails", arm: () => { vi.spyOn(hashService, "computeModelHash").mockImplementationOnce(async () => { throw new Error("invented hash failure"); }); },
    says: /the copy's model hash could not be computed, so nothing was written and this command changed nothing/ },
  { name: "the copy's write is refused (disk full)", arm: () => { g.overlayHost((command, args, next) => { if (isCopyWrite(command, args)) throw new Error("STORE-WRITE-FAILED: invented disk full"); return next(); }); },
    says: /invented disk full/ },
  { name: "the copy's reply does not verify (another envelope hash)", arm: () => { g.overlayHost(async (command, args, next) => isCopyWrite(command, args) ? { ...(await next() as object), project_envelope_hash: { value: `sha256:${"0".repeat(64)}` } } : next()); },
    says: COPY_UNVERIFIED },
  { name: "the copy's reply leaves out the records it was sent", arm: () => { g.overlayHost(async (command, args, next) => isCopyWrite(command, args) ? { ...(await next() as object), editor_intents: [] } : next()); },
    says: COPY_UNVERIFIED },
  { name: "control: the copy's reply verifies", arm: () => {}, says: /./, adopted: true }
];
const ENTRIES = [
  { name: "Save Local Project", start: () => g.menu("file.save-local") },
  { name: "New Local Project", start: () => g.menu("file.new-local") }
];

describe("C3 family: a copy changes nothing in the session until its own verified reply", () => {
  const cases = ENTRIES.flatMap((entry) => FAULTS.map((fault) => ({ entry, fault, label: `${entry.name}, then the copy: ${fault.name}` })));
  it.each(cases)("$label", async ({ entry, fault }) => {
    await g.render();
    // The edit is applied on the browser route (the host here serves storage only), then the native store is used.
    await g.applyEdit(41);
    g.native(true);
    g.queueChange(42);
    const hash = await hashService.computeModelHash(h.session.model.model!);
    await act(async () => {
      expect(await h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c3-bound", 43, hash!.value))).toBe(true);
      expect(await h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c3-unbound", 44))).toBe(true);
    });
    g.collideOnSave();
    entry.start();
    await screen.findByTestId("replace-project-save-as-new-withdraws");
    const before = snapshot();
    fault.arm();
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle(60);
    const after = snapshot();
    if (fault.adopted) {
      // Adopted on its verified reply: the copy's id; the bound batch withdrawn, the other kept; a fresh undo history.
      expect(after.projectId).toMatch(COPY);
      expect(after.batches).toEqual(["batch:c3-bound:retired", "batch:c3-unbound:live"]);
      expect(after.intents).toEqual(before.intents);
      expect(after.undo).toBe(0);
      return;
    }
    expect(after).toEqual(before);
    expect(g.projectMessage()).toMatch(fault.says);
    expect(g.projectMessage()).not.toMatch(/^Saved/);
  }, 30_000);
});
