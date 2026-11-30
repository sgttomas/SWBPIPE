import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { FIXTURE_ID, OTHER, guardHarness } from "../../test-support/guardHarness";

// C1, the gate is at the sink (DEL-07-11 REQ-006, rule 2). The family:
// 1. the queue's two cells grow only in the two sinks (a scan of the source);
// 2. every producer route into a sink, against every modal question and every pending project operation: the
//    submission waits at the gate (counted as entered work, never inserted while blocked and never dropped
//    unsaid), and once the question is answered or the operation has ended it is inserted. A replacing operation
//    with a submission waiting does not adopt (the work was entered while it ran), so the submission joins the
//    model it was prepared on.
const g = guardHarness(invokeMock);
const { h } = g;

describe("C1 family, part 1: the queue's cells grow only in the two sinks", () => {
  const src = resolve(__dirname, "../..");
  const session = readFileSync(join(src, "features/workspace/workspaceSession.ts"), "utf8");
  /** The enclosing named function of a source offset. */
  const enclosing = (at: number) => {
    const before = session.slice(0, at);
    const all = [...before.matchAll(/\n {2}(?:async )?function (\w+)\(/g)];
    return all.at(-1)?.[1] ?? "(module)";
  };
  const writes = [...session.matchAll(/\b(setEditorIntents|setQueuedBatches)\(/g)].map((match) => {
    const at = match.index!;
    const argument = session.slice(at + match[0].length, at + match[0].length + 160);
    return { cell: match[1], at, fn: enclosing(at), argument };
  });
  // What each write does to the cell: empties it, removes entries, replaces an entry by its own key, or grows it.
  const kind = (argument: string) =>
    /^\[\]\)/.test(argument) ? "empties"
    : /^\(?current\)?\s*=>\s*current\.filter\(/.test(argument) ? "removes"
    : /^\(?current\)?\s*=>\s*current\.map\(/.test(argument) ? "replaces by key"
    : /^\(?current\)?\s*=>\s*withApplyRefusal\(current,/.test(argument) ? "replaces by key"
    : "grows";

  it("every write to the queue's cells is classified, and the only writes that grow them are in insertEditorIntent and registerBatch", () => {
    expect(writes.length).toBeGreaterThan(10);
    const growing = writes.filter((write) => kind(write.argument) === "grows").map((write) => `${write.cell} in ${write.fn}`);
    expect(growing.sort()).toEqual(["setEditorIntents in insertEditorIntent", "setQueuedBatches in registerBatch"]);
  });

  it("insertEditorIntent is called only by the single-change sink, and registerBatch inserts only after its gate", () => {
    // Its calls (not its definition): the gate's open branch and the held branch, both in handleQueueEditorIntent.
    const calls = [...session.matchAll(/(?<!function )\binsertEditorIntent\(/g)].map((match) => enclosing(match.index!));
    expect(calls).toEqual(["handleQueueEditorIntent", "handleQueueEditorIntent"]);
    const body = session.slice(session.indexOf("async function registerBatch("), session.indexOf("async function registerOperationBatch("));
    const gate = body.indexOf("handOvers.current.tryBegin() ?? await handOvers.current.begin()");
    const tryAt = body.indexOf("try {", gate);
    const append = body.indexOf("setQueuedBatches((current) => [...current, registered])");
    const ended = body.indexOf("end?.();");
    // The gate, then one try whose finally ends the hand-over; the append is inside it.
    expect(gate).toBeGreaterThan(0);
    expect(tryAt).toBeGreaterThan(gate);
    // Between the gate and the try nothing can throw or wait: the hand-over begun cannot leak (F1).
    const gateText = "handOvers.current.tryBegin() ?? await handOvers.current.begin();";
    expect(body.slice(gate + gateText.length, tryAt)).not.toMatch(/await|clonePreviewModel|computeModelHash|structuredClone/);
    expect(append).toBeGreaterThan(tryAt);
    expect(ended).toBeGreaterThan(append);
  });

  it("no other module writes the queue's cells", () => {
    const files: string[] = [];
    const walk = (dir: string) => { for (const name of readdirSync(dir)) { const path = join(dir, name); if (statSync(path).isDirectory()) walk(path); else if (/\.(ts|tsx)$/.test(name) && !/\.test\./.test(name)) files.push(path); } };
    walk(src);
    const writers = files.filter((file) => /\b(setEditorIntents|setQueuedBatches)\(/.test(readFileSync(file, "utf8"))).map((file) => file.slice(src.length + 1));
    expect(writers).toEqual(["features/workspace/workspaceSession.ts"]);
  });
});

type Route = { name: string; prepare?: () => void; submit: () => Promise<unknown> | unknown; inserted: () => boolean };
type Blocker = { name: string; replacing: boolean; open: () => Promise<void>; close: () => Promise<void> };

/** A replacing command with work at stake asks first; it is answered without saving, so the command runs. */
async function answerGuardIfAsked() {
  await g.settle();
  const discard = screen.queryByTestId("unsaved-changes-discard");
  if (discard) fireEvent.click(discard);
  await g.settle();
}

const ROUTES: Route[] = [
  { name: "a single change pressed (a form's Queue, the Inspector, the Loads editor)",
    submit: () => act(() => { h.session.operations.handleQueueEditorIntent(g.coordinateIntent(71)); }),
    inserted: () => h.session.operations.editorIntents.some((intent) => intent.operation_id === g.coordinateIntent(71).operation_id) },
  { name: "a batch submitted (offline intake, a form's plan)",
    submit: () => h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c1-submitted", 72)),
    inserted: () => h.session.operations.queuedBatches.some((entry) => entry.batch.batch_id === "batch:c1-submitted" && !entry.retired) },
  { name: "a stored record requeued",
    submit: () => h.session.operations.handleRequeueRetainedRecord(g.coordinateIntent(73), 0),
    inserted: () => h.session.operations.queuedBatches.some((entry) => !entry.retired && JSON.stringify(entry.batch).includes(g.coordinateIntent(73).operation_id)) },
  { name: "the queued single changes moved to one batch",
    prepare: () => { g.queueChange(74); g.queueChange(75); },
    submit: () => h.session.operations.handleReviewQueuedIntentsAsBatch(),
    inserted: () => h.session.operations.queuedBatches.some((entry) => entry.batch.batch_id.startsWith("queued-changes-") && !entry.retired) },
  { name: "a producer's own hand-over (a form, the run sheet, the embedded agent's proposal): begun at the gate, the sink called within it",
    submit: async () => {
      const handOvers = h.session.project.handOvers;
      const token = handOvers.tryBegin() ?? await handOvers.begin();
      try {
        return await handOvers.within(token, () => h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c1-within", 76)));
      } finally {
        token();
      }
    },
    inserted: () => h.session.operations.queuedBatches.some((entry) => entry.batch.batch_id === "batch:c1-within" && !entry.retired) }
];

let pending: ReturnType<typeof g.deferred> | null = null;
const BLOCKERS: Blocker[] = [
  { name: "the unsaved-changes question (Quit with work at stake)", replacing: false,
    open: async () => { await g.applyEdit(41); g.native(true); g.closeRequest("quit"); await screen.findByTestId("unsaved-changes-prompt"); },
    close: async () => { fireEvent.click(screen.getByTestId("unsaved-changes-cancel")); } },
  { name: "the storage-conflict dialog (Save Local Project)", replacing: false,
    open: async () => { g.native(true); g.collideOnSave(); g.menu("file.save-local"); await screen.findByTestId("replace-project-prompt"); },
    close: async () => { fireEvent.click(screen.getByTestId("replace-project-cancel")); } },
  { name: "the quit-while-busy question over a running save", replacing: false,
    open: async () => { g.native(true); h.host.pendingSave = pending = g.deferred(); g.menu("file.save-local"); await waitFor(() => expect(h.host.saves.length).toBeGreaterThan(0)); g.closeRequest("quit"); await screen.findByTestId("quit-while-busy-prompt"); },
    close: async () => { fireEvent.click(screen.getByTestId("quit-while-busy-wait")); await act(async () => { pending!.resolve(undefined); }); } },
  { name: "New Blank Project's units dialog", replacing: true,
    open: async () => { g.menu("file.new-blank"); await answerGuardIfAsked(); await screen.findByTestId("project-units-dialog"); },
    close: async () => { fireEvent.click(screen.getByTestId("project-units-cancel")); } },
  { name: "a Save Local Project running", replacing: false,
    open: async () => { g.native(true); h.host.pendingSave = pending = g.deferred(); g.menu("file.save-local"); await waitFor(() => expect(h.host.saves.length).toBeGreaterThan(0)); },
    close: async () => { await act(async () => { pending!.resolve(undefined); }); } },
  { name: "a New Local Project (create) running", replacing: false,
    open: async () => {
      g.native(true);
      const held = pending = g.deferred();
      g.overlayHost(async (command, _args, next) => { if (command === "create_local_project") { const reply = await next(); await held.promise; return reply; } return next(); });
      g.menu("file.new-local");
      await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "create_local_project")).toBe(true));
    },
    close: async () => { await act(async () => { pending!.resolve(undefined); }); } },
  { name: "an Open Most Recent Local Project running", replacing: true,
    open: async () => { g.native(true); h.host.pendingOpen = g.deferred(); g.menu("file.open-local"); await answerGuardIfAsked(); await waitFor(() => expect(h.session.project.projectOperation).toBe("opening")); },
    close: async () => { await act(async () => { h.host.pendingOpen!.resolve(g.storedEnvelope(structuredClone(OTHER))); }); } },
  { name: "an Open Model Document running", replacing: true,
    open: async () => { g.native(true); h.host.pendingDocument = g.deferred(); g.menu("file.open-model"); await answerGuardIfAsked(); await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "open_model_document_file")).toBe(true)); },
    close: async () => { await act(async () => { h.host.pendingDocument!.resolve({ outcome: "opened", file_name: "invented-other.json", byte_count: 10, schema_status: "current", document: structuredClone(OTHER), warnings: [] }); }); } }
];

describe("C1 family, part 2: every producer route against every modal question and every pending project operation", () => {
  const cases = ROUTES.flatMap((route) => BLOCKERS.map((blocker) => ({ route, blocker, label: `${route.name} × ${blocker.name}` })));
  it.each(cases)("$label", async ({ route, blocker }) => {
    await g.render();
    route.prepare?.();
    await blocker.open();
    expect(h.session.project.handOvers.blocked()).toBe(true);
    let submitted: Promise<unknown> = Promise.resolve();
    act(() => { submitted = Promise.resolve(route.submit()); });
    await g.settle(80);
    // Blocked: not in the queue, and counted as entered work waiting at the gate (never dropped unsaid).
    expect(route.inserted()).toBe(false);
    expect(h.session.project.handOvers.waiting()).toBeGreaterThan(0);
    await blocker.close();
    await act(async () => { await submitted; });
    await waitFor(() => expect(route.inserted()).toBe(true));
    expect(h.session.operations.batchMessage ?? "").not.toMatch(/not queued|could not be queued/i);
    expect(h.session.project.handOvers.active()).toBe(false);
    expect(h.session.project.handOvers.waiting()).toBe(0);
    if (blocker.replacing) {
      // The replacing command did not adopt: work was entered while it ran (REQ-006), so the submission joined
      // the model it was prepared on.
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    }
  }, 30_000);
});

describe("C1 family, part 3: every refusal says why, no caller says queued on a refusal, a selection never refuses, no hand-over leaks", () => {
  it("a selection made while a batch registers does not refuse it", async () => {
    await g.render();
    const hold = g.holdNextHash();
    let registered: Promise<boolean> = Promise.resolve(false);
    act(() => { registered = h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c1-selection", 81)); });
    await waitFor(() => expect(hold.requested()).toBe(true));
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { await hold.release(); expect(await registered).toBe(true); });
    expect(h.session.operations.queuedBatches.map((entry) => entry.batch.batch_id)).toContain("batch:c1-selection");
  }, 30_000);

  it("a stored record requeued across a selection is registered (no silent null)", async () => {
    await g.render();
    const hold = g.holdNextHash();
    let result: Promise<string | null> = Promise.resolve("not run");
    act(() => { result = h.session.operations.handleRequeueRetainedRecord(g.coordinateIntent(82), 0); });
    await waitFor(() => expect(hold.requested()).toBe(true));
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { await hold.release(); expect(await result).toBeNull(); });
    expect(h.session.operations.queuedBatches).toHaveLength(1);
  }, 30_000);

  it("a registration on a model changed while it was hashed is refused with its reason, and each caller is told", async () => {
    await g.render();
    g.queueChange(83);
    const intent = h.session.operations.editorIntents.at(-1)!;
    const hold = g.holdNextHash();
    let batch: Promise<boolean> = Promise.resolve(true);
    let requeue: Promise<string | null> = Promise.resolve(null);
    act(() => { batch = h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c1-changed", 84)); });
    await waitFor(() => expect(hold.requested()).toBe(true));
    // The model changes (an apply) while the registration's hash is held.
    await act(async () => { await h.session.operations.handleApplyIntent(intent); });
    await waitFor(() => expect(h.session.project.modelEdited).toBe(true));
    await act(async () => { await hold.release(); expect(await batch).toBe(false); });
    expect(h.session.operations.batchMessage).toBe("Batch not queued: the model or the queue changed while it was being queued; prepare it again.");
    // The requeue route returns the reason (shown beside the stored record).
    const hold2 = g.holdNextHash();
    act(() => { requeue = h.session.operations.handleRequeueRetainedRecord(g.coordinateIntent(85), 0); });
    await waitFor(() => expect(hold2.requested()).toBe(true));
    g.queueChange(86);
    await act(async () => { await h.session.operations.handleApplyIntent(h.session.operations.editorIntents.at(-1)!); });
    await act(async () => { await hold2.release(); expect(await requeue).toMatch(/^Batch not queued: /); });
    expect(h.session.project.handOvers.active()).toBe(false);
  }, 30_000);

  it("a registration whose preparation fails is refused with its reason, and its hand-over ends (it cannot leak)", async () => {
    await g.render();
    const hold = g.holdNextHash();
    let registered: Promise<boolean> = Promise.resolve(true);
    act(() => { registered = h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:c1-fails", 87)); });
    await waitFor(() => expect(hold.requested()).toBe(true));
    expect(h.session.project.handOvers.active()).toBe(true);
    await act(async () => { hold.fail(); expect(await registered).toBe(false); });
    expect(h.session.operations.batchMessage).toMatch(/^Batch could not be queued: (Error: )?invented hash failure$/);
    expect(h.session.project.handOvers.active()).toBe(false);
    expect(h.session.project.handOvers.blocked()).toBe(false);
  }, 30_000);

  it("a single change pressed while an open runs is held; the open does not adopt over it, and the change joins its own model", async () => {
    await g.render();
    g.native(true);
    h.host.pendingOpen = g.deferred();
    g.menu("file.open-local");
    await waitFor(() => expect(h.session.project.projectOperation).toBe("opening"));
    let outcome: string | undefined;
    act(() => { outcome = h.session.operations.handleQueueEditorIntent(g.coordinateIntent(88)); });
    expect(outcome).toBe("held");
    await act(async () => { h.host.pendingOpen!.resolve(g.storedEnvelope(structuredClone(OTHER))); });
    await g.settle(80);
    // The open did not adopt: a submission was waiting (entered work), so the change joined the model it was made on.
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    expect(h.session.operations.editorIntents.some((intent) => intent.operation_id === g.coordinateIntent(88).operation_id)).toBe(true);
    expect(g.projectMessage()).toContain("work was entered while the most recent local project was being read");
  }, 30_000);
});

import { render as renderComponent } from "@testing-library/react";
import { BulkChangePanel } from "../bulk-change/BulkChangePanel";
import { bulkChangeModel } from "../../test-support/bulkChangeModel";
import { stableJson } from "../model-data/modelDataIntents";

describe("C1 family, part 3 (forms): a refused registration is never said as queued", () => {
  it("Bulk change: the sink refuses, and the form says nothing was queued and where the reason is", async () => {
    const onQueueBatch = vi.fn(async () => false);
    renderComponent(<BulkChangePanel model={bulkChangeModel()} scope={[{ type: "pipe", id: "pipe:P1" }]} onQueueBatch={onQueueBatch} canonicalize={async (value: unknown) => `canon:${stableJson(value)}`} />);
    fireEvent.change(screen.getByTestId("bulk-change-kind"), { target: { value: "tag" } });
    fireEvent.change(screen.getByTestId("bulk-change-tag"), { target: { value: "what-if" } });
    fireEvent.click(screen.getByTestId("bulk-change-queue"));
    await waitFor(() => expect(onQueueBatch).toHaveBeenCalledTimes(1));
    expect(await screen.findByTestId("bulk-change-message")).toHaveTextContent("Nothing was queued: the review queue refused it; Review changes says why.");
    expect(screen.getByTestId("bulk-change-message")).not.toHaveTextContent(/queued as one batch/);
  });
});
