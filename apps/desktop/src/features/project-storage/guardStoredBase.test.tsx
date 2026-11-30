import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import * as hashService from "../../services/hashService";
import * as projectService from "../../services/projectService";
import type { LocalProjectEnvelope, PreviewModel } from "../../types";
import { FIXTURE_ID, guardHarness } from "../../test-support/guardHarness";
import { verifiedSaveReply } from "../../test-support/workLossHost";

// Repair b, the stored base cannot be left stale (DEL-07-11 REQ-006, C3). The base a save in place names is retired
// where its write is dispatched and recorded again only from that write's verified reply. The family:
// 1. a scan: the base is written in four places only (recorded from a verified reply, retired at dispatch, cleared
//    when the session's project changes, bound to a stored state's project), and a write names only the base it
//    retired;
// 2. every way a write in place can end, on the native-shaped host (the next request's base) and on the browser
//    preview's own store (the next save is admitted, or asks in words that claim no other writer).
// The reviewers' cases are given below: C's finding 2 (both stores), D's F1 (P4b), C's finding 4 (a null second
// hash, from both entries), D's F2 (P12: an Apply, Undo or Redo while a copy is written) and D's F3 (P4a: a
// selection while a save or a create fails).
const g = guardHarness(invokeMock);
const { h } = g;
type Reply = Awaited<ReturnType<typeof verifiedSaveReply>>;

describe("the stored base, part 1: where it is written and what a write names", () => {
  const session = readFileSync(resolve(__dirname, "../workspace/workspaceSession.ts"), "utf8");
  it("the base is set in recordStoredBase (a verified reply), retireStoredBase (a dispatched write), the project's change and a state's binding only", () => {
    const writes = [...session.matchAll(/storedBaseRef\.current = ([^;]+);/g)].map((match) => match[1]);
    expect(writes).toEqual([
      "null", // retireStoredBase
      "{ projectId: envelope.summary.project_id, value: envelope.project_envelope_hash?.value ?? null }", // recordStoredBase
      "null", // adoptSavedAsNewModel: the session's project is now the copy
      "null", // a replacing open adopts another project
      "bound ? binding.base : null" // a stored state's binding
    ]);
    // recordStoredBase is called from verified replies only, and from an open's verified read.
    const records = [...session.matchAll(/\n([^\n]*)recordStoredBase\((\w+)\);/g)].map((match) => match[1].trim());
    expect(records.filter((line) => /verifiedResponse/.test(line))).toHaveLength(2);
    // A save names the base it retired, and nothing else; a create names none (it confirms a revision).
    expect(session).toMatch(/const expectedBase = retireStoredBase\(copy \? null : requestModel\.project\.id\);/);
    expect(session).toMatch(/retireStoredBase\(copy \? null : requestModel\.project\.id\);\n\s+const written = await writeWithReplaceConfirmation\("create"/);
    expect(session).not.toMatch(/storedBaseRef\.current\?\.projectId === requestModel\.project\.id \? storedBaseRef\.current\.value/);
  });

  it("Save Handoff takes its operation in the turn its prerequisite save lands: no other operation moves the base before its state", () => {
    const start = session.indexOf("const landed = await saveLocalProjectFirst();");
    const body = session.slice(start, session.indexOf("const libraries = await resolveLibraryDispositions(saveModel);", start));
    const acquire = body.indexOf('const owner = acquireProjectOperation("export");');
    expect(acquire).toBeGreaterThan(0);
    // After the landing's own await, nothing waits before the operation is taken; the hash is computed under it.
    expect(body.slice(body.indexOf("\n"), acquire)).not.toMatch(/await /);
    expect(body.slice(acquire)).toMatch(/if \(saveHash === null\) saveHash = await computeModelHash\(saveModel\);/);
  });
});

type Ending = { name: string; verified: boolean; answer: (request: { model: PreviewModel; editor_intents: unknown[] }, next: () => Promise<Reply>) => Promise<unknown> };
const ENDINGS: Ending[] = [
  { name: "the reply verifies", verified: true, answer: (_request, next) => next() },
  { name: "the store committed and the reply names another model", verified: false, answer: async (request, next) => {
    await next();
    const other = structuredClone(request.model);
    other.project.name += " (another reply)";
    return verifiedSaveReply(other, request.editor_intents, "Returned another model");
  } },
  { name: "the store committed and the reply names another project", verified: false, answer: async (request, next) => {
    const reply = await next();
    return { ...reply, summary: { ...reply.summary, project_id: "project:another" } };
  } },
  { name: "the store committed and the reply's hashes do not verify", verified: false, answer: async (_request, next) => ({ ...(await next()), project_envelope_hash: { value: `sha256:${"0".repeat(64)}` } }) },
  { name: "the store committed and the reply cannot be read (no model)", verified: false, answer: async (_request, next) => ({ ...(await next()), model: null }) },
  { name: "the write failed", verified: false, answer: async () => { throw new Error("STORE-WRITE-FAILED: invented"); } }
];

describe("the stored base, part 2: every ending of a write in place; the next save names a base only after a verified reply", () => {
  it.each(ENDINGS)("native-shaped host: $name", async ({ verified, answer }) => {
    await g.render();
    g.native(true);
    const bases: Array<string | null> = [];
    const replies: Array<string | undefined> = [];
    let writes = 0;
    g.overlayHost(async (command, args, next) => {
      if (command !== "save_local_project") return next();
      bases.push(args.request.expected_base);
      writes += 1;
      const reply = writes === 2 ? await answer(args.request, next as () => Promise<Reply>) : await next();
      replies.push((reply as Reply | undefined)?.project_envelope_hash?.value);
      return reply;
    });
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
    g.menu("file.save-local");
    await waitFor(() => expect(writes).toBe(2));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    g.menu("file.save-local");
    await waitFor(() => expect(bases).toHaveLength(3));
    // The first save had no base; the second named the first's verified revision; the third names the second's
    // verified revision, or none.
    expect(bases[0]).toBeNull();
    expect(bases[1]).toBe(replies[0]);
    expect(bases[2]).toBe(verified ? replies[1] : null);
  }, 30_000);

  it.each(ENDINGS)("browser preview store: $name", async ({ verified, answer }) => {
    projectService.clearBrowserPreviewStore();
    try {
      await g.render();
      const real = projectService.saveLocalProject;
      let writes = 0;
      vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => {
        writes += 1;
        if (writes !== 2) return real(...args);
        const [model, editorIntents] = args as unknown as [PreviewModel, unknown[]];
        return answer({ model, editor_intents: editorIntents }, () => real(...args) as Promise<Reply>) as Promise<LocalProjectEnvelope>;
      });
      g.menu("file.save-local");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
      g.menu("file.save-local");
      await waitFor(() => expect(writes).toBe(2));
      await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
      g.menu("file.save-local");
      if (verified) {
        await waitFor(() => expect(writes).toBe(3));
        await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
        expect(screen.queryByTestId("replace-project-prompt")).toBeNull();
      } else {
        // The store holds a revision this window has not confirmed: the save asks, and claims no other writer.
        expect(await screen.findByTestId("replace-project-detail")).toHaveTextContent(/which is not a revision this window has confirmed\.$/);
        expect(screen.getByTestId("replace-project-detail")).not.toHaveTextContent(/has been saved since/);
        fireEvent.click(screen.getByTestId("replace-project-cancel"));
      }
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);
});

describe("the stored base: the reviewers' given cases", () => {
  it("C's finding 2 (native-shaped): a reply for the wrong model leaves no base on the next write", async () => {
    await g.render();
    g.native(true);
    const bases: Array<string | null> = [];
    let writes = 0;
    g.overlayHost(async (command, args, next) => {
      if (command !== "save_local_project") return next();
      bases.push(args.request.expected_base);
      writes += 1;
      if (writes !== 2) return next();
      await next();
      const wrong = structuredClone(args.request.model);
      wrong.project.name += " (different reply)";
      return verifiedSaveReply(wrong, args.request.editor_intents, "Returned a different model");
    });
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/the returned model differs/));
    g.menu("file.save-local");
    await waitFor(() => expect(bases).toHaveLength(3));
    expect(bases[2]).toBeNull();
  }, 30_000);

  it("C's finding 2 (browser store) and D's F1 (P4b): after a mismatched committed reply the next save asks, in words that claim no other writer", async () => {
    projectService.clearBrowserPreviewStore();
    try {
      await g.render();
      const real = projectService.saveLocalProject;
      let replies = 0;
      vi.spyOn(projectService, "saveLocalProject").mockImplementation(async (...args) => {
        const actual = await real(...args);
        if (++replies !== 2) return actual;
        const wrong = structuredClone(actual.model);
        wrong.project.name += " (invalid reply only)";
        return verifiedSaveReply(wrong, actual.editor_intents, "Not the model that was written");
      });
      g.menu("file.save-local");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
      g.menu("file.save-local");
      await waitFor(() => expect(g.projectMessage()).toMatch(/the returned model differs/));
      g.menu("file.save-local");
      const detail = await screen.findByTestId("replace-project-detail");
      expect(detail).toHaveTextContent(/which is not a revision this window has confirmed\.$/);
      expect(screen.getByTestId("replace-project-prompt")).not.toHaveTextContent(/has changed|saved since/);
      expect(replies).toBe(2);
      fireEvent.click(screen.getByTestId("replace-project-cancel"));
    } finally { projectService.clearBrowserPreviewStore(); }
  }, 30_000);

  it.each(["file.save-local", "file.new-local"] as const)("C's finding 4: %s refuses a copy whose second model hash is null, with nothing written", async (entry) => {
    await g.render();
    g.native(true);
    g.queueChange(21);
    g.collideOnSave();
    g.menu(entry);
    await screen.findByTestId("replace-project-prompt");
    const realHash = hashService.computeModelHash;
    let hashedCopies = 0;
    vi.spyOn(hashService, "computeModelHash").mockImplementation((model) => {
      if (model.project.id.startsWith(FIXTURE_ID + ":copy-") && ++hashedCopies === 2) return Promise.resolve(null);
      return realHash(model);
    });
    const before = h.host.saves.length;
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(hashedCopies).toBe(2);
    // The conflicting write was refused before it wrote; the copy wrote nothing.
    expect(h.host.saves.length).toBe(before);
    expect(h.session.model.model?.project.id).toBe(FIXTURE_ID);
    expect(g.projectMessage()).toBe(`${entry === "file.save-local" ? "Not saved as a new project" : "Not created as a new project"}: the model's hash could not be computed, so nothing was written and nothing in this session changed. Save again.`);
  }, 30_000);

  it.each([
    { name: "an Apply (D's P12)", act: async () => { const intent = h.session.operations.editorIntents[0]!; await act(async () => { await h.session.operations.handleApplyIntent(intent); }); }, says: /work was entered while it was written/ },
    { name: "an Undo", prepare: async () => { await g.applyEdit(221); }, act: async () => { fireEvent.click(screen.getByTestId("workspace-undo")); }, says: /the working model changed while it was written, and the copy holds the model as it was/ }
  ])("D's F2: $name while a copy is written: the copy stands in the store, the window stays on its source, and says so", async ({ prepare, act: during, says }) => {
    await g.render();
    await prepare?.();
    g.queueChange(220);
    g.native(true);
    g.collideOnSave();
    h.host.pendingSave = g.deferred();
    g.menu("file.save-local");
    await screen.findByTestId("replace-project-prompt");
    fireEvent.click(screen.getByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(h.host.saves).toHaveLength(1));
    g.native(false);
    await during();
    g.native(true);
    await act(async () => { h.host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    expect(g.projectMessage()).toMatch(/^Saved a copy as a new local project, ".+" \(project:.+:copy-[^)]+\), but this session did not switch to it: /);
    expect(g.projectMessage()).toMatch(says);
    expect(g.projectMessage()).toMatch(/the copy is in File > Open Local Project…\.$/);
  }, 30_000);

  it.each([
    { entry: "file.save-local", command: "save_local_project", says: /^Save failed: .*disk full/ },
    { entry: "file.new-local", command: "create_local_project", says: /^Create failed: .*disk full/ }
  ])("D's F3 (P4a): a selection while $entry fails does not silence the failure", async ({ entry, command, says }) => {
    await g.render();
    g.native(true);
    const hold = g.deferred<never>();
    g.overlayHost((name, _args, next) => name === command ? hold.promise : next());
    g.menu(entry);
    await waitFor(() => expect(invokeMock.mock.calls.some(([name]) => name === command)).toBe(true));
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { hold.reject(new Error("STORE-WRITE-FAILED: disk full")); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(g.projectMessage()).toMatch(says);
  }, 30_000);
});
