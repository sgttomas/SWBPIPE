import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import * as projectService from "../../services/projectService";
import { FIXTURE_ID, guardHarness } from "../../test-support/guardHarness";

// Repair c, the move ("Review all as one batch", C4). A registration derived from other registrations consumes
// them exactly once: the move is taken inside the gate, reads its singles in the same turn as its registration
// captures the queue epoch, registers only while every one of them is still queued, and removes them in the same
// turn as the batch enters the queue; its control is inert while it runs. The family: the move, with each thing a
// person can do meanwhile (press it again, Clear, Apply one of its singles, queue another), in each phase of the move
// (waiting at the gate behind a Save; registering, its hash held). Each original registration ends in exactly one
// place, or none where it was cleared or applied, read back from the browser preview's real store after a save.
// C's finding 3 is given in both sequences below.
const g = guardHarness(invokeMock);
const { h } = g;
const SINGLES = [31, 32];
const op = (sequence: number) => g.coordinateIntent(sequence).operation_id;

type Phase = { name: string; hold: () => Promise<() => Promise<void>> };
const PHASES: Phase[] = [
  { name: "while it waits at the gate behind a Save", hold: async () => {
    const held = g.deferred();
    const real = projectService.saveLocalProject;
    vi.spyOn(projectService, "saveLocalProject").mockImplementationOnce(async (...args) => { await held.promise; return real(...args); });
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectBusy).toBe(true));
    fireEvent.click(screen.getByTestId("review-all-as-batch"));
    expect(h.session.project.handOvers.waiting()).toBe(1);
    return async () => { await act(async () => { held.resolve(undefined); }); await waitFor(() => expect(h.session.project.projectBusy).toBe(false)); };
  } },
  { name: "while it registers (its hash held)", hold: async () => {
    const pending = g.holdNextHash();
    fireEvent.click(screen.getByTestId("review-all-as-batch"));
    await waitFor(() => expect(pending.requested()).toBe(true));
    expect(h.session.project.handOvers.active()).toBe(true);
    return async () => { await act(async () => { await pending.release(); }); };
  } }
];
type Meanwhile = { name: string; act: () => Promise<void>; batches: number[][]; singles: number[] };
const MEANWHILE: Meanwhile[] = [
  { name: "nothing", act: async () => {}, batches: [SINGLES], singles: [] },
  { name: "the move pressed again", act: async () => {
    const button = screen.getByTestId("review-all-as-batch");
    expect(button).toBeDisabled();
    act(() => { void h.session.operations.handleReviewQueuedIntentsAsBatch(); });
  }, batches: [SINGLES], singles: [] },
  { name: "Clear pending changes and batches", act: async () => { act(() => { h.session.operations.handleClearReviewQueue(); }); }, batches: [], singles: [] },
  { name: "another change queued", act: async () => { g.queueChange(33); }, batches: [SINGLES], singles: [33] }
];

async function storedRecords(): Promise<string[]> {
  g.menu("file.save-local");
  await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
  const reopened = await projectService.openStoredProject(FIXTURE_ID);
  return reopened!.envelope.editor_intents.map((record) => record.operation_id);
}

describe("the move, part 1: one reader of its singles, inside the gate", () => {
  it("the singles are read after the hand-over begins, and consumed in the registration's own turn", () => {
    const session = readFileSync(resolve(__dirname, "../workspace/workspaceSession.ts"), "utf8");
    const body = session.slice(session.indexOf("async function handleReviewQueuedIntentsAsBatch("), session.indexOf("function handleClearReviewQueue("));
    const gate = body.indexOf("handOvers.current.tryBegin() ?? await handOvers.current.begin()");
    const read = body.indexOf("moving = userSingles();");
    expect(gate).toBeGreaterThan(0);
    expect(read).toBeGreaterThan(gate);
    expect(body).toMatch(/if \(movingRef\.current\) return;/);
    // The singles leave the queue only through the registration's `take`.
    expect(body.match(/setEditorIntents\(/g)).toHaveLength(1);
    expect(body.indexOf("setEditorIntents(")).toBeGreaterThan(body.indexOf("take: () =>"));
    const register = session.slice(session.indexOf("async function registerBatch("), session.indexOf("async function registerOperationBatch("));
    const append = register.indexOf("setQueuedBatches((current) => [...current, registered]);");
    expect(register.indexOf("options.consumes?.take();")).toBeGreaterThan(append);
    expect(register.slice(append, register.indexOf("options.consumes?.take();"))).not.toMatch(/await/);
    expect(register.indexOf("options.consumes && !options.consumes.still()")).toBeLessThan(append);
  });
});

describe("the move, part 2: each thing done meanwhile × each phase; every registration ends in exactly one place", () => {
  const cases = PHASES.flatMap((phase) => MEANWHILE.map((meanwhile) => ({ phase, meanwhile, label: `${meanwhile.name}, ${phase.name}` })));
  it.each(cases)("$label", async ({ phase, meanwhile }) => {
    projectService.clearBrowserPreviewStore();
    try {
      await g.render();
      for (const sequence of SINGLES) g.queueChange(sequence);
      const release = await phase.hold();
      await meanwhile.act();
      await release();
      await g.settle(40);
      const batches = h.session.operations.queuedBatches.map((entry) => entry.batch.operations.map((operation) => operation.operation_id));
      const singles = h.session.operations.editorIntents.map((intent) => intent.operation_id);
      // Another change submitted after the move waits at the gate behind it (the gate admits in order) and joins
      // the queue singly once the move has ended: the move consumes only the singles queued before it.
      const expectedBatches = meanwhile.batches.map((members) => members.map(op));
      const expectedSingles = meanwhile.singles.map(op);
      expect(batches).toEqual(expectedBatches);
      expect(singles).toEqual(expectedSingles);
      // Read back from the real store: each registration's record once, none twice.
      const records = await storedRecords();
      expect(records.sort()).toEqual([...expectedBatches.flat(), ...expectedSingles].sort());
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  it.each(PHASES)("one of its singles applied, $name: the move is not registered over the applied change, and the other single stays queued once", async (phase) => {
    projectService.clearBrowserPreviewStore();
    try {
      await g.render();
      for (const sequence of SINGLES) g.queueChange(sequence);
      const release = await phase.hold();
      const applied = h.session.operations.editorIntents.find((intent) => intent.operation_id === op(31))!;
      if (phase.name.startsWith("while it registers")) {
        await act(async () => { void h.session.operations.handleApplyIntent(applied); });
        await release();
      } else {
        await release();
        await act(async () => { await h.session.operations.handleApplyIntent(applied); });
      }
      await g.settle(60);
      const batches = h.session.operations.queuedBatches.map((entry) => entry.batch.operations.map((operation) => operation.operation_id));
      const singles = h.session.operations.editorIntents.map((intent) => intent.operation_id);
      // Each registration is in one place only: the applied single is in no batch, and neither single is in both.
      const placed = [...batches.flat(), ...singles];
      expect(new Set(placed).size).toBe(placed.length);
      if (batches.flat().includes(op(31))) expect(singles).not.toContain(op(31));
      const records = await storedRecords();
      expect(new Set(records).size).toBe(records.length);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);
});

describe("the move: C's finding 3, given", () => {
  it("pressed twice: no duplicate registrations, and the real store reads back each record once", async () => {
    projectService.clearBrowserPreviewStore();
    try {
      await g.render();
      g.queueChange(31);
      g.queueChange(32);
      const button = await screen.findByTestId("review-all-as-batch");
      const pending = g.holdNextHash();
      fireEvent.click(button);
      await waitFor(() => expect(pending.requested()).toBe(true));
      expect(button).toBeDisabled();
      fireEvent.click(button);
      act(() => { void h.session.operations.handleReviewQueuedIntentsAsBatch(); });
      await act(async () => { await pending.release(); });
      await waitFor(() => expect(h.session.operations.queuedBatches).toHaveLength(1));
      await g.settle(40);
      expect(h.session.operations.queuedBatches).toHaveLength(1);
      expect(h.session.operations.editorIntents).toHaveLength(0);
      const records = await storedRecords();
      expect(records).toHaveLength(2);
      expect(new Set(records).size).toBe(2);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  it("Clear while the move waits during a Save: nothing cleared comes back", async () => {
    projectService.clearBrowserPreviewStore();
    try {
      await g.render();
      g.queueChange(36);
      g.queueChange(37);
      await act(async () => { await h.session.operations.handleQueueOperationBatch(g.plainBatch("also-to-clear", 38)); });
      expect(h.session.operations.queuedBatches).toHaveLength(1);
      g.native(true);
      const heldSave = h.host.pendingSave = g.deferred();
      g.menu("file.save-local");
      await waitFor(() => expect(h.host.saves).toHaveLength(1));
      fireEvent.click(screen.getByTestId("review-all-as-batch"));
      expect(h.session.project.handOvers.waiting()).toBe(1);
      fireEvent.click(screen.getByTestId("clear-pending-batches"));
      expect(h.session.operations.editorIntents).toHaveLength(0);
      expect(h.session.operations.queuedBatches).toHaveLength(0);
      await act(async () => { heldSave.resolve(undefined); });
      await waitFor(() => expect(h.session.project.handOvers.waiting()).toBe(0));
      await g.settle(60);
      expect(h.session.operations.queuedBatches).toHaveLength(0);
      expect(h.session.operations.editorIntents).toHaveLength(0);
      g.native(false);
      expect(await storedRecords()).toEqual([]);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);
});

describe("the move (D, round four): its count is taken before the singles leave the queue", () => {
  const MOVED = "2 queued changes moved to batch review as one batch. Apply entire batch validates and applies them all or none; Validate batch checks them first without applying.";
  it("two of the person's singles alone: no other author's sentence (never \"-2 changes from another author\")", async () => {
    await g.render();
    g.queueChange(11);
    g.queueChange(12);
    fireEvent.click(await screen.findByTestId("review-all-as-batch"));
    await waitFor(() => expect(h.session.operations.queuedBatches).toHaveLength(1));
    await g.settle(40);
    expect(h.session.operations.operationMessage).toBe(MOVED);
  }, 30_000);

  it("two of the person's singles and one other author's: that one stays queued singly, said whole", async () => {
    await g.render();
    g.queueChange(13);
    g.queueChange(14);
    act(() => { h.session.operations.handleQueueEditorIntent({ ...g.coordinateIntent(15), author_type: "agent" } as never); });
    fireEvent.click(await screen.findByTestId("review-all-as-batch"));
    await waitFor(() => expect(h.session.operations.queuedBatches).toHaveLength(1));
    await g.settle(40);
    expect(h.session.operations.operationMessage).toBe(`${MOVED} 1 change from another author stays queued singly.`);
    expect(h.session.operations.editorIntents.map((intent) => intent.operation_id)).toEqual([op(15)]);
  }, 30_000);
});
