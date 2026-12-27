import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as hashService from "../../services/hashService";
import * as projectService from "../../services/projectService";
import type { LocalProjectEnvelope, PreviewModel } from "../../types";
import { FIXTURE_ID, guardHarness } from "../../test-support/guardHarness";
import { verifiedSaveReply, type Deferred } from "../../test-support/workLossHost";
import { copyNotTakenUpSentence } from "../history/useModelStateHistory";
import { computeProjectEnvelopeHash } from "../../services/hashService";
import inventedProposal from "../../../../../fixtures/product_preview/invented_agent_proposal.json";
import type { AgentProposal, SelectedReviewTarget } from "../../types";

// C, one classification of a write's ending (DEL-07-11 REQ-006; PR 644 round four, review F's section 2). Every way a
// Save, a Create, a copy ("Save as a new project") and a New Blank can end, on both stores (the browser preview's store
// and a stateful native store), and what the window then says, WHOLE. A write's words come from one classification of
// three:
//   never dispatched, or refused by the store: not saved (or "Save failed" with the store's reason);
//   dispatched and verified: "Saved" or "Created";
//   dispatched and anything else: its reply could not be verified, the store may hold this write, the next save asks.
// "Saved" or "Created" opens a sentence ONLY for a dispatched and verified write (`ends`), and a write whose reply was not
// verified retires the stored base, so the next save asks (`nextSaveAsks`). A copy is named by the id it asked for, never
// by an id from an unverified reply. The rows follow review F's table; F's two probe files are given cases.
const g = guardHarness(invokeMock);
const { h } = g;
const COPY = new RegExp(`^${FIXTURE_ID}:copy-`);
const BLANK = /^project:blank-local-/;
const NAME = "Invented run-sheet authoring basis";
type Store = "browser" | "native";
type Write = "save" | "create";
type Class = "not-written" | "refused" | "verified" | "unverified";
type Tamper = { write: Write; id?: RegExp; before?: () => void; after?: (reply: LocalProjectEnvelope) => unknown; hold?: Deferred<void> };
const hashObj = (value: string) => ({ algorithm: "sha256" as const, value });
const BAD = hashObj(`sha256:${"0".repeat(64)}`);
const SAVED: Record<Store, string> = {
  browser: "Saved local browser-preview project snapshot without external file copies.",
  native: "Saved current project model snapshot without external file copies."
};
const CREATED: Record<Store, string> = {
  browser: "Created local browser-preview project snapshot without external file copies.",
  native: "Created local SQLite project snapshot without external file copies."
};
const unverified = (kind: Write, reason: string) => `The ${kind}'s reply could not be verified: ${reason}. The store may hold this write; the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.`;
const HASHES = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply's hashes do not match what was written";
const OTHER_MODEL = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned model differs from the requested model; the store never rewrites a model document";
const OTHER_PROJECT = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned project identity does not match the requested project";
const UNREADABLE = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the store returned no readable reply";
// Agent 0: a reply that verified and is not this write's own ends in the third class, never "Saved" or "Created".
const notOwn = (kind: Write) => `The ${kind}'s reply is not this write's own: the store may hold this write, and the next save asks before anything is replaced. To see whether it does, open File > Open Local Project… and read when this project was last saved.`;
// The copy's check (Agent 0, commit 10): by its name and the save time, since the source and the copy share their name.
const copyUnverified = (id: string) => `A copy was sent to be saved as a new local project, "${NAME}" (${id}), but its reply could not be verified, so this session did not switch to it. The store may hold this copy; the working model was kept. To check, look in File > Open Local Project… for "${NAME}" saved at about <time>. More than one project can match a name and a time.`;

/** The store under test, and the faults a row puts between the session and it. Every write the session dispatches
 * passes `through`: a fault taken by its write and id runs before the store commits (a refusal), or after (its reply). */
function installStore(kind: Store) {
  const tampers: Tamper[] = [];
  const stored = new Map<string, { envelope: LocalProjectEnvelope; revision: string }>();
  let dispatched = 0;
  // The ids of the writes dispatched, in order.
  const sent: string[] = [];
  const take = (write: Write, id: string) => {
    const index = tampers.findIndex((t) => t.write === write && (t.id ? t.id.test(id) : !COPY.test(id) && !BLANK.test(id)));
    return index < 0 ? null : tampers.splice(index, 1)[0];
  };
  async function through(write: Write, model: PreviewModel, real: () => Promise<LocalProjectEnvelope>) {
    dispatched += 1;
    sent.push(model.project.id);
    const fault = take(write, model.project.id);
    if (!fault) return real();
    fault.before?.();
    const reply = await real();
    if (fault.hold) await fault.hold.promise;
    return fault.after ? fault.after(structuredClone(reply)) : reply;
  }
  let realSaveRef: typeof projectService.saveLocalProject = projectService.saveLocalProject;
  if (kind === "browser") {
    projectService.clearBrowserPreviewStore();
    const realSave = projectService.saveLocalProject;
    realSaveRef = realSave;
    const realCreate = projectService.createLocalProject;
    vi.spyOn(projectService, "saveLocalProject").mockImplementation((...args) => through("save", args[0], () => realSave(...args)) as never);
    vi.spyOn(projectService, "createLocalProject").mockImplementation((...args) => through("create", args[0], () => realCreate(...args)) as never);
  } else {
    // A stateful native store (review F's): it refuses a write whose base is not the stored revision unless confirmed.
    g.overlayHost(async (command, args, next) => {
      if (command === "find_local_project") {
        const record = stored.get(String(args.projectId ?? ""));
        return record ? { project_id: args.projectId, project_name: record.envelope.summary.project_name, storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: record.revision, saved_state_count: 0 } : null;
      }
      if (command === "create_local_project" || command === "save_local_project") {
        const write: Write = command === "create_local_project" ? "create" : "save";
        const request = write === "create" ? { model: args.model, editor_intents: args.editorIntents, expected_base: null, confirmed_revision: args.confirmedRevision }
          : args.request as { model: PreviewModel; editor_intents: unknown[]; expected_base?: string | null; confirmed_revision?: string | null };
        const model = structuredClone(request.model as PreviewModel);
        return through(write, model, async () => {
          const existing = stored.get(model.project.id);
          if (existing && (request.expected_base ?? null) !== existing.revision && (request.confirmed_revision ?? null) !== existing.revision) {
            throw `PROJECT-ID-EXISTS: project \`${model.project.id}\` is already stored; replacing it needs the user's confirmation.`;
          }
          const reply = await verifiedSaveReply(model, structuredClone((request.editor_intents ?? []) as unknown[]), write === "create" ? CREATED.native : SAVED.native);
          stored.set(model.project.id, { envelope: structuredClone(reply), revision: reply.project_envelope_hash!.value });
          return reply;
        });
      }
      return next();
    });
  }
  return {
    fault: (tamper: Tamper) => tampers.push(tamper),
    dispatched: () => dispatched,
    /** The id of the last copy dispatched: the id the copy asked for. */
    copySent: () => sent.filter((id) => COPY.test(id)).at(-1) ?? "",
    /** A refusal as each store gives it: the browser preview's store throws an Error, the native host a string. */
    refusal: (reason: string) => () => { throw kind === "native" ? reason : new Error(reason); },
    refused: (reason: string) => `Save failed: ${reason}`,
    /** Reader G: after this write committed, another writer commits another revision of the same project (the same model,
     * another review record), and the store answers with that revision's reply, its hashes agreeing with its own content. */
    async anotherRevision(own: LocalProjectEnvelope, record: unknown): Promise<LocalProjectEnvelope> {
      if (kind === "native") {
        const another = await verifiedSaveReply(own.model, [record], SAVED.native);
        stored.set(own.model.project.id, { envelope: structuredClone(another), revision: another.project_envelope_hash!.value });
        return another;
      }
      const claim = await computeProjectEnvelopeHash({ model: own.model, editor_intents: [record] as never, proposal: own.proposal,
        selected_review_target: own.selected_review_target, mechanics_result: own.mechanics_result, analysis_run: own.analysis_run, model_hash: own.model_hash });
      return realSaveRef(own.model, [record] as never, own.proposal, own.selected_review_target, own.mechanics_result, own.analysis_run, own.model_hash, claim, null, own.project_envelope_hash?.value ?? null);
    },
    /** Reader G2's class: as `anotherRevision`, but the other revision differs from this write only in its proposal or
     * its selected review target (the same model and records), its claim agreeing with its own content. */
    async anotherRevisionWith(own: LocalProjectEnvelope, change: { proposal?: AgentProposal; selected_review_target?: SelectedReviewTarget }): Promise<LocalProjectEnvelope> {
      const proposal = change.proposal ?? own.proposal;
      const target = change.selected_review_target ?? own.selected_review_target;
      const claim = await computeProjectEnvelopeHash({ model: own.model, editor_intents: own.editor_intents, proposal,
        selected_review_target: target, mechanics_result: own.mechanics_result, analysis_run: own.analysis_run, model_hash: own.model_hash });
      if (kind === "native") {
        const another = { ...structuredClone(own), proposal: structuredClone(proposal), selected_review_target: structuredClone(target), project_envelope_hash: claim } as LocalProjectEnvelope;
        stored.set(own.model.project.id, { envelope: structuredClone(another), revision: claim!.value });
        return another;
      }
      return realSaveRef(own.model, own.editor_intents as never, proposal, target, own.mechanics_result, own.analysis_run, own.model_hash, claim, null, own.project_envelope_hash?.value ?? null);
    },
    /** The selected review target the store holds for `id`, read back. */
    async reviewTarget(id: string): Promise<string | null> {
      if (kind === "native") return ((stored.get(id)?.envelope.selected_review_target ?? null) as SelectedReviewTarget | null)?.id ?? null;
      const wasNative = "__TAURI_INTERNALS__" in window;
      g.native(false);
      try { return (await projectService.openLocalProject(id))?.selected_review_target?.id ?? null; }
      finally { g.native(wasNative); }
    },
    /** The proposal id the store holds for `id`, read back. */
    async proposal(id: string): Promise<string | null> {
      if (kind === "native") return ((stored.get(id)?.envelope.proposal ?? null) as AgentProposal | null)?.proposal_id ?? null;
      const wasNative = "__TAURI_INTERNALS__" in window;
      g.native(false);
      try { return (await projectService.openLocalProject(id))?.proposal?.proposal_id ?? null; }
      finally { g.native(wasNative); }
    },
    /** The operation ids of the records the store holds for `id`, read back. */
    async records(id: string): Promise<string[]> {
      if (kind === "native") return ((stored.get(id)?.envelope.editor_intents ?? []) as Array<{ operation_id: string }>).map((row) => row.operation_id);
      const wasNative = "__TAURI_INTERNALS__" in window;
      g.native(false);
      try { return ((await projectService.openLocalProject(id))?.editor_intents ?? []).map((row) => row.operation_id); }
      finally { g.native(wasNative); }
    },
    /** Another writer's project under the fixture's id: this window holds no base for it (or a base it moved), so
     * its save asks. */
    async foreign() {
      const model = structuredClone(h.session.model.model!);
      if (kind === "native") { stored.set(model.project.id, { envelope: await verifiedSaveReply(model, [], SAVED.native), revision: "rev:foreign" }); return; }
      const wasNative = "__TAURI_INTERNALS__" in window;
      g.native(false);
      try { await projectService.createLocalProject(model, [], null, null, null, null, null, null, (await projectService.findLocalProject(model.project.id))?.revision ?? null); }
      finally { g.native(wasNative); }
    }
  };
}

async function start(kind: Store) {
  await g.render();
  // An edit, applied on the browser route (the native host here serves storage only).
  await g.applyEdit(61);
  const store = installStore(kind);
  g.native(kind === "native");
  return store;
}
const busyEnded = () => waitFor(() => expect(h.session.project.projectBusy).toBe(false));
async function save() {
  g.menu("file.save-local");
  await g.settle(20);
  await busyEnded();
  await g.settle(20);
}
/** A verified save in place: this window's base is the stored revision. */
async function baseline(kind: Store) {
  await save();
  expect(g.projectMessage()).toBe(SAVED[kind]);
}
/** The words, whole, and the classification's one rule: "Saved" or "Created" only for a dispatched and verified write.
 * A continuation's sentence (`continued`) opens with its own refusal ("Not quit: "), never "Saved"; its account of the
 * write follows the same class. */
/** The project line with a copy's or a new blank's check time (the attempt's send time, Agent 0's decisions 10) written
 * as "<time>": the time is the session's clock at the send, which the comparisons do not fix. */
const shown = () => g.projectMessage().replace(/saved at about \d{4}-\d{2}-\d{2} \d{2}:\d{2}\./g, "saved at about <time>.");
function ends(cls: Class, words: string, continued = false) {
  expect(shown()).toBe(words);
  expect({ cls, savedOrCreated: /^(Saved|Created)\b/.test(words) }).toEqual({ cls, savedOrCreated: !continued && cls === "verified" });
  // The third class: a reply that could not be verified, or one that verified and is not this write's own (Agent 0).
  expect({ cls, unverifiedWords: /could not be verified|is not this write's own/.test(words) }).toEqual({ cls, unverifiedWords: cls === "unverified" });
}
/** Whether the next save in place asks before replacing (the stored base was retired or never held). */
async function nextSaveAsks() {
  g.menu("file.save-local");
  await g.settle(30);
  await waitFor(() => expect(screen.queryByTestId("replace-project-prompt") !== null || !h.session.project.projectBusy).toBe(true));
  const asked = screen.queryByTestId("replace-project-prompt") !== null;
  if (asked) {
    fireEvent.click(screen.getByTestId("replace-project-cancel"));
    await busyEnded();
  }
  return asked;
}
/** The storage conflict's copy, "Save as a new project", from Save Local Project. */
async function saveAsCopy(store: ReturnType<typeof installStore>) {
  await store.foreign();
  g.menu("file.save-local");
  fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
}

describe.each<Store>(["browser", "native"])("C family, %s store: every write's ending says what happened, whole", (kind) => {
  describe("a save in place", () => {
    it("verified: Saved, and the next save goes ahead without asking", async () => {
      await start(kind);
      await save();
      ends("verified", SAVED[kind]);
      expect(await nextSaveAsks()).toBe(false);
    }, 30_000);

    it.each([
      { name: "its reply names another model", after: (r: LocalProjectEnvelope) => { r.model.nodes[0].position.y += 999; return r; }, reason: OTHER_MODEL },
      { name: "its reply names another project", after: (r: LocalProjectEnvelope) => ({ ...r, summary: { ...r.summary, project_id: "project:wrong" }, model: { ...r.model, project: { ...r.model.project, id: "project:wrong" } } }), reason: OTHER_PROJECT },
      { name: "its reply carries another envelope hash (F4)", after: (r: LocalProjectEnvelope) => ({ ...r, project_envelope_hash: BAD }), reason: HASHES },
      { name: "its reply carries another model hash (F4)", after: (r: LocalProjectEnvelope) => ({ ...r, model_hash: BAD }), reason: HASHES },
      { name: "its reply cannot be read", after: () => null, reason: UNREADABLE }
    ])("dispatched, $name: its reply could not be verified, and the next save asks", async ({ after, reason }) => {
      const store = await start(kind);
      await baseline(kind);
      store.fault({ write: "save", after });
      await save();
      ends("unverified", unverified("save", reason));
      expect(await nextSaveAsks()).toBe(true);
    }, 30_000);

    it("dispatched, another envelope hash, and an entity selected while it was written: the same words, not silenced (F4)", async () => {
      const store = await start(kind);
      await baseline(kind);
      const hold = g.deferred<void>();
      store.fault({ write: "save", hold, after: (r) => ({ ...r, project_envelope_hash: BAD }) });
      g.menu("file.save-local");
      await waitFor(() => expect(store.dispatched()).toBe(2));
      act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
      await act(async () => { hold.resolve(); });
      await busyEnded();
      await g.settle(30);
      ends("unverified", unverified("save", HASHES));
    }, 30_000);

    it("dispatched and verified, but its reply is another revision's (reader G): not this write's own, never Saved; no base kept, the model still edited, and the next save asks; the other writer's record stands", async () => {
      const store = await start(kind);
      await baseline(kind);
      g.native(false);
      await g.applyEdit(70);
      g.native(kind === "native");
      g.queueChange(67);
      const other = g.coordinateIntent(68);
      store.fault({ write: "save", after: (reply) => store.anotherRevision(reply as LocalProjectEnvelope, other) });
      await save();
      ends("unverified", notOwn("save"));
      expect(h.session.project.modelEdited).toBe(true);
      expect(await store.records(FIXTURE_ID)).toEqual([other.operation_id]);
      expect(await nextSaveAsks()).toBe(true);
      expect(await store.records(FIXTURE_ID)).toEqual([other.operation_id]);
    }, 30_000);

    it.each([
      { name: "its proposal (reader G2's class)", change: { proposal: inventedProposal as AgentProposal }, read: (store: ReturnType<typeof installStore>) => store.proposal(FIXTURE_ID), other: (inventedProposal as AgentProposal).proposal_id },
      { name: "its selected review target", change: { selected_review_target: { target_type: "model_entity", id: "node:B" } as SelectedReviewTarget }, read: (store: ReturnType<typeof installStore>) => store.reviewTarget(FIXTURE_ID), other: "node:B" }
    ])("dispatched and verified, but its reply is another revision's differing only in $name: not this write's own, never Saved; no base kept, the model still edited, and the next save asks; the other revision stands", async ({ change, read, other }) => {
      const store = await start(kind);
      await baseline(kind);
      g.native(false);
      await g.applyEdit(70);
      g.native(kind === "native");
      store.fault({ write: "save", after: (reply) => store.anotherRevisionWith(reply as LocalProjectEnvelope, change) });
      await save();
      ends("unverified", notOwn("save"));
      expect(h.session.project.modelEdited).toBe(true);
      expect(await read(store)).toBe(other);
      expect(await nextSaveAsks()).toBe(true);
      expect(await read(store)).toBe(other);
    }, 30_000);

    it("refused by the store before it committed: Save failed with the store's reason, and the next save asks", async () => {
      const store = await start(kind);
      await baseline(kind);
      store.fault({ write: "save", before: store.refusal("STORE-WRITE-FAILED: invented disk full") });
      await save();
      ends("refused", store.refused("STORE-WRITE-FAILED: invented disk full"));
      expect(await nextSaveAsks()).toBe(true);
    }, 30_000);

    it("an error after the store committed (the transport lost its reply): Save failed, and the next save asks (review F's note: not told apart from a refusal at the transport)", async () => {
      const store = await start(kind);
      await baseline(kind);
      store.fault({ write: "save", after: store.refusal("TRANSPORT: invented reply lost after commit") });
      await save();
      ends("refused", store.refused("TRANSPORT: invented reply lost after commit"));
      expect(await nextSaveAsks()).toBe(true);
    }, 30_000);

    it("a change queued while it was written: Saved (the write verified), the change kept in the queue and said", async () => {
      const store = await start(kind);
      await baseline(kind);
      const hold = g.deferred<void>();
      store.fault({ write: "save", hold });
      g.menu("file.save-local");
      await waitFor(() => expect(store.dispatched()).toBe(2));
      g.queueChange(66);
      await act(async () => { hold.resolve(); });
      await busyEnded();
      await g.settle(30);
      await waitFor(() => expect(h.session.operations.editorIntents).toHaveLength(1));
      // The write verified and carried no queued change: the change queued after it was dispatched waits in the queue.
      ends("verified", SAVED[kind]);
      expect(await nextSaveAsks()).toBe(false);
    }, 30_000);

    it("the storage conflict cancelled: not saved, the stored project kept", async () => {
      const store = await start(kind);
      await store.foreign();
      g.menu("file.save-local");
      fireEvent.click(await screen.findByTestId("replace-project-cancel"));
      await busyEnded();
      // Whole but for the stored project's time, which is written in the host's locale and time zone.
      expect(g.projectMessage()).toMatch(new RegExp(`^Not saved: the stored project "${NAME}" \\(${FIXTURE_ID}\\), last saved [0-9/]+, [0-9:]+ [AP]M was kept\\.$`));
      ends("not-written", g.projectMessage());
    }, 30_000);

    it("the model's hash could not be computed: nothing dispatched, not saved, and the base is kept", async () => {
      const store = await start(kind);
      await baseline(kind);
      vi.spyOn(hashService, "computeModelHash").mockResolvedValueOnce(null);
      await save();
      expect(store.dispatched()).toBe(1);
      ends("not-written", "Not saved: the model's hash could not be computed, so nothing was written. Save again.");
      expect(await nextSaveAsks()).toBe(false);
    }, 30_000);

    it("an Apply while it was written: Saved (the write verified), and the next save goes ahead", async () => {
      const store = await start(kind);
      await baseline(kind);
      g.queueChange(62);
      const hold = g.deferred<void>();
      store.fault({ write: "save", hold });
      g.menu("file.save-local");
      await waitFor(() => expect(store.dispatched()).toBe(2));
      g.native(false);
      const intent = h.session.operations.editorIntents.at(-1)!;
      await act(async () => { await h.session.operations.handleApplyIntent(intent); });
      g.native(kind === "native");
      await act(async () => { hold.resolve(); });
      await busyEnded();
      await g.settle(30);
      // The write carried the queued change as a record; the Apply then took it into the model.
      ends("verified", `${SAVED[kind]} 1 queued change saved with the project as a record to queue again after reopening, not as part of the model.`);
      expect(await nextSaveAsks()).toBe(false);
    }, 30_000);
  });

  describe("a copy, Save as a new project", () => {
    it("verified: taken up, the window on the copy", async () => {
      const store = await start(kind);
      await saveAsCopy(store);
      await waitFor(() => expect(h.session.model.model!.project.id).toMatch(COPY));
      await busyEnded();
      expect(h.session.model.model!.project.id).toBe(store.copySent());
      ends("verified", SAVED[kind]);
    }, 30_000);

    it.each([
      { name: "its reply names another model", after: (r: LocalProjectEnvelope) => { r.model.nodes[0].position.y += 555; return r; } },
      { name: "its reply names another project (F6: never that project's id)", after: (r: LocalProjectEnvelope) => ({ ...r, summary: { ...r.summary, project_id: "project:other-id" }, model: { ...r.model, project: { ...r.model.project, id: "project:other-id" } } }) },
      { name: "its reply carries another envelope hash", after: (r: LocalProjectEnvelope) => ({ ...r, project_envelope_hash: BAD }) },
      { name: "its reply cannot be read", after: (r: LocalProjectEnvelope) => ({ ...r, model: null }) }
    ])("dispatched, $name: its reply could not be verified, named by the id it asked for", async ({ after }) => {
      const store = await start(kind);
      store.fault({ write: "save", id: COPY, after });
      await saveAsCopy(store);
      await busyEnded();
      await g.settle(30);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      ends("unverified", copyUnverified(store.copySent()));
      expect(g.projectMessage()).not.toContain("project:other-id");
    }, 30_000);

    it("dispatched and verified, but its reply is another revision of the copy's id differing only in its proposal (Agent 0): not taken up, never \"Saved\", named by the id it asked for", async () => {
      const store = await start(kind);
      store.fault({ write: "save", id: COPY, after: (reply) => store.anotherRevisionWith(reply as LocalProjectEnvelope, { proposal: inventedProposal as AgentProposal }) });
      await saveAsCopy(store);
      await busyEnded();
      await g.settle(30);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      ends("unverified", copyUnverified(store.copySent()));
      expect(g.projectMessage()).not.toMatch(/\b(Saved|Created)\b/);
    }, 30_000);

    it("refused by the store before it committed: Save failed with the store's reason", async () => {
      const store = await start(kind);
      store.fault({ write: "save", id: COPY, before: store.refusal("STORE-WRITE-FAILED: invented busy store") });
      await saveAsCopy(store);
      await busyEnded();
      ends("refused", store.refused("STORE-WRITE-FAILED: invented busy store"));
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    }, 30_000);

    it("an error after the store committed the copy: Save failed (review F's note), the window on its source", async () => {
      const store = await start(kind);
      store.fault({ write: "save", id: COPY, after: store.refusal("TRANSPORT: invented reply lost after commit") });
      await saveAsCopy(store);
      await busyEnded();
      ends("refused", store.refused("TRANSPORT: invented reply lost after commit"));
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    }, 30_000);

    it("the copy's model hash could not be computed: nothing dispatched, nothing in this session changed", async () => {
      const store = await start(kind);
      const real = hashService.computeModelHash;
      vi.spyOn(hashService, "computeModelHash").mockImplementation((model) => COPY.test(model.project.id) ? Promise.resolve(null) : real(model));
      await saveAsCopy(store);
      await busyEnded();
      ends("not-written", "Not saved as a new project: the copy's model hash could not be computed, so nothing was written and this command changed nothing. Save again.");
      expect(store.dispatched()).toBeLessThanOrEqual(2);
    }, 30_000);

    it("an Apply while it was written: Saved a copy, not taken up: the Apply is work entered since the copy was chosen", async () => {
      const store = await start(kind);
      g.queueChange(63);
      const hold = g.deferred<void>();
      store.fault({ write: "save", id: COPY, hold });
      await saveAsCopy(store);
      await waitFor(() => expect(store.copySent()).toMatch(COPY));
      g.native(false);
      const intent = h.session.operations.editorIntents.at(-1)!;
      await act(async () => { await h.session.operations.handleApplyIntent(intent); });
      g.native(kind === "native");
      await act(async () => { hold.resolve(); });
      await busyEnded();
      await g.settle(30);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      ends("verified", `Saved a copy as a new local project, "${NAME}" (${store.copySent()}), but this session did not switch to it: work was entered while it was written. The working model and that work were kept here; File > Open Local Project… lists the copy.`);
    }, 30_000);

    it("an Undo back to the saved model while it was written: Saved a copy, not taken up because the model changed (F6, F-P4)", async () => {
      const store = await start(kind);
      await baseline(kind);
      g.native(false);
      await g.applyEdit(65);
      g.native(kind === "native");
      const hold = g.deferred<void>();
      store.fault({ write: "save", id: COPY, hold });
      await saveAsCopy(store);
      await waitFor(() => expect(store.copySent()).toMatch(COPY));
      fireEvent.click(screen.getByTestId("workspace-undo"));
      await waitFor(() => expect(h.session.project.modelEdited).toBe(false));
      await act(async () => { hold.resolve(); });
      await busyEnded();
      await g.settle(30);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      ends("verified", `Saved a copy as a new local project, "${NAME}" (${store.copySent()}), but this session did not switch to it: the working model changed while it was written, and the copy holds the model as it was. The working model was kept here; File > Open Local Project… lists the copy.`);
    }, 30_000);

    it("work entered while it was written: Saved a copy, not taken up, the work kept", async () => {
      const store = await start(kind);
      const hold = g.deferred<void>();
      store.fault({ write: "save", id: COPY, hold });
      await saveAsCopy(store);
      await waitFor(() => expect(store.copySent()).toMatch(COPY));
      g.queueChange(64);
      await act(async () => { hold.resolve(); });
      await busyEnded();
      await g.settle(30);
      const id = store.copySent();
      ends("verified", `Saved a copy as a new local project, "${NAME}" (${id}), but this session did not switch to it: work was entered while it was written. The working model and that work were kept here; File > Open Local Project… lists the copy.`);
    }, 30_000);
  });

  describe("Save, then continue (native: Quit; the browser preview, which has no Quit: New Blank): the continuation says what the write's ending was", () => {
    const NOT = kind === "native" ? "Not quit" : "Not created";
    async function saveThenQuit(during?: () => Promise<void>) {
      const id = kind === "native" ? g.closeRequest("quit") : (g.menu("file.new-blank"), null);
      await screen.findByTestId("unsaved-changes-prompt");
      fireEvent.click(screen.getByTestId("unsaved-changes-save"));
      await during?.();
      if (id !== null) await waitFor(() => expect(g.answer(id)).toBeDefined());
      else await busyEnded();
      await g.settle(60);
      if (id !== null) expect(g.answer(id)?.proceed).toBe(false);
      else expect(screen.queryByTestId("project-units-dialog")).toBeNull();
    }
    it("in place, another envelope hash: the save could not be confirmed, the store may hold it", async () => {
      const store = await start(kind);
      await baseline(kind);
      g.queueChange(71);
      store.fault({ write: "save", after: (r) => ({ ...r, project_envelope_hash: BAD }) });
      await saveThenQuit();
      ends("unverified", `${NOT}: the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced. Nothing was closed or replaced, and the working model and 1 queued change were kept. To see whether it does, open File > Open Local Project… and read when this project was last saved.`, true);
    }, 30_000);

    it("the copy's reply cannot be read (F6, F-P3): the copy was sent and its reply could not be verified, named by the id it asked for", async () => {
      const store = await start(kind);
      g.queueChange(72);
      await store.foreign();
      store.fault({ write: "save", id: COPY, after: (r) => ({ ...r, model: null }) });
      await saveThenQuit(async () => { fireEvent.click(await screen.findByTestId("replace-project-save-as-new")); });
      ends("unverified", `${NOT}: a copy was sent to be saved as a new local project, "${NAME}" (${store.copySent()}), and its reply could not be verified, so this window did not take it up; the store may hold this copy. Nothing was closed or replaced, and the working model and its unsaved edits, and 1 queued change, were kept. To check, look in File > Open Local Project… for "${NAME}" saved at about <time>. More than one project can match a name and a time.`, true);
    }, 30_000);

    it("an Undo back to the saved model while the copy was written (F6, F-P4): the copy was written and not taken up, because the model changed", async () => {
      const store = await start(kind);
      await baseline(kind);
      g.native(false);
      await g.applyEdit(73);
      g.queueChange(74);
      g.native(kind === "native");
      await store.foreign();
      const hold = g.deferred<void>();
      store.fault({ write: "save", id: COPY, hold });
      await saveThenQuit(async () => {
        fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
        await waitFor(() => expect(store.copySent()).toMatch(COPY));
        fireEvent.click(screen.getByTestId("workspace-undo"));
        await waitFor(() => expect(h.session.project.modelEdited).toBe(false));
        await act(async () => { hold.resolve(); });
      });
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      ends("verified", `${NOT}: the save wrote a copy as a new local project, "${NAME}" (${store.copySent()}), and this window did not take it up: the working model changed while it was written. Nothing was closed or replaced, and the working model and 1 queued change were kept.`, true);
    }, 30_000);
  });

  describe("a create, New Local Project", () => {
    it("verified: Created", async () => {
      await start(kind);
      g.menu("file.new-local");
      await g.settle(20);
      await busyEnded();
      ends("verified", CREATED[kind]);
    }, 30_000);

    it("dispatched, another envelope hash: its reply could not be verified, never Created (F4)", async () => {
      const store = await start(kind);
      store.fault({ write: "create", after: (r) => ({ ...r, project_envelope_hash: BAD }) });
      g.menu("file.new-local");
      await g.settle(20);
      await busyEnded();
      ends("unverified", unverified("create", HASHES));
      expect(await nextSaveAsks()).toBe(true);
    }, 30_000);

    // Reader K's sixteen, the create's two forms (new to the family): the store answers with a reply of a revision other
    // than the one written, verifying on its own terms.
    it("dispatched, its reply another revision's with another model (reader K: the revision before the write): could not be verified, never Created, the next save asks", async () => {
      const store = await start(kind);
      store.fault({ write: "create", after: async (r) => { const earlier = structuredClone(r.model); earlier.nodes[0].position.y += 444; return verifiedSaveReply(earlier, r.editor_intents as unknown[], CREATED[kind]); } });
      g.menu("file.new-local");
      await g.settle(20);
      await busyEnded();
      ends("unverified", unverified("create", OTHER_MODEL));
      expect(h.session.project.modelEdited).toBe(true);
      expect(await nextSaveAsks()).toBe(true);
    }, 30_000);

    it("dispatched and verified, but its reply is another revision's differing only in its selected review target (reader K): not this write's own, never Created; the model still edited, the next save asks, the other revision stands", async () => {
      const store = await start(kind);
      store.fault({ write: "create", after: (reply) => store.anotherRevisionWith(reply as LocalProjectEnvelope, { selected_review_target: { target_type: "model_entity", id: "node:B" } as SelectedReviewTarget }) });
      g.menu("file.new-local");
      await g.settle(20);
      await busyEnded();
      ends("unverified", notOwn("create"));
      expect(h.session.project.projectOperation).toBe("create_reply_unverified");
      expect(h.session.project.modelEdited).toBe(true);
      expect(await store.reviewTarget(FIXTURE_ID)).toBe("node:B");
      expect(await nextSaveAsks()).toBe(true);
      expect(await store.reviewTarget(FIXTURE_ID)).toBe("node:B");
    }, 30_000);
  });

  describe("New Blank", () => {
    async function newBlank() {
      g.menu("file.new-blank");
      const prompt = await screen.findByTestId("unsaved-changes-prompt").catch(() => null);
      if (prompt) fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
      fireEvent.click(await screen.findByTestId("project-units-create"));
      await g.settle(30);
      await busyEnded();
    }
    it("verified: Created, the window on the blank project", async () => {
      await start(kind);
      await newBlank();
      expect(h.session.model.model!.project.id).toMatch(BLANK);
      ends("verified", "Created blank local model document without fixture entities, engineering values or external file copies.");
    }, 30_000);

    it("the blank model's hash could not be computed: nothing dispatched, not created (F1)", async () => {
      const store = await start(kind);
      const real = hashService.computeModelHash;
      vi.spyOn(hashService, "computeModelHash").mockImplementation((model) => BLANK.test(model.project.id) ? Promise.resolve(null) : real(model));
      const before = store.dispatched();
      await newBlank();
      expect(store.dispatched()).toBe(before);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      ends("not-written", "Not created: the model's hash could not be computed, so nothing was written. Choose New Blank again.");
    }, 30_000);

    it("dispatched, another envelope hash: its reply could not be verified, not opened, no base recorded (F1)", async () => {
      const store = await start(kind);
      await baseline(kind);
      // The id and name the create asked for (the store's honest reply carries the request's model, before the fault).
      let asked = { id: "", name: "" };
      store.fault({ write: "create", id: BLANK, after: (r) => { asked = { id: r.model.project.id, name: r.model.project.name }; return { ...r, project_envelope_hash: hashObj(`sha256:${"e".repeat(64)}`) }; } });
      await newBlank();
      expect(asked.id).toMatch(BLANK);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      ends("unverified", `The create's reply could not be verified: ${HASHES}. The store may hold this write, as the new blank project "${asked.name}" (${asked.id}); this window did not open it and kept the working model. To check, look in File > Open Local Project… for "${asked.name}" saved at about <time>. More than one project can match a name and a time.`);
      // Nothing was recorded from that reply: the window's own base (its verified save) still stands, so its next save
      // goes ahead; the blank's unverified revision was never taken as a base (F1's M1 is unreachable: not opened).
      expect(await nextSaveAsks()).toBe(false);
    }, 30_000);

    // Reader K's sixteen, New Blank's two forms: answered with the working project's own earlier revision (another project
    // identity: new to the family), and with a verifying reply of another revision of the blank (on the native store new to
    // the family; on the browser store reader G2's given case holds it with another proposal).
    it("dispatched, its reply the working project's earlier revision (reader K): could not be verified, not opened, no base recorded", async () => {
      const store = await start(kind);
      await baseline(kind);
      const earlier = await verifiedSaveReply(structuredClone(h.session.model.model!), [], CREATED[kind]);
      let asked = { id: "", name: "" };
      store.fault({ write: "create", id: BLANK, after: (r) => { asked = { id: r.model.project.id, name: r.model.project.name }; return structuredClone(earlier); } });
      await newBlank();
      expect(asked.id).toMatch(BLANK);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      ends("unverified", `The create's reply could not be verified: ${OTHER_PROJECT}. The store may hold this write, as the new blank project "${asked.name}" (${asked.id}); this window did not open it and kept the working model. To check, look in File > Open Local Project… for "${asked.name}" saved at about <time>. More than one project can match a name and a time.`);
      expect(await nextSaveAsks()).toBe(false);
    }, 30_000);

    it("dispatched and verified, but its reply is another revision of the blank differing only in its selected review target (reader K): not its own, not opened, never Created; the other revision stands", async () => {
      const store = await start(kind);
      await baseline(kind);
      let asked = { id: "", name: "" };
      store.fault({ write: "create", id: BLANK, after: (r) => { asked = { id: r.model.project.id, name: r.model.project.name }; return store.anotherRevisionWith(r, { selected_review_target: { target_type: "model_entity", id: "node:B" } as SelectedReviewTarget }); } });
      await newBlank();
      expect(asked.id).toMatch(BLANK);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      expect(h.session.project.projectOperation).toBe("create_blank_reply_unverified");
      ends("unverified", `The create's reply is not this write's own: the store may hold this write, as the new blank project "${asked.name}" (${asked.id}); this window did not open it and kept the working model. To check, look in File > Open Local Project… for "${asked.name}" saved at about <time>. More than one project can match a name and a time.`);
      expect(await store.reviewTarget(asked.id)).toBe("node:B");
      expect(await nextSaveAsks()).toBe(false);
    }, 30_000);

    // A New Blank superseded by work entered while its create was pending (round four, Agent 0): "was created" and "is
    // stored locally" only of a reply that verified; otherwise the unverified create's words. Reader G's wording case.
    it.each([
      { name: "its reply verified: not opened, and the blank is said to be stored", verified: true },
      { name: "its reply not verified: the unverified create's words", verified: false }
    ])("work entered while the create was pending, $name", async ({ verified }) => {
      const store = await start(kind);
      const hold = g.deferred<void>();
      let asked = { id: "", name: "" };
      store.fault({ write: "create", id: BLANK, hold, after: (r) => { asked = { id: r.model.project.id, name: r.model.project.name }; return verified ? r : { ...r, project_envelope_hash: hashObj(`sha256:${"0".repeat(64)}`) }; } });
      g.menu("file.new-blank");
      const prompt = await screen.findByTestId("unsaved-changes-prompt").catch(() => null);
      if (prompt) fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
      fireEvent.click(await screen.findByTestId("project-units-create"));
      await waitFor(() => expect(store.dispatched()).toBeGreaterThan(0));
      g.native(false);
      g.queueChange(69);
      g.native(kind === "native");
      await act(async () => { hold.resolve(); });
      await busyEnded();
      await g.settle(30);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      if (verified) ends("verified", `NEW-BLANK-SUPERSEDED: the new blank project "${asked.name}" (${asked.id}) was created but not opened, because work was entered while it was being created. This session keeps the working model and that work. The blank is stored locally: File > Open Local Project… lists it.`, true);
      else ends("unverified", `The create's reply could not be verified: ${HASHES}. The store may hold this write, as the new blank project "${asked.name}" (${asked.id}); this window did not open it and kept the working model. To check, look in File > Open Local Project… for "${asked.name}" saved at about <time>. More than one project can match a name and a time.`);
    }, 30_000);

    // The same New Blank, superseded (work entered, or the model changed: `!stillCurrent()`), whose reply verified and is
    // another revision's (its proposal differs; its claim agrees with its own content and is not the one sent). Written
    // by hand from the classification (Agent 0): not taken up, the window keeps its model and the work, no base is
    // recorded from the reply, and the words are the not-own create's sentence for a blank, never "was created",
    // "is stored locally", "Created" or "Saved"; the store holds the other revision, read back.
    it.each([
      { cause: "work entered while the create was pending" },
      { cause: "the model changed while the create was pending" }
    ])("$cause, its reply verified and another revision's: not its own, not opened, never created or stored", async ({ cause }) => {
      const store = await start(kind);
      await baseline(kind);
      const hold = g.deferred<void>();
      let asked = { id: "", name: "" };
      store.fault({ write: "create", id: BLANK, hold, after: (r) => {
        asked = { id: r.model.project.id, name: r.model.project.name };
        return store.anotherRevisionWith(r, { proposal: inventedProposal as AgentProposal });
      } });
      if (!cause.startsWith("work")) {
        g.native(false);
        g.queueChange(72);
        g.native(kind === "native");
      }
      g.menu("file.new-blank");
      await waitFor(() => expect(screen.queryByTestId("unsaved-changes-prompt") ?? screen.queryByTestId("project-units-create")).not.toBeNull());
      if (screen.queryByTestId("unsaved-changes-prompt")) fireEvent.click(screen.getByTestId("unsaved-changes-discard"));
      fireEvent.click(await screen.findByTestId("project-units-create"));
      await waitFor(() => expect(store.dispatched()).toBeGreaterThan(0));
      g.native(false);
      const entered = g.coordinateIntent(69);
      if (cause.startsWith("work")) g.queueChange(69);
      else {
        // The change queued before New Blank (and kept by its question's answer) is applied while the create is pending.
        const intent = h.session.operations.editorIntents.at(-1)!;
        await act(async () => { await h.session.operations.handleApplyIntent(intent); });
        await waitFor(() => expect(h.session.project.modelEdited).toBe(true));
      }
      g.native(kind === "native");
      await act(async () => { hold.resolve(); });
      await busyEnded();
      await g.settle(30);
      expect(asked.id).toMatch(BLANK);
      expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
      expect(h.session.project.projectOperation).toBe("create_blank_reply_unverified");
      ends("unverified", `The create's reply is not this write's own: the store may hold this write, as the new blank project "${asked.name}" (${asked.id}); this window did not open it and kept the working model. To check, look in File > Open Local Project… for "${asked.name}" saved at about <time>. More than one project can match a name and a time.`);
      expect(g.projectMessage()).not.toMatch(/was created|is stored locally|\b(Created|Saved)\b/);
      if (cause.startsWith("work")) expect(h.session.operations.editorIntents.map((intent) => intent.operation_id)).toContain(entered.operation_id);
      else expect(h.session.project.modelEdited).toBe(true);
      expect(await store.proposal(asked.id)).toBe((inventedProposal as AgentProposal).proposal_id);
      // No base from the blank's reply: the one stored base is still the working project's, so its save goes ahead.
      expect(await nextSaveAsks()).toBe(false);
    }, 30_000);
  });
});

describe("C family, native store only: a save that keeps the stored proposal, whose reply fails the store's integrity check (F5)", () => {
  async function openWithUnadmittedProposal() {
    await g.render();
    g.native(true);
    const withBadProposal = await verifiedSaveReply(structuredClone(h.session.model.model!), [], "Opened stored project.");
    (withBadProposal as unknown as Record<string, unknown>).proposal = { broken: true };
    g.overlayHost((command, args, next) => {
      if (command === "open_local_project") return structuredClone(withBadProposal);
      // The store committed; its reply carries no well-formed envelope hash (projectService refuses to read it).
      if (command === "save_local_project" && (args.request as Record<string, unknown>).keep_stored_proposal === true) {
        return { ...structuredClone(withBadProposal), proposal: null, project_envelope_hash: { value: "not-a-valid-hash" } };
      }
      return next();
    });
    g.menu("file.open-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/A review proposal/));
  }
  const KEPT = `PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: a kept save's reply must carry the store's envelope hash for project \`${FIXTURE_ID}\``;
  it("Save Local Project: its reply could not be verified, never Save failed", async () => {
    await openWithUnadmittedProposal();
    await save();
    ends("unverified", unverified("save", KEPT));
  }, 30_000);
  it("Save, then Quit: the save could not be confirmed, never \"the local project was not saved\"", async () => {
    await openWithUnadmittedProposal();
    g.queueChange(81);
    const id = g.closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    await waitFor(() => expect(g.answer(id)?.proceed).toBe(false));
    await g.settle(60);
    ends("unverified", "Not quit: the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced. Nothing was closed or replaced, and the working model and 1 queued change were kept. To see whether it does, open File > Open Local Project… and read when this project was last saved.", true);
  }, 30_000);
});

describe("C family, native store only: the native custody saves' reply carries no records (the premise, stated)", () => {
  it("a verified reply of a native custody save (a native result, or a reopened run) is taken as confirming its write: the reply carries no stored records and no digest of them, so another revision's reply with the same model would not be detected", () => {
    const session = readFileSync(resolve(__dirname, "../workspace/workspaceSession.ts"), "utf8");
    // adoptNativeSave builds the envelope from the request's own records; thisWriteConfirmed's native branch reads only
    // the restored payload hash and flag, then returns true for a verified reply. Nothing here is built (Agent 0).
    expect(session).toMatch(/function adoptNativeSave\(reply: NativeProjectSave, model: PreviewModel, editorIntents: EditorOperationIntent\[\]\)[\s\S]{0,120}editor_intents: editorIntents,/);
    const branch = session.slice(session.indexOf("if (reply.native !== undefined) {"), session.indexOf("const stored = reply.editor_intents;"));
    expect(branch).not.toMatch(/editor_intents/);
    expect(branch.trim().endsWith("return true;\n      }")).toBe(true);
  });
});

describe("Reader G's given case: another revision's reply for the same project is no base", () => {
  it("an unconfirmed same-model reply for a different revision does not authorize a replacement: the next save asks, and the other writer's record stands in the store, read back", async () => {
    projectService.clearBrowserPreviewStore();
    await g.render();
    await g.applyEdit(301);
    g.queueChange(302);
    const otherRecord = g.coordinateIntent(303);
    const realSave = projectService.saveLocalProject;
    let intended: string | undefined;
    let concurrent: string | undefined;
    const dispatched: Array<string | null | undefined> = [];
    vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => {
      dispatched.push(args[9]);
      const own = await realSave(...args);
      if (dispatched.length !== 1) return own;
      intended = own.project_envelope_hash?.value;
      const claim = await computeProjectEnvelopeHash({
        model: own.model, editor_intents: [otherRecord], proposal: own.proposal,
        selected_review_target: own.selected_review_target, mechanics_result: own.mechanics_result,
        analysis_run: own.analysis_run, model_hash: own.model_hash
      });
      const another = await realSave(own.model, [otherRecord], own.proposal, own.selected_review_target,
        own.mechanics_result, own.analysis_run, own.model_hash, claim, null, intended);
      concurrent = another.project_envelope_hash?.value;
      return another;
    });
    g.menu("file.save-local");
    await waitFor(() => expect(concurrent).toBeDefined());
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    const before = await projectService.openLocalProject(FIXTURE_ID);
    expect(concurrent).not.toBe(intended);
    expect(before?.editor_intents.map((row) => row.operation_id)).toEqual([otherRecord.operation_id]);
    g.menu("file.save-local");
    await waitFor(() => expect(dispatched).toHaveLength(2));
    // Reversed (reader G's probe expected the other revision as the base and no question): no base was kept from that reply.
    expect(dispatched[1]).toBeNull();
    fireEvent.click(await screen.findByTestId("replace-project-cancel"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    const after = await projectService.openLocalProject(FIXTURE_ID);
    expect(after?.editor_intents.map((row) => row.operation_id)).toEqual([otherRecord.operation_id]);
    projectService.clearBrowserPreviewStore();
  }, 30_000);
});

describe("Reader G2's given case: New Blank answered with another revision's reply (the same model, another proposal) is no base", () => {
  it("New Blank does not take that reply up: not this write's own, never Created; the window keeps its model, and the other revision's proposal stands in the store, read back", async () => {
    projectService.clearBrowserPreviewStore();
    await g.render();
    const realCreate = projectService.createLocalProject;
    const realSave = projectService.saveLocalProject;
    const proposal = inventedProposal as AgentProposal;
    let createdId = "";
    let intendedRevision: string | undefined;
    let otherRevision: string | undefined;
    const nextSaveBases: Array<string | null | undefined> = [];
    vi.spyOn(projectService, "createLocalProject").mockImplementation(async (...args) => {
      const own = await realCreate(...args);
      createdId = own.summary.project_id;
      intendedRevision = own.project_envelope_hash?.value;
      const hash = await computeProjectEnvelopeHash({
        model: own.model, editor_intents: [], proposal, selected_review_target: null,
        mechanics_result: null, analysis_run: null, model_hash: own.model_hash
      });
      const other = await realSave(own.model, [], proposal, null, null, null, own.model_hash, hash, null, intendedRevision);
      otherRevision = other.project_envelope_hash?.value;
      return other;
    });
    vi.spyOn(projectService, "saveLocalProject").mockImplementation((...args) => {
      nextSaveBases.push(args[9]);
      return realSave(...args);
    });
    g.menu("file.new-blank");
    fireEvent.click(await screen.findByTestId("project-units-create"));
    await waitFor(() => expect(h.session.project.projectOperation).toBe("create_blank_reply_unverified"));
    const blank = h.session.model.model!;
    expect(blank.project.id).toBe(FIXTURE_ID);
    expect(shown()).toBe(`The create's reply is not this write's own: the store may hold this write, as the new blank project "Blank Local Model" (${createdId}); this window did not open it and kept the working model. To check, look in File > Open Local Project… for "Blank Local Model" saved at about <time>. More than one project can match a name and a time.`);
    expect(g.projectMessage()).not.toMatch(/\b(Saved|Created)\b/);
    expect(otherRevision).not.toBe(intendedRevision);
    // Reversed (reader G2's test expected the blank taken up, the other revision as its base, no question, and the
    // proposal removed): nothing is taken up, and the other revision's proposal stands in the store.
    const after = await projectService.openLocalProject(createdId);
    expect(after?.proposal?.proposal_id).toBe(proposal.proposal_id);
    expect(nextSaveBases).toEqual([]);
    projectService.clearBrowserPreviewStore();
  }, 30_000);
});

// Reader I (Agent 0's rule): a reopened saved run re-saved unchanged sends the history's STORED claim (workspaceSession's
// `envelopeHash`), which may be current, stale (another content's hash) or absent; whether its reply is its own is decided
// by the two envelope hashes the window computes, never by that claim. Browser preview's store only: on the native store
// a reopened run is held natively (`restored`) and re-saved from its handle, where the window computes neither hash (the
// premise). Every expectation below is written from the code (Agent 0: "the table is written from the code").
describe("C family, browser store: a reopened saved run re-saved, by its stored claim (reader I)", () => {
  const minimalRun = (ref: string) => ({ schema_version: "0.2.0", run_id: "run:reader-i", model_ref: ref, status: { mechanics: "ok" } } as unknown as import("../../types").MechanicsResult);
  /** A stored project holding a run, its stored claim current, stale (the hash of the same content with a proposal: another
   * revision's) or absent, opened from the store as a historical saved run. */
  async function openedWithClaim(claim: "current" | "stale" | "none", id: string) {
    projectService.clearBrowserPreviewStore();
    await g.render();
    const model = structuredClone(h.session.model.model!);
    model.project.id = id;
    const modelHash = await hashService.computeModelHash(model);
    const run = minimalRun(id);
    const proposal = inventedProposal as AgentProposal;
    const otherHash = (await computeProjectEnvelopeHash({ model, editor_intents: [], proposal, selected_review_target: null, mechanics_result: run, analysis_run: null, model_hash: modelHash }))!;
    const currentHash = (await computeProjectEnvelopeHash({ model, editor_intents: [], proposal: null, selected_review_target: null, mechanics_result: run, analysis_run: null, model_hash: modelHash }))!;
    await projectService.createLocalProject(model, [], null, null, run, null, modelHash, claim === "current" ? currentHash : claim === "stale" ? otherHash : null);
    await act(async () => { await h.session.project.handleOpenProject(id); });
    expect(h.session.results.historicalRun?.designation).toBe("historical_saved_run");
    return { model, otherHash, proposal };
  }
  /** Save Local Project; where the window asks (no base), Replace. Returns whether it asked. */
  async function saveAnswering() {
    g.menu("file.save-local");
    await g.settle(60);
    const asked = screen.queryByTestId("replace-project-prompt") !== null;
    if (asked) fireEvent.click(screen.getByTestId("replace-project-replace"));
    await busyEnded();
    await g.settle(20);
    return asked;
  }
  const stored = async (id: string) => projectService.openLocalProject(id);

  it("current stored claim, unchanged, a correct store: Saved, the base kept, nothing asked", async () => {
    try {
      const { model } = await openedWithClaim("current", "project:reader-i-current");
      expect(await saveAnswering()).toBe(false);
      ends("verified", SAVED.browser);
      expect(await nextSaveAsks()).toBe(false);
      expect(h.session.model.model!.project.id).toBe(model.project.id);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  it("stale stored claim, unchanged, a correct store: the reply does not verify (its claim is not the hash of what it holds), no base, the next save asks", async () => {
    try {
      await openedWithClaim("stale", "project:reader-i-stale");
      expect(await saveAnswering()).toBe(false);
      ends("unverified", unverified("save", HASHES));
      expect(h.session.project.projectOperation).toBe("save_reply_unverified");
      expect(await nextSaveAsks()).toBe(true);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  it("stale stored claim, the model changed, a correct store: the save sends the hash of what it sends and is saved as any other; the base kept, and the next save does not ask", async () => {
    try {
      const { model, otherHash } = await openedWithClaim("stale", "project:reader-i-stale-changed");
      const claims: Array<string | null> = [];
      const realSave = projectService.saveLocalProject;
      vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => { claims.push(args[7]?.value ?? null); return realSave(...args); });
      await g.applyEdit(70);
      expect(await saveAnswering()).toBe(false);
      ends("verified", SAVED.browser);
      expect(claims[0]).not.toBe(otherHash.value);
      expect(claims[0]).toBe((await stored(model.project.id))?.project_envelope_hash?.value);
      expect(await nextSaveAsks()).toBe(false);
      expect(await saveAnswering()).toBe(false);
      ends("verified", SAVED.browser);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  it("no stored claim, unchanged, a correct store: the open holds no base, so the save asks; after Replace, Saved, a base without a value, and the next save asks again (main's behaviour, unchanged)", async () => {
    try {
      await openedWithClaim("none", "project:reader-i-none");
      expect(await saveAnswering()).toBe(true);
      ends("verified", SAVED.browser);
      expect(await nextSaveAsks()).toBe(true);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  // Reader I's two given cases, by its own inputs (review-644-i/browserHistoricalStaleClaim.test.tsx and
  // browserHistoricalNoClaim.test.tsx), their last expectation reversed: the store answers with another revision's
  // verified reply; it is not this write's own (the hash computed over the reply is not the hash computed over what was
  // sent): the third class, never "Saved", no base, the next save asks, and the other revision stands, read back.
  it("reader I's case 1: stale stored claim, answered with the revision that claim names: not this write's own, no base, the next save asks, that revision stands", async () => {
    try {
      const { model, otherHash, proposal } = await openedWithClaim("stale", "project:pr644-legacy-stale-claim");
      const realSave = projectService.saveLocalProject;
      const sent: Array<{ claim: string | null; base: string | null }> = [];
      vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => {
        sent.push({ claim: args[7]?.value ?? null, base: args[9] ?? null });
        const own = await realSave(...args);
        if (sent.length === 1) return realSave(own.model, own.editor_intents, proposal, own.selected_review_target, own.mechanics_result, own.analysis_run, own.model_hash, otherHash, null, otherHash.value);
        return own;
      });
      expect(await saveAnswering()).toBe(false);
      expect(sent[0].claim).toBe(otherHash.value);
      ends("unverified", notOwn("save"));
      expect(h.session.project.projectOperation).toBe("save_reply_unverified");
      await g.applyEdit(70);
      expect(await nextSaveAsks()).toBe(true);
      const after = await stored(model.project.id);
      expect(after?.project_envelope_hash?.value).toBe(otherHash.value);
      expect(after?.proposal?.proposal_id).toBe(proposal.proposal_id);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  it("reader I's case 2: no stored claim, the Replace answered with another revision's verified reply: not this write's own, no base, the next save asks, that revision stands", async () => {
    try {
      const { model, proposal } = await openedWithClaim("none", "project:pr644-legacy-no-claim");
      const realSave = projectService.saveLocalProject;
      const sent: Array<{ claim: string | null }> = [];
      let otherRev: string | undefined;
      vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => {
        sent.push({ claim: args[7]?.value ?? null });
        const own = await realSave(...args);
        if (sent.length === 2) {
          const otherHash = await computeProjectEnvelopeHash({ model: own.model, editor_intents: own.editor_intents, proposal, selected_review_target: own.selected_review_target, mechanics_result: own.mechanics_result, analysis_run: own.analysis_run, model_hash: own.model_hash });
          const entry = await projectService.findLocalProject(model.project.id);
          const other = await realSave(own.model, own.editor_intents, proposal, own.selected_review_target, own.mechanics_result, own.analysis_run, own.model_hash, otherHash, entry!.revision, null);
          otherRev = other.project_envelope_hash!.value;
          return other;
        }
        return own;
      });
      expect(await saveAnswering()).toBe(true);
      expect(sent[1].claim).toBeNull();
      ends("unverified", notOwn("save"));
      expect(h.session.project.projectOperation).toBe("save_reply_unverified");
      await g.applyEdit(70);
      expect(await nextSaveAsks()).toBe(true);
      const after = await stored(model.project.id);
      expect(after?.project_envelope_hash?.value).toBe(otherRev);
      expect(after?.proposal?.proposal_id).toBe(proposal.proposal_id);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  // Reader K's given case (review-644-k/reviewerKThirdNoClaimWrite.test.tsx), by its own inputs, its last expectation
  // reversed: the same no-claim re-save, the other revision differing in its selected review target.
  it("reader K's case: no stored claim, the Replace answered with another revision differing in its review target: not this write's own, no base, the next save asks, that revision stands", async () => {
    try {
      const { model } = await openedWithClaim("none", "project:reviewer-k-null-claim-run");
      const modelHash = await hashService.computeModelHash(model);
      const run = h.session.results.historicalRun!.rawMechanicsResult as import("../../types").MechanicsResult;
      const otherTarget = { target_type: "result", id: "res:other-revision-target" } as SelectedReviewTarget;
      const otherClaim = await computeProjectEnvelopeHash({ model, editor_intents: [], proposal: null, selected_review_target: otherTarget, mechanics_result: run, analysis_run: null, model_hash: modelHash });
      const realSave = projectService.saveLocalProject;
      const sentClaims: Array<string | null> = [];
      let saves = 0;
      vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => {
        sentClaims.push(args[7]?.value ?? null);
        const actual = await realSave(...args);
        saves += 1;
        if (saves === 1) return realSave(model, [], null, otherTarget, run, null, modelHash, otherClaim, (await projectService.findLocalProject(model.project.id))!.revision, null);
        return actual;
      });
      expect(await saveAnswering()).toBe(true);
      expect(sentClaims.at(-1)).toBeNull();
      ends("unverified", notOwn("save"));
      expect(h.session.project.projectOperation).toBe("save_reply_unverified");
      act(() => { h.session.results.handleSelectResult("res:session-own-target"); });
      expect(await nextSaveAsks()).toBe(true);
      expect((await stored(model.project.id))?.selected_review_target).toEqual(otherTarget);
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);
});

// Reader L's test 6 (review-644-l/questionEPlainNeitherHash.test.tsx), by its own inputs (Agent 0: "a guard with no
// committed test is a line the next edit removes"): the helper's "one of the two hashes computed and not the other: not
// this write's own". A plain native save (save_local_project) whose reply carries a native part: the window computed the
// hash over what it sent, and passes none for the reply's (`saved.native`). Another revision's reply is not taken as own.
describe("one envelope hash computed and not the other is not the write's own (reader L)", () => {
  it("a plain native save whose reply carries a native part and is another revision's: not this write's own, no base, the model still edited, the next save asks", async () => {
    async function anotherRevisionOf(own: LocalProjectEnvelope, targetId: string): Promise<LocalProjectEnvelope> {
      const target: SelectedReviewTarget = { target_type: "model_entity", id: targetId };
      const claim = await hashService.computeProjectEnvelopeHash({ model: own.model, editor_intents: own.editor_intents, proposal: own.proposal,
        selected_review_target: target, mechanics_result: own.mechanics_result, analysis_run: own.analysis_run, model_hash: own.model_hash });
      return { ...structuredClone(own), selected_review_target: target, project_envelope_hash: claim };
    }
    await g.render();
    await g.applyEdit(14);
    g.native(true);
    const stored = new Map<string, { envelope: LocalProjectEnvelope; revision: string }>();
    const sentBases: Array<string | null> = [];
    g.overlayHost(async (command, args, next) => {
      if (command === "find_local_project") {
        const rec = stored.get(String(args.projectId ?? ""));
        return rec ? { project_id: args.projectId, project_name: rec.envelope.summary.project_name, storage_mode: "local_sqlite", created_at_unix: 1, updated_at_unix: 2, revision: rec.revision, saved_state_count: 0 } : null;
      }
      if (command === "save_local_project") {
        const req = args.request as { model: PreviewModel; editor_intents: unknown[]; expected_base?: string | null; confirmed_revision?: string | null };
        sentBases.push(req.expected_base ?? null);
        const existing = stored.get(req.model.project.id);
        if (existing && (req.expected_base ?? null) !== existing.revision && (req.confirmed_revision ?? null) !== existing.revision) {
          throw `PROJECT-ID-EXISTS: already stored`;
        }
        const mHash = (await hashService.computeModelHash(req.model))!;
        const own = await verifiedSaveReply(structuredClone(req.model), structuredClone(req.editor_intents), "Saved current project model snapshot without external file copies.");
        const other = await anotherRevisionOf(own, "node:B");
        stored.set(req.model.project.id, { envelope: other, revision: other.project_envelope_hash!.value });
        // A native part on a plain save_local_project reply.
        return {
          ...other,
          native: {
            summary: other.summary,
            model_hash: other.model_hash,
            stored_model_hash: mHash.value,
            project_envelope_hash: other.project_envelope_hash,
            proposal: other.proposal,
            selected_review_target: other.selected_review_target,
            model_document_version: other.model_document_version
          }
        };
      }
      return next();
    });

    g.menu("file.save-local");
    await busyEnded();
    expect(h.session.project.projectOperation).toBe("save_reply_unverified");
    ends("unverified", notOwn("save"));
    expect(h.session.project.modelEdited).toBe(true);
    // No base was recorded: the next save names none and asks.
    g.menu("file.save-local");
    expect(await screen.findByTestId("replace-project-prompt")).toBeTruthy();
    expect(sentBases[1]).toBeNull();
    fireEvent.click(screen.getByTestId("replace-project-cancel"));
    await busyEnded();
    expect(stored.get(FIXTURE_ID)?.envelope.selected_review_target).toEqual({ target_type: "model_entity", id: "node:B" });
  }, 30_000);
});

describe("Known limit (REQ-006's premise): for a save that keeps a stored proposal the window computes neither envelope hash", () => {
  // REQ-006: where the window computes neither envelope hash (over what was sent, over what the reply returns), the reply
  // is taken as its own when it is verified and confirms the write.
  it("KNOWN LIMIT, not covered: a kept save answered with another revision's verified reply (the same model and records, another review target) is taken as its base", async () => {
    await g.render();
    g.native(true);
    const withBadProposal = await verifiedSaveReply(structuredClone(h.session.model.model!), [], "Opened stored project.");
    (withBadProposal as unknown as Record<string, unknown>).proposal = { broken: true };
    let otherClaim = "";
    const keptBases: Array<string | null> = [];
    g.overlayHost(async (command, args, next) => {
      if (command === "open_local_project") return structuredClone(withBadProposal);
      const request = args.request as Record<string, unknown> | undefined;
      if (command === "save_local_project" && request?.keep_stored_proposal === true) {
        keptBases.push((request.expected_base ?? null) as string | null);
        const target = { target_type: "model_entity", id: "node:B" };
        const claim = (await computeProjectEnvelopeHash({ model: request.model as never, editor_intents: request.editor_intents as never, proposal: null,
          selected_review_target: target as never, mechanics_result: null, analysis_run: null, model_hash: request.model_hash as never }))!;
        otherClaim = claim.value;
        return { ...structuredClone(withBadProposal), model: request.model, editor_intents: request.editor_intents, proposal: null, selected_review_target: target, model_hash: request.model_hash, project_envelope_hash: claim };
      }
      return next();
    });
    g.menu("file.open-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/A review proposal/));
    await act(async () => { await h.session.project.handleSaveProject(); });
    await act(async () => { await h.session.project.handleSaveProject(); });
    expect(keptBases).toHaveLength(2);
    // The second kept save names the other revision's claim as its base: the premise's limit, stated so that nobody reads
    // the suite as covering it.
    expect(keptBases[1]).toBe(otherClaim);
  }, 30_000);
});

describe("A native reply delivered and unreadable is read after dispatch (round four, Agent 0)", () => {
  it("every error the native save readers raise once the host has answered is NativeReplyUnreadableError, and the two save functions read their reply with decodeSave", () => {
    const service = readFileSync(resolve(__dirname, "../../services/nativePersistence.ts"), "utf8");
    const decode = service.slice(service.indexOf("function decodeSave("), service.indexOf("/** Saves or creates the project with the native result"));
    // Every throw in the reader is its `fail`, and `fail` throws the marker.
    expect(decode.match(/\bthrow\b/g)).toHaveLength(1);
    expect(decode).toMatch(/const fail = \(detail: string\): never => \{ throw new NativeReplyUnreadableError\(/);
    for (const fn of ["saveNativeLocalProject", "saveRestoredLocalProject"]) {
      const body = service.slice(service.indexOf(`export async function ${fn}(`), service.indexOf("\n}\n", service.indexOf(`export async function ${fn}(`)));
      expect({ fn, reads: /return decodeSave\(reply,/.test(body), throws: /\bthrow\b/.test(body) }).toEqual({ fn, reads: true, throws: false });
    }
    const session = readFileSync(resolve(__dirname, "../workspace/workspaceSession.ts"), "utf8");
    expect(session).toMatch(/const afterDispatch = \(replied: boolean, error: unknown\) => replied \|\| error instanceof NativeReplyUnreadableError/);
  });
});

describe("Reader H's given cases (H-P2, H-P3), reversed", () => {
  it("H-P2: New Blank with an unverified reply and work entered during the create says the unverified create's words, never \"was created\" or \"is stored locally\"", async () => {
    await g.render();
    g.native(true);
    const hold = g.deferred<void>();
    let asked = { id: "", name: "" };
    g.overlayHost(async (command, args, next) => {
      if (command === "create_local_project" && BLANK.test(String((args.model as PreviewModel)?.project?.id ?? ""))) {
        await hold.promise;
        const model = structuredClone(args.model as PreviewModel);
        asked = { id: model.project.id, name: model.project.name };
        const reply = await verifiedSaveReply(model, [], "Created.");
        return { ...reply, project_envelope_hash: BAD };
      }
      return next();
    });
    g.menu("file.new-blank");
    fireEvent.click(await screen.findByTestId("project-units-create"));
    await g.settle(20);
    g.queueChange(91);
    await act(async () => { hold.resolve(); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(h.session.project.projectOperation).toBe("create_blank_reply_unverified");
    expect(shown()).toBe(`The create's reply could not be verified: ${HASHES}. The store may hold this write, as the new blank project "${asked.name}" (${asked.id}); this window did not open it and kept the working model. To check, look in File > Open Local Project… for "${asked.name}" saved at about <time>. More than one project can match a name and a time.`);
  }, 30_000);

  it("H-P3: Save Model State whose prerequisite save became a copy whose reply could not be verified says the copy was sent, never \"wrote\"", async () => {
    await g.render();
    g.native(true);
    g.collideOnSave();
    let copyId = "";
    g.overlayHost(async (command, args, next) => {
      const id = String((args.request as { model?: PreviewModel } | undefined)?.model?.project?.id ?? "");
      if (command === "save_local_project" && COPY.test(id)) {
        copyId = id;
        const reply = (await next()) as LocalProjectEnvelope;
        return { ...reply, project_envelope_hash: BAD };
      }
      return next();
    });
    let pending: Promise<boolean> = Promise.resolve(false);
    act(() => {
      pending = h.session.project.history.saveState({ kind: "saved_state", labels: { state_name: "Baseline", tags: [], notes: [], assumptions: [] } } as never);
    });
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    const saved = await act(async () => await pending);
    expect(saved).toBe(false);
    expect(h.session.project.history.historyOperation).toBe("save_state_copy_not_adopted");
    expect(shown()).toBe(copyUnverified(copyId));
    expect(h.session.project.history.historyMessage).toBe(`Not saved: the save sent a new project, "${NAME}" (${copyId}), and its reply could not be verified, so this window did not take it up; this window holds no confirmed stored copy of the project, so the model state was not saved.`);
  }, 30_000);
});

describe("Save Model State's and Record Run's sentence for a copy not taken up, from the classification's record (H-F3)", () => {
  const copy = { name: "Invented", id: "project:invented:copy-1", sentAt: 0 };
  it.each([
    { why: "unconfirmed" as const, state: `Not saved: the save sent a new project, "Invented" (project:invented:copy-1), and its reply could not be verified, so this window did not take it up; this window holds no confirmed stored copy of the project, so the model state was not saved.`, run: `Not recorded: the save sent a new project, "Invented" (project:invented:copy-1), and its reply could not be verified, so this window did not take it up; this window holds no confirmed stored copy of the project, so the run was not recorded.` },
    { why: "entered" as const, state: `Not saved: the save wrote a new project, "Invented" (project:invented:copy-1), and this window did not take it up: work was entered while it was written; this window holds no confirmed stored copy of the project, so the model state was not saved.`, run: `Not recorded: the save wrote a new project, "Invented" (project:invented:copy-1), and this window did not take it up: work was entered while it was written; this window holds no confirmed stored copy of the project, so the run was not recorded.` },
    { why: "changed" as const, state: `Not saved: the save wrote a new project, "Invented" (project:invented:copy-1), and this window did not take it up: the working model changed while it was written; this window holds no confirmed stored copy of the project, so the model state was not saved.`, run: `Not recorded: the save wrote a new project, "Invented" (project:invented:copy-1), and this window did not take it up: the working model changed while it was written; this window holds no confirmed stored copy of the project, so the run was not recorded.` }
  ])("$why", ({ why, state, run }) => {
    expect(copyNotTakenUpSentence("state", { ...copy, why })).toBe(state);
    expect(copyNotTakenUpSentence("run", { ...copy, why })).toBe(run);
  });
  // Reader K's note: the hand off's prerequisite save, by the same reasons from the one place. Before, every reason said
  // "Save handoff refused: the save of the local project could not be confirmed, so no basis state and no package were saved."
  it.each([
    { why: "unconfirmed" as const, handoff: `the save sent a new project, "Invented" (project:invented:copy-1), and its reply could not be verified, so this window did not take it up; this window holds no confirmed stored copy of the project, so the handoff's basis state and package were not saved.` },
    { why: "entered" as const, handoff: `the save wrote a new project, "Invented" (project:invented:copy-1), and this window did not take it up: work was entered while it was written; this window holds no confirmed stored copy of the project, so the handoff's basis state and package were not saved.` },
    { why: "changed" as const, handoff: `the save wrote a new project, "Invented" (project:invented:copy-1), and this window did not take it up: the working model changed while it was written; this window holds no confirmed stored copy of the project, so the handoff's basis state and package were not saved.` }
  ])("the hand off, $why", ({ why, handoff }) => {
    expect(copyNotTakenUpSentence("handoff", { ...copy, why })).toBe(handoff);
  });
});

// Reader K's note, in the session: Save handoff's prerequisite save became a copy the window did not take up. Native store
// (Save handoff is the desktop's): said from the landed record, never "could not be confirmed".
describe("Save handoff whose prerequisite save became a copy not taken up (reader K)", () => {
  async function handoffOverStoredId(store: ReturnType<typeof installStore>) {
    await store.foreign();
    g.menu("file.save-handoff");
    const dialog = await screen.findByTestId("handoff-save-dialog");
    fireEvent.click(within(dialog).getByTestId("handoff-save-intent"));
    fireEvent.click(within(dialog).getByTestId("handoff-save-state-confirm"));
    fireEvent.change(within(dialog).getByTestId("handoff-save-state-name"), { target: { value: "Handoff invented" } });
    fireEvent.click(within(dialog).getByTestId("handoff-save-confirm"));
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
  }
  it("work entered while the copy was written: the copy was written and not taken up, and why", async () => {
    const store = await start("native");
    const hold = g.deferred<void>();
    store.fault({ write: "save", id: COPY, hold });
    await handoffOverStoredId(store);
    await waitFor(() => expect(store.copySent()).toMatch(COPY));
    g.native(false);
    g.queueChange(64);
    g.native(true);
    await act(async () => { hold.resolve(); });
    await waitFor(() => expect(h.session.project.projectOperation).toBe("save_handoff_needs_project"));
    expect(g.projectMessage()).toBe(`Save handoff refused: the save wrote a new project, "${NAME}" (${store.copySent()}), and this window did not take it up: work was entered while it was written; this window holds no confirmed stored copy of the project, so the handoff's basis state and package were not saved.`);
  }, 30_000);
  // DEL-07-11 REQ-011 (Agent 0, option (d)): a prerequisite save that ended not confirmed leads the hand off's one
  // statement in its own sentence and kind ("Save not confirmed"), and the hand off's own not-done follows in its existing
  // words (this replaces the earlier expectation of the hand off's refusal alone).
  it("the copy's reply could not be verified: the save's unconfirmed sentence leads, the hand off's not-done follows, in one statement", async () => {
    const store = await start("native");
    store.fault({ write: "save", id: COPY, after: (r) => ({ ...r, project_envelope_hash: BAD }) });
    await handoffOverStoredId(store);
    await waitFor(() => expect(h.session.project.projectOperation).toBe("save_handoff_needs_project"));
    expect(h.session.project.projectStatus.command?.outcome.kind).toBe("unconfirmed");
    expect(shown()).toBe(`A copy was sent to be saved as a new local project, "${NAME}" (${store.copySent()}), but its reply could not be verified, so this session did not switch to it. The store may hold this copy; the working model was kept. To check, look in File > Open Local Project… for "${NAME}" saved at about <time>. More than one project can match a name and a time. Save handoff refused: this window holds no confirmed stored copy of the project, so the handoff's basis state and package were not saved.`);
  }, 30_000);
});


// Commit 10 (the second reader's blocking 2 and 3, reproduced in the mounted shell; the reader's own sequences,
// review-astra/probe-guards.txt): a write whose reply is lost after the store committed is never left unsaid.
describe("the readers' sequences: a lost reply after work entered or the model changed is still said (commit 10)", () => {
  const raw = () => { throw { code: "INVALID_REQUEST", message: "INGRESS-RAW-BODY-REQUIRED: send the arguments as raw UTF-8 JSON bytes." }; };
  it("a guarded copy that committed while work was entered keeps its unconfirmed write, its code and the service's sentence", async () => {
    const store = await start("native");
    g.queueChange(72);
    await store.foreign();
    const hold = g.deferred<void>();
    store.fault({ write: "save", id: COPY, hold, after: raw });
    const id = g.closeRequest("quit");
    fireEvent.click(await screen.findByTestId("unsaved-changes-save"));
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(store.copySent()).toMatch(COPY));
    g.queueChange(93);
    await act(async () => { hold.resolve(); });
    await waitFor(() => expect(g.answer(id)).toBeDefined());
    expect(g.answer(id)?.proceed).toBe(false);
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    const statement = h.session.project.projectStatus.statement!;
    expect(statement.lead).toBe("Save not confirmed");
    expect(statement.said.code).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(statement.said.details.join(" ")).toContain("INGRESS-RAW-BODY-REQUIRED: send the arguments as raw UTF-8 JSON bytes.");
    // R3 (round two's finding 9): the fact that work was entered while the save ran stays readable with it, in the
    // guard's own words (the message, which Details shows word for word).
    expect(statement.message).toContain("; work was entered while the save ran");
    expect(statement.said.details).toContain(statement.message);
  });
  // R4 (Agent 0, decisions 15, finding 8; Astra's prepare.probe): an Undo while the copy's hash is prepared changes the
  // working model; the copy is never sent, and the sentence says only what this command did.
  it("an Undo while the copy is prepared: nothing was written and this command changed nothing", async () => {
    const store = await start("native");
    await store.foreign();
    const held = g.deferred<void>();
    const real = hashService.computeModelHash;
    let hashing = false;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (model) => {
      if (model.project.id.startsWith(`${FIXTURE_ID}:copy-`)) { hashing = true; await held.promise; }
      return real(model);
    });
    const before = h.session.model.model!;
    g.menu("file.save-local");
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(hashing).toBe(true));
    fireEvent.click(screen.getByTestId("workspace-undo"));
    await waitFor(() => expect(h.session.model.model).not.toBe(before));
    await act(async () => { held.resolve(); });
    await busyEnded();
    expect(store.copySent()).toBe("");
    expect(g.projectMessage()).toContain("the working model changed while the copy was being prepared, so nothing was written and this command changed nothing.");
    expect(g.projectMessage()).not.toContain("nothing in this session changed");
  });
  it("New Blank whose reply is lost after the working model changed says so, never staying on \"Creating…\"", async () => {
    const store = await start("native");
    await baseline("native");
    const hold = g.deferred<void>();
    store.fault({ write: "create", id: BLANK, hold, after: raw });
    g.native(false);
    g.queueChange(72);
    g.native(true);
    g.menu("file.new-blank");
    fireEvent.click(await screen.findByTestId("unsaved-changes-discard"));
    fireEvent.click(await screen.findByTestId("project-units-create"));
    await waitFor(() => expect(store.dispatched()).toBeGreaterThan(1));
    g.native(false);
    await act(async () => { await h.session.operations.handleApplyIntent(h.session.operations.editorIntents.at(-1)!); });
    await waitFor(() => expect(h.session.project.modelEdited).toBe(true));
    g.native(true);
    await act(async () => { hold.resolve(); });
    await busyEnded();
    const status = h.session.project.projectStatus;
    expect(status.command?.outcome.kind).toBe("unconfirmed");
    expect(status.statement?.lead).toBe("Creation not confirmed");
    expect(status.statement?.said.code).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
  });
});
