import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as hashService from "../../services/hashService";
import * as projectService from "../../services/projectService";
import type { LocalProjectEnvelope, PreviewModel } from "../../types";
import { FIXTURE_ID, guardHarness } from "../../test-support/guardHarness";
import { verifiedSaveReply, type Deferred } from "../../test-support/workLossHost";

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
const unverified = (kind: Write, reason: string) => `The ${kind}'s reply could not be verified: ${reason}. The store may hold this write; the next save asks before anything is replaced.`;
const HASHES = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply's hashes do not match what was written";
const OTHER_MODEL = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned model differs from the requested model; the store never rewrites a model document";
const OTHER_PROJECT = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned project identity does not match the requested project";
const UNREADABLE = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the store returned no readable reply";
const copyUnverified = (id: string) => `A copy was sent to be saved as a new local project, "${NAME}" (${id}), but its reply could not be verified, so this session did not switch to it. The store may hold this copy; the working model was kept.`;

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
  if (kind === "browser") {
    projectService.clearBrowserPreviewStore();
    const realSave = projectService.saveLocalProject;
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
    refused: (reason: string) => `Save failed: ${kind === "native" ? "" : "Error: "}${reason}`,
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
function ends(cls: Class, words: string, continued = false) {
  expect(g.projectMessage()).toBe(words);
  expect({ cls, savedOrCreated: /^(Saved|Created)\b/.test(words) }).toEqual({ cls, savedOrCreated: !continued && cls === "verified" });
  expect({ cls, unverifiedWords: /could not be verified/.test(words) }).toEqual({ cls, unverifiedWords: cls === "unverified" });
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
      ends("not-written", "Not saved as a new project: the copy's model hash could not be computed, so nothing was written and nothing in this session changed. Save again.");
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
      ends("verified", `Saved a copy as a new local project, "${NAME}" (${store.copySent()}), but this session did not switch to it: work was entered while it was written. The working model and that work were kept here; the copy is in File > Open Local Project….`);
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
      ends("verified", `Saved a copy as a new local project, "${NAME}" (${store.copySent()}), but this session did not switch to it: the working model changed while it was written, and the copy holds the model as it was. The working model was kept here; the copy is in File > Open Local Project….`);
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
      ends("verified", `Saved a copy as a new local project, "${NAME}" (${id}), but this session did not switch to it: work was entered while it was written. The working model and that work were kept here; the copy is in File > Open Local Project….`);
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
      ends("unverified", `${NOT}: the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced. Nothing was closed or replaced, and the working model and 1 queued change were kept.`, true);
    }, 30_000);

    it("the copy's reply cannot be read (F6, F-P3): the copy was sent and its reply could not be verified, named by the id it asked for", async () => {
      const store = await start(kind);
      g.queueChange(72);
      await store.foreign();
      store.fault({ write: "save", id: COPY, after: (r) => ({ ...r, model: null }) });
      await saveThenQuit(async () => { fireEvent.click(await screen.findByTestId("replace-project-save-as-new")); });
      ends("unverified", `${NOT}: a copy was sent to be saved as a new local project, "${NAME}" (${store.copySent()}), and its reply could not be verified, so this window did not take it up; the store may hold this copy. Nothing was closed or replaced, and the working model and its unsaved edits, and 1 queued change, were kept.`, true);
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
      ends("verified", "Created blank local model document without fixture entities or external file copies.");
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
      ends("unverified", `The create's reply could not be verified: ${HASHES}. The store may hold this write, as the new blank project "${asked.name}" (${asked.id}); this window did not open it and kept the working model.`);
      // Nothing was recorded from that reply: the window's own base (its verified save) still stands, so its next save
      // goes ahead; the blank's unverified revision was never taken as a base (F1's M1 is unreachable: not opened).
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
    ends("unverified", "Not quit: the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced. Nothing was closed or replaced, and the working model and 1 queued change were kept.", true);
  }, 30_000);
});
