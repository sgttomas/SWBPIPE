import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as hashService from "../../services/hashService";
import * as modelStateService from "../../services/modelStateService";
import * as storedDocumentExport from "../model-file/storedDocumentExport";
import type { EditorOperationIntent } from "../../types";
import { FIXTURE_ID, OTHER, fixture, guardHarness } from "../../test-support/guardHarness";
import { verifiedSaveReply } from "../../test-support/workLossHost";

// Repair e, the words follow what happened (DEL-07-11 REQ-006, rule b). The family:
// 1. a command stopped for a change submitted while its question was open, at every entry, with the held change
//    added and with it refused: the sentence says it waits until it has been handed over, then says it was added
//    only where the queue holds it, and otherwise that it was not, and where the reason is (C's finding 5, D's F5);
// 2. Apply's routing of a change that needs a preview says "queued there" only once it was (D's F4);
// 3. the quit question while Open State runs names it (D's F6);
// 4. the refusal after a copy that withdrew a batch names the project now open (C).
const g = guardHarness(invokeMock);
const { h } = g;
const STATE = {
  project_id: FIXTURE_ID, state_id: `state:${"4".repeat(32)}`, state_name: "Basis", state_kind: "as_designed",
  created_at: "2026-10-24T10:00:01.000Z", parent_state_id: null, model_hash: `sha256:${"c".repeat(64)}`, record_hash: "r1",
  labels_updated_at: "2026-10-24T10:00:01.000Z", child_state_ids: [], analysis_status: ["HUMAN_REVIEW_REQUIRED"], notes: [], tags: [], assumptions: []
};
async function prepareState() {
  const model = structuredClone(fixture.basis_model);
  model.nodes.find((node) => node.id === "node:A")!.position.y = 77;
  const hash = await hashService.computeModelHash(model);
  const read = { state: { ...STATE, model_hash: hash!.value }, record: {}, model, model_document_version: { status: "current" } };
  h.host.states = [read.state];
  g.overlayHost((command, _args, next) => command === "read_model_state" && !h.host.pendingState ? structuredClone(read) : next());
  await act(async () => { await h.session.project.history.refreshStates(); });
}

type Entry = { name: string; refused: string; prepare?: () => Promise<void>; start: () => number | null; message: () => string };
const project = () => g.projectMessage();
const ENTRIES: Entry[] = [
  { name: "Quit", refused: "Not quit", start: () => g.closeRequest("quit"), message: project },
  { name: "window close", refused: "Window not closed", start: () => g.closeRequest("window"), message: project },
  { name: "Open Most Recent Local Project", refused: "Not opened", start: () => { g.menu("file.open-local"); return null; }, message: project },
  { name: "Open Model Document", refused: "Not opened", prepare: async () => { h.host.document = { outcome: "opened", file_name: "invented-other.json", byte_count: 10, schema_status: "current", document: structuredClone(OTHER), warnings: [] }; }, start: () => { g.menu("file.open-model"); return null; }, message: project },
  { name: "New Blank Project", refused: "Not created", start: () => { g.menu("file.new-blank"); return null; }, message: project },
  { name: "Open State", refused: "Not opened", prepare: prepareState, start: () => { act(() => { void h.session.project.history.openState(STATE.state_id); }); return null; }, message: () => h.session.project.history.historyMessage ?? "" }
];
type Held = { name: string; submit: () => void; choice: "save" | "discard"; arm?: () => void; added: boolean; inQueue: () => boolean };
const HELD: Held[] = [
  { name: "a single, added (Save)", choice: "save", submit: () => { h.session.operations.handleQueueEditorIntent(g.coordinateIntent(61)); }, added: true,
    inQueue: () => h.session.operations.editorIntents.some((intent) => intent.operation_id === g.coordinateIntent(61).operation_id) },
  { name: "a batch, added (Discard)", choice: "discard", submit: () => { void h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:held-added", 62)); }, added: true,
    inQueue: () => h.session.operations.queuedBatches.some((entry) => entry.batch.batch_id === "batch:held-added") },
  { name: "a batch, refused at its hash (Discard)", choice: "discard", submit: () => { void h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:held-refused", 63)); },
    arm: () => { vi.spyOn(hashService, "computeModelHash").mockRejectedValueOnce(new Error("invented hash failure for the held batch")); }, added: false,
    inQueue: () => h.session.operations.queuedBatches.some((entry) => entry.batch.batch_id === "batch:held-refused") }
];

describe("words, part 1: a change held while the question was open is said as added only once it was", () => {
  const cases = HELD.flatMap((held) => ENTRIES.map((entry) => ({ held, entry, label: `${held.name} × ${entry.name}` })));
  it.each(cases)("$label", async ({ held, entry }) => {
    await g.render();
    g.native(true);
    await entry.prepare?.();
    g.queueChange(60);
    const id = entry.start();
    await screen.findByTestId("unsaved-changes-prompt");
    act(held.submit);
    expect(h.session.project.handOvers.waiting()).toBe(1);
    held.arm?.();
    fireEvent.click(screen.getByTestId(held.choice === "save" ? "unsaved-changes-save" : "unsaved-changes-discard"));
    if (id !== null) await waitFor(() => expect(g.answer(id)?.proceed).toBe(false));
    const stopped = new RegExp(`^${entry.refused}: a change was submitted while the question was open\\. `);
    await waitFor(() => expect(entry.message()).toMatch(stopped));
    // Never "added" before the queue holds it.
    if (/It was added/.test(entry.message())) expect(held.inQueue()).toBe(true);
    await waitFor(() => expect(h.session.project.handOvers.waiting()).toBe(0));
    await waitFor(() => expect(entry.message()).not.toMatch(/It is waiting to be added/));
    expect(held.inQueue()).toBe(held.added);
    expect(entry.message()).toBe(`${entry.refused}: a change was submitted while the question was open. ${held.added ? "It was added to the review queue" : "It was not added to the review queue; Review changes says why"}, and nothing was closed or replaced.`);
    if (!held.added) expect(h.session.operations.batchMessage).toMatch(/^Batch could not be queued: .*invented hash failure for the held batch/);
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
  }, 30_000);
});

describe("words, part 2: Apply's routing through batch review says what the queue did (D's F4)", () => {
  const reconnect = (sequence: number): EditorOperationIntent => ({ ...g.coordinateIntent(sequence), change: { ...g.coordinateIntent(sequence).change, change_kind: "reconnect_pipe_run" } } as EditorOperationIntent);
  it("queued: it has been queued there", async () => {
    await g.render();
    await act(async () => { await h.session.operations.handleApplyIntent(reconnect(120)); });
    expect(h.session.operations.queuedBatches).toHaveLength(1);
    expect(h.session.operations.operationMessage).toBe("Reconnect is applied through batch review; it has been queued there.");
  }, 30_000);
  it("refused: it was not queued there, and the reason is beside the queue", async () => {
    await g.render();
    vi.spyOn(hashService, "computeModelHash").mockRejectedValueOnce(new Error("invented reconnect hash failure"));
    await act(async () => { await h.session.operations.handleApplyIntent(reconnect(121)); });
    expect(h.session.operations.queuedBatches).toHaveLength(0);
    // R9's second form (Agent 0): the batch panel by its name as shown; "Pending batches" named no place.
    expect(h.session.operations.operationMessage).toBe("Reconnect is applied through batch review; it was not queued there, and Batch review says why.");
    expect(h.session.operations.batchMessage).toMatch(/invented reconnect hash failure/);
  }, 30_000);
});

describe("words, part 3: the quit question while Open State runs names it (D's F6)", () => {
  it("Open State held in its read: the question is about a saved state or run", async () => {
    await g.render();
    g.native(true);
    await prepareState();
    h.host.pendingState = g.deferred();
    act(() => { void h.session.project.history.openState(STATE.state_id); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(true));
    const id = g.closeRequest("quit");
    const prompt = await screen.findByTestId("quit-while-busy-prompt");
    expect(prompt.querySelector("h2")?.textContent).toBe("A saved state or run is still being read or written");
    fireEvent.click(screen.getByTestId("quit-while-busy-wait"));
    await act(async () => { h.host.pendingState!.reject(new Error("invented read refusal")); });
    await waitFor(() => expect(g.answer(id)).toBeDefined());
  }, 30_000);
});

describe("words, part 4: a copy that withdrew a batch names the project now open (C)", () => {
  it("Save, then quit, through Save as a new project with a bound batch: the window is on the copy, and says so", async () => {
    await g.render();
    g.queueChange(51);
    const hash = await hashService.computeModelHash(h.session.model.model!);
    await act(async () => { await h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:bound", 52, hash!.value)); });
    g.native(true);
    const id = g.closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    g.collideOnSave();
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(g.answer(id)?.proceed).toBe(false));
    const copyId = h.session.model.model!.project.id;
    expect(copyId).toMatch(new RegExp(`^${FIXTURE_ID.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}:copy-`));
    await waitFor(() => expect(g.projectMessage()).toBe(`Not quit: the save withdrew queued batch batch:bound, prepared on the old project's model; nothing was closed. The window is now on the saved copy, "${h.session.model.model!.project.name}" (${copyId}), and the working model and 1 queued change were kept.`));
  }, 30_000);
});

describe("words, part 5: after a save in place whose reply names another model or project, nothing says it was not saved", () => {
  const WRONG: Array<{ name: string; reason: string; answer: (args: Record<string, any>, next: () => unknown) => Promise<unknown> }> = [ // eslint-disable-line @typescript-eslint/no-explicit-any
    { name: "another model", reason: "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned model differs from the requested model; the store never rewrites a model document",
      answer: async (args, next) => { await next(); const other = structuredClone(args.request.model); other.project.name += " (another reply)"; return verifiedSaveReply(other, args.request.editor_intents, "Returned another model"); } },
    { name: "another project", reason: "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned project identity does not match the requested project",
      answer: async (_args, next) => { const reply = await next() as { summary: Record<string, unknown> }; return { ...reply, summary: { ...reply.summary, project_id: "project:another" } }; } }
  ];
  const CONTINUATIONS = ENTRIES.filter((entry) => ["Quit", "window close", "Open Most Recent Local Project", "New Blank Project"].includes(entry.name));
  const saveSays = (reason: string) => `The save's reply could not be verified: ${reason}. The store may hold this write; the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.`;
  const cases = WRONG.flatMap((wrong) => CONTINUATIONS.map((entry) => ({ wrong, entry, label: `${wrong.name} × ${entry.name}` })));
  it.each(cases)("Save, then continue: $label", async ({ wrong, entry }) => {
    await g.render();
    g.native(true);
    g.queueChange(64);
    const id = entry.start();
    await screen.findByTestId("unsaved-changes-prompt");
    g.overlayHost((command, args, next) => command === "save_local_project" ? wrong.answer(args, next) : next());
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    if (id !== null) await waitFor(() => expect(g.answer(id)?.proceed).toBe(false));
    else await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle(60);
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    expect(screen.queryByTestId("project-units-dialog")).toBeNull();
    expect(entry.message()).toBe(`${entry.refused}: the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced. Nothing was closed or replaced, and the working model and 1 queued change were kept. To see whether it does, open File > Open Local Project… and read when this project was last saved.`);
    expect(entry.message()).not.toMatch(/not saved|Save failed/);
  }, 30_000);

  it.each(WRONG)("Save Local Project alone, $name: the save says its reply could not be verified", async (wrong) => {
    await g.render();
    g.native(true);
    g.overlayHost((command, args, next) => command === "save_local_project" ? wrong.answer(args, next) : next());
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(g.projectMessage()).toBe(saveSays(wrong.reason));
  }, 30_000);

  it("Save Model State's prerequisite save, another model: the state is not saved, and the save is said as not confirmed", async () => {
    await g.render();
    g.native(true);
    g.overlayHost((command, args, next) => command === "save_local_project" ? WRONG[0].answer(args, next) : next());
    await act(async () => { await h.session.project.history.saveState({ labels: { state_name: "Invented", tags: [], notes: [], assumptions: [] }, kind: "design_snapshot" }); });
    expect(h.session.project.history.historyMessage).toBe("The model state was not saved: the save of the local project could not be confirmed, so this window holds no confirmed stored copy to save it in.");
    expect(g.projectMessage()).toBe(saveSays(WRONG[0].reason));
  }, 30_000);

  it("control: a refused write, where nothing was written, still says the local project was not saved", async () => {
    await g.render();
    g.native(true);
    g.queueChange(65);
    const id = g.closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    g.overlayHost((command, _args, next) => { if (command === "save_local_project") throw new Error("STORE-WRITE-FAILED: invented"); return next(); });
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    await waitFor(() => expect(g.answer(id)?.proceed).toBe(false));
    await g.settle(40);
    expect(g.projectMessage()).toMatch(/^Not quit: the local project was not saved, so /);
  }, 30_000);
});

describe("words, part 6 (D, round four): the refusal reads its own held submission's outcome, not work entered since (E's finding 5, given)", () => {
  it("a batch submitted while the Open's question was open is refused; an unrelated single queued meanwhile does not make it \"added\"", async () => {
    await g.render();
    g.native(true);
    g.queueChange(95);
    g.menu("file.open-local");
    await screen.findByTestId("unsaved-changes-prompt");
    let rejected!: Promise<boolean>;
    act(() => { rejected = h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:E-refused", 96)); });
    expect(h.session.project.handOvers.waiting()).toBe(1);
    const pending = g.holdNextHash();
    fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
    await waitFor(() => expect(pending.requested()).toBe(true));
    await act(async () => {
      g.queueChange(97);
      pending.fail();
      expect(await rejected).toBe(false);
    });
    expect(h.session.operations.queuedBatches).toHaveLength(0);
    expect(h.session.operations.editorIntents.map((intent) => intent.operation_id)).toContain(g.coordinateIntent(97).operation_id);
    expect(h.session.operations.batchMessage).toMatch(/invented hash failure/);
    await waitFor(() => expect(g.projectMessage()).toBe("Not opened: a change was submitted while the question was open. It was not added to the review queue; Review changes says why, and nothing was closed or replaced."));
  }, 30_000);

  it("control: the same batch, its hash released, is said as added", async () => {
    await g.render();
    g.native(true);
    g.queueChange(95);
    g.menu("file.open-local");
    await screen.findByTestId("unsaved-changes-prompt");
    let queued!: Promise<boolean>;
    act(() => { queued = h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:E-added", 96)); });
    const pending = g.holdNextHash();
    fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
    await waitFor(() => expect(pending.requested()).toBe(true));
    await act(async () => { await pending.release(); expect(await queued).toBe(true); });
    await waitFor(() => expect(g.projectMessage()).toBe("Not opened: a change was submitted while the question was open. It was added to the review queue, and nothing was closed or replaced."));
  }, 30_000);
});

// R3 (Agent 0, decisions 15 and 21; round two's findings 1 and 4, Astra's history.probe sequences): History tells a
// command's whole outcome in the band's form, never its message alone.
describe("R3: History's Open State and its recovery export are told as the Project page tells them", () => {
  const RAW = "INGRESS-RAW-BODY-REQUIRED: send save_local_project arguments as raw UTF-8 JSON bytes.";
  it("Open State, Save first refused INGRESS-RAW-BODY-REQUIRED: History says the save was not confirmed, never that the next save asks", async () => {
    await g.render();
    g.native(true);
    await prepareState();
    g.queueChange(72);
    g.overlayHost((command, _args, next) => {
      if (command === "save_local_project") throw { code: "INVALID_REQUEST", message: RAW };
      return next();
    });
    act(() => { void h.session.project.history.openState(STATE.state_id); });
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    await waitFor(() => expect(h.session.project.history.historyOperation).toBe("open_state_cancelled"));
    const line = h.session.project.history.historyMessage;
    expect(line).not.toContain("the next save asks");
    expect(line.startsWith("Save not confirmed: the project may or may not have been written. The saved state was not opened.")).toBe(true);
    expect(line.endsWith(" INGRESS-RAW-BODY-REQUIRED")).toBe(true);
    expect(h.session.project.history.historyMessageDetails).toContain(RAW);
  }, 30_000);

  it("a saved state's recovery export refused INGRESS-RAW-BODY-REQUIRED: History says the save was not confirmed, and keeps the state's label", async () => {
    await g.render();
    g.native(true);
    await prepareState();
    const model = structuredClone(h.session.model.model!);
    delete (model.project as { units?: unknown }).units;
    vi.spyOn(modelStateService, "readModelState").mockResolvedValue({ model, state: STATE } as never);
    const cause = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send save_stored_model_document_file arguments as raw UTF-8 JSON bytes.";
    vi.spyOn(storedDocumentExport, "saveStoredModelDocumentFile").mockRejectedValue(new Error(cause));
    await act(async () => { await h.session.project.history.openState(STATE.state_id); });
    expect(h.session.project.history.refusedStateExport?.stateId).toBe(STATE.state_id);
    act(() => { expect(h.session.project.history.exportRefusedState()).toBe(true); });
    fireEvent.click(await screen.findByTestId("model-document-save-intent"));
    fireEvent.click(screen.getByTestId("model-document-save-confirm"));
    await waitFor(() => expect(h.session.project.history.historyOperation).toBe("export_stored_document_unconfirmed"));
    const line = h.session.project.history.historyMessage;
    expect(line.startsWith("Save not confirmed: SWBPIPE could not confirm whether the stored model's file was written.")).toBe(true);
    expect(line.endsWith(" INGRESS-RAW-BODY-REQUIRED")).toBe(true);
    const details = h.session.project.history.historyMessageDetails ?? "";
    expect(details).toContain(cause);
    expect(details).toContain(`the saved state "${STATE.state_name}"`);
  }, 30_000);

  // Round three's S2 (Agent 0, decisions 24; Astra's state-receipt probe): a recovery file written whose receipt cannot be
  // read is unconfirmed in History, never "Not saved".
  it("S2: a saved state's recovery export whose receipt is unreadable: History says the save was not confirmed", async () => {
    await g.render();
    g.native(true);
    await prepareState();
    const model = structuredClone(h.session.model.model!);
    delete (model.project as { units?: unknown }).units;
    vi.spyOn(modelStateService, "readModelState").mockResolvedValue({ model, state: STATE } as never);
    let writes = 0;
    g.overlayHost((command, _args, next) => {
      if (command !== "save_stored_model_document_file") return next();
      writes += 1;
      return { outcome: "saved", file_name: "Loop - recovered.json" };
    });
    await act(async () => { await h.session.project.history.openState(STATE.state_id); });
    act(() => { expect(h.session.project.history.exportRefusedState()).toBe(true); });
    fireEvent.click(await screen.findByTestId("model-document-save-intent"));
    fireEvent.click(screen.getByTestId("model-document-save-confirm"));
    await waitFor(() => expect(h.session.project.history.historyOperation).toBe("export_stored_document_unconfirmed"));
    expect(writes).toBe(1);
    const line = h.session.project.history.historyMessage;
    expect(line.startsWith("Save not confirmed: ")).toBe(true);
    expect(line).toContain("MODEL-DOC-SAVE-RECEIPT-INVALID");
    expect(line).not.toMatch(/^Not saved/);
  }, 30_000);
});
