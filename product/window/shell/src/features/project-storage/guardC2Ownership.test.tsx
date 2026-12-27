import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as hashService from "../../services/hashService";
import type { PreviewModel } from "../../types";
import { FIXTURE_ID, OTHER, fixture, guardHarness } from "../../test-support/guardHarness";

// C2, a project operation owns the session from its press to its end (DEL-07-11 REQ-006, rule 2). The family:
// every project operation, with a single change submitted in the same turn as its press and during each of its
// awaits that the test can hold (its question, its hash, its read or write). The submission waits at the gate
// until the operation has ended: it is never inserted while the operation runs, never carried by its write, and
// never lost. A replacing operation re-checks at adoption and does not adopt over it; a copy is not taken up.
// Only a model or session change stops a prepared save or copy; a selection never does.
const g = guardHarness(invokeMock);
const { h } = g;
const STATE = {
  project_id: FIXTURE_ID, state_id: `state:${"1".repeat(32)}`, state_name: "Basis", state_kind: "as_designed",
  created_at: "2026-10-24T10:00:01.000Z", parent_state_id: null, model_hash: `sha256:${"c".repeat(64)}`, record_hash: "r1",
  labels_updated_at: "2026-10-24T10:00:01.000Z", child_state_ids: [], analysis_status: ["HUMAN_REVIEW_REQUIRED"], notes: [], tags: [], assumptions: []
};
const SUBMITTED = 91;
const submittedId = () => g.coordinateIntent(SUBMITTED).operation_id;
const inQueue = () => h.session.operations.editorIntents.some((intent) => intent.operation_id === submittedId());
const written = () => h.host.saves.some((records) => JSON.stringify(records).includes(submittedId()));
const submit = () => { h.session.operations.handleQueueEditorIntent(g.coordinateIntent(SUBMITTED)); };

type Phase = { name: string; arm: () => (() => Promise<void>) | null };
type Operation = { name: string; replacing: boolean; copy?: boolean; prepare?: () => Promise<void>; start: () => void; phases: Phase[]; finish?: () => Promise<void>; message?: () => string };

/** Holds the next model hash; returns its release. */
const holdHash = (): Phase["arm"] => () => { const hold = g.holdNextHash(); return async () => { await waitFor(() => expect(hold.requested()).toBe(true)); await act(async () => { await hold.release(); }); }; };
const holdSave = (): Phase["arm"] => () => { const held = h.host.pendingSave = g.deferred(); return async () => { await act(async () => { held.resolve(undefined); }); }; };
const holdCreate = (): Phase["arm"] => () => {
  const held = g.deferred();
  g.overlayHost(async (command, _args, next) => { if (command === "create_local_project") { const reply = await next(); await held.promise; return reply; } return next(); });
  return async () => { await act(async () => { held.resolve(undefined); }); };
};
const holdOpen = (): Phase["arm"] => () => { const held = h.host.pendingOpen = g.deferred(); return async () => { await act(async () => { held.resolve(g.storedEnvelope(structuredClone(OTHER))); }); }; };
const holdDocument = (): Phase["arm"] => () => { const held = h.host.pendingDocument = g.deferred(); return async () => { await act(async () => { held.resolve({ outcome: "opened", file_name: "invented-other.json", byte_count: 10, schema_status: "current", document: structuredClone(OTHER), warnings: [] }); }); }; };
const holdState = (read: () => unknown): Phase["arm"] => () => { const held = h.host.pendingState = g.deferred(); return async () => { await act(async () => { held.resolve(read()); }); }; };
const sameTurn: Phase = { name: "in the same turn as the press", arm: () => null };

let stateRead: unknown = null;
const OPERATIONS: Operation[] = [
  { name: "Save Local Project", replacing: false, start: () => g.menu("file.save-local"),
    phases: [sameTurn, { name: "while its hash is computed", arm: holdHash() }, { name: "while it writes", arm: holdSave() }] },
  { name: "New Local Project (create)", replacing: false, start: () => g.menu("file.new-local"),
    phases: [sameTurn, { name: "while its hash is computed", arm: holdHash() }, { name: "while it writes", arm: holdCreate() }] },
  { name: "Open Most Recent Local Project", replacing: true, start: () => g.menu("file.open-local"),
    phases: [sameTurn, { name: "while it reads", arm: holdOpen() }] },
  { name: "Open Model Document", replacing: true, start: () => g.menu("file.open-model"),
    prepare: async () => { h.host.document = { outcome: "opened", file_name: "invented-other.json", byte_count: 10, schema_status: "current", document: structuredClone(OTHER), warnings: [] }; },
    phases: [sameTurn, { name: "while it reads", arm: holdDocument() }] },
  { name: "Open State", replacing: true,
    prepare: async () => {
      const model = structuredClone(fixture.basis_model);
      model.nodes.find((node) => node.id === "node:A")!.position.y = 9;
      const hash = await hashService.computeModelHash(model);
      stateRead = { state: { ...STATE, model_hash: hash!.value }, record: {}, model, model_document_version: { status: "current" } };
      h.host.states = [(stateRead as { state: unknown }).state];
      g.overlayHost((command, _args, next) => command === "read_model_state" && !h.host.pendingState ? structuredClone(stateRead) : next());
      await act(async () => { await h.session.project.history.refreshStates(); });
    },
    start: () => act(() => { void h.session.project.history.openState(STATE.state_id); }),
    message: () => h.session.project.history.historyMessage ?? "",
    phases: [sameTurn, { name: "while it reads the state", arm: holdState(() => structuredClone(stateRead)) }] },
  { name: "New Blank Project (its units dialog, then its create)", replacing: true, start: () => g.menu("file.new-blank"),
    phases: [sameTurn, { name: "while it creates", arm: holdCreate() }],
    finish: async () => { const create = screen.queryByTestId("project-units-create"); if (create) fireEvent.click(create); } },
  { name: "Save as a new project (the storage conflict's copy)", replacing: false, copy: true,
    prepare: async () => { g.collideOnSave(); },
    start: () => g.menu("file.save-local"),
    phases: [
      { name: "while the conflict dialog is open", arm: () => async () => { fireEvent.click(await screen.findByTestId("replace-project-save-as-new")); } },
      { name: "while the copy's hash is computed", arm: () => () => Promise.resolve() },
      { name: "while the copy is written", arm: holdSave() }
    ] }
];

describe("C2 family: a submission during any part of a project operation waits until the operation has ended", () => {
  const cases = OPERATIONS.flatMap((operation) => operation.phases.map((phase) => ({ operation, phase, label: `${operation.name}, ${phase.name}` })));
  it.each(cases)("$label", async ({ operation, phase }) => {
    await g.render();
    g.native(true);
    await operation.prepare?.();
    let release: (() => Promise<void>) | null = null;
    if (operation.copy) {
      // The copy: Save meets the conflict; the dialog's choice is the press of the copy.
      operation.start();
      await screen.findByTestId("replace-project-prompt");
      if (phase.name === "while the conflict dialog is open") {
        act(submit);
        release = await phase.arm();
      } else {
        const holdCopy = phase.name === "while the copy's hash is computed" ? g.holdNextHash() : null;
        const releaseWrite = phase.name === "while the copy is written" ? phase.arm() : null;
        fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
        if (holdCopy) await waitFor(() => expect(holdCopy.requested()).toBe(true));
        if (releaseWrite) await waitFor(() => expect(h.host.saves.length).toBeGreaterThan(0));
        act(submit);
        release = holdCopy ? async () => { await act(async () => { await holdCopy.release(); }); } : releaseWrite;
      }
    } else if (phase === sameTurn) {
      // Held at its last phase, so that it is still running when the submission is read.
      release = operation.phases.at(-1)!.arm();
      act(() => { operation.start(); submit(); });
    } else {
      release = phase.arm();
      operation.start();
      if (operation.name.startsWith("New Blank")) { await operation.finish?.(); }
      await g.settle(60);
      act(submit);
    }
    await g.settle(60);
    // The operation owns the session: the submission waits at the gate, counted as entered work.
    expect(inQueue()).toBe(false);
    expect(h.session.project.handOvers.waiting()).toBeGreaterThan(0);
    if (release) await release();
    if (phase === sameTurn) await operation.finish?.();
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await waitFor(() => expect(inQueue()).toBe(true));
    // Never carried by the operation's write, and inserted on the model it was prepared on.
    expect(written()).toBe(false);
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    if (operation.replacing) expect((operation.message ?? g.projectMessage)()).toMatch(/work was entered while/);
    if (operation.copy && phase.name !== "while the conflict dialog is open") expect(g.projectMessage()).toMatch(/did not switch to it/);
    expect(h.session.project.handOvers.waiting()).toBe(0);
  }, 30_000);
});

describe("C2 family: only a model or session change stops a prepared save; a selection never does", () => {
  it("a selection while Save Local Project prepares: the save writes and says so", async () => {
    await g.render();
    g.native(true);
    g.queueChange(92);
    const hold = g.holdNextHash();
    g.menu("file.save-local");
    await waitFor(() => expect(hold.requested()).toBe(true));
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { await hold.release(); });
    await waitFor(() => expect(h.host.saves).toHaveLength(1));
    expect(h.host.saves[0]).toHaveLength(1);
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
  }, 30_000);

  it("a selection while the copy prepares (P3, P11): the copy is written, and the gate stays closed throughout", async () => {
    await g.render();
    g.native(true);
    g.queueChange(93);
    g.collideOnSave();
    g.menu("file.save-local");
    await screen.findByTestId("replace-project-prompt");
    const hold = g.holdNextHash();
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(hold.requested()).toBe(true));
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    // The copy runs under the conflicting save's operation: the gate is closed while its hash is computed.
    expect(h.session.project.handOvers.blocked()).toBe(true);
    expect(h.session.project.projectBusy).toBe(true);
    await act(async () => { await hold.release(); });
    await waitFor(() => expect(h.session.model.model!.project.id).toMatch(new RegExp(`^${FIXTURE_ID}:copy-`)));
    expect(h.host.saves.at(-1)).toHaveLength(1);
  }, 30_000);

  it("a model change while Save Local Project prepares: nothing is written, and the save says so", async () => {
    await g.render();
    g.native(true);
    g.queueChange(94);
    const intent = h.session.operations.editorIntents.at(-1)!;
    const hold = g.holdNextHash();
    g.menu("file.save-local");
    await waitFor(() => expect(hold.requested()).toBe(true));
    g.native(false);
    await act(async () => { await h.session.operations.handleApplyIntent(intent); });
    g.native(true);
    await act(async () => { await hold.release(); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(h.host.saves).toHaveLength(0);
    expect(g.projectMessage()).toMatch(/changed while the save was being prepared; nothing was written/);
  }, 30_000);
});

// The model a stored state opens (unused outside Open State).
export type { PreviewModel };
