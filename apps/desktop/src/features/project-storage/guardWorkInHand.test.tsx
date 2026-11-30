import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import * as hashService from "../../services/hashService";
import * as projectService from "../../services/projectService";
import { FIXTURE_ID, OTHER, fixture, guardHarness } from "../../test-support/guardHarness";

// Repair a, one predicate of work in hand (DEL-07-11 REQ-006, rule 2). Unsaved edits, the work entered and not in
// the model (queued registrations, the run sheet's work), a change being handed over and a submission waiting at
// the gate are read through `workInHand` in unsavedChangesGuard.ts, and through nothing else, by every entry (a
// replacing command, Quit, window close, a reload) and every adoption (`enteredSince`). The family:
// 1. a scan that fails on a second reader of what `workInHand` reads, and on an entry or adoption that does not read it;
// 2. every kind of work in hand, against every entry: no entry goes ahead over it unasked, and the work is still
//    there afterwards (the reviewers' P9, P9b, P1c, P2 and C's note 9 are given cases below). The run sheet's work
//    is a member of the work not in the model (`unapplied`), and workEnteredGuard's VER-006 family crosses its
//    every kind with these entries; it is not repeated here.
const g = guardHarness(invokeMock);
const { h } = g;
const src = resolve(__dirname, "../..");
const read = (path: string) => readFileSync(join(src, path), "utf8");

function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" || name === "test-support" ? [] : sourceFiles(path);
    return /\.(ts|tsx)$/.test(name) && !/\.test\./.test(name) ? [path.slice(src.length + 1)] : [];
  });
}
/** The body of the named function in `text` (from its declaration to the next declaration at its indent). */
function body(text: string, declaration: RegExp): string {
  const match = declaration.exec(text);
  if (!match) return "";
  const start = match.index;
  const indent = /^\n( *)/.exec(match[0])?.[1] ?? "  ";
  const next = text.slice(start + match[0].length).search(new RegExp(`\\n${indent}(?:async )?function \\w+\\(|\\n${indent}const `));
  return text.slice(start, next < 0 ? undefined : start + match[0].length + next);
}

describe("work in hand, part 1: one reader, read by every entry and adoption", () => {
  const session = read("features/workspace/workspaceSession.ts");
  const guard = read("features/project-storage/unsavedChangesGuard.ts");
  const history = read("features/history/useModelStateHistory.ts");

  it("the hand-over counts are read in one place in the product's source: the guard's two dependencies", () => {
    const readers = sourceFiles(src).flatMap((path) => [...read(path).matchAll(/\.(active|waiting)\(\)/g)].map((match) => {
      const text = read(path);
      return `${path}: ${text.slice(text.lastIndexOf("\n", match.index!) + 1, text.indexOf("\n", match.index!)).trim()}`;
    }));
    expect(readers).toEqual([
      "features/workspace/workspaceSession.ts: handOverInProgress: () => handOvers.current.active(),",
      "features/workspace/workspaceSession.ts: submissionWaiting: () => handOvers.current.waiting() > 0,"
    ]);
  });

  it("the guard reads those dependencies, the model's edits and the work not in the model only in workInHand", () => {
    const inHand = body(guard, /\n {2}function workInHand\(/);
    expect(inHand).toMatch(/edited: depsRef\.current\.modelEditedRef\.current/);
    for (const reader of [/handOverInProgress\?\.\(\)/g, /submissionWaiting\?\.\(\)/g, /modelEditedRef\.current/g, /\bunapplied\(\)/g]) {
      const all = guard.match(reader) ?? [];
      const inside = inHand.match(reader) ?? [];
      expect({ reader: String(reader), outside: all.length - inside.length }).toEqual({ reader: String(reader), outside: 0 });
      expect(inside).toHaveLength(1);
    }
    // The guard's three decisions read it: the synchronous check, the question (a change on its way answers busy at
    // once) and the adoption check.
    for (const fn of ["replacingNeedsConfirmation", "enteredSince", "confirmReplacingEdits"]) {
      expect({ fn, reads: /workInHand\(\)/.test(body(guard, new RegExp(`\\n {2}(?:async )?function ${fn}\\(`))) }).toEqual({ fn, reads: true });
    }
    expect(body(guard, /\n {2}async function confirmReplacingEdits\(/)).toMatch(/if \(onItsWay\(workInHand\(\)\)\) return \{ outcome: "hand-over"/);
  });

  it("every entry reads the predicate before it goes ahead, and every replacing adoption reads enteredSince", () => {
    const entries: Record<string, RegExp> = {
      handleNativeCloseRequest: /\n {2}async function handleNativeCloseRequest\(/,
      requestBlankProject: /\n {2}function requestBlankProject\(/,
      handleOpenProject: /\n {2}async function handleOpenProject\(/,
      handleOpenModelDocument: /\n {2}async function handleOpenModelDocument\(/,
      onBeforeUnload: /\n {4}const onBeforeUnload = /
    };
    for (const [name, declaration] of Object.entries(entries)) {
      const text = name === "onBeforeUnload" ? session.slice(declaration.exec(session)!.index, session.indexOf("window.addEventListener", declaration.exec(session)!.index)) : body(session, declaration);
      expect({ name, found: text.length > 0, reads: /replacingNeedsConfirmation\(\)|confirmReplacingEdits\(|workInHand\(\)|workOnItsWay\(\)/.test(text) }).toEqual({ name, found: true, reads: true });
    }
    // Open State (history) asks through the guard and re-checks at adoption.
    expect(history).toMatch(/depsRef\.current\.confirmReplacingEdits\(/);
    expect(history).toMatch(/depsRef\.current\.enteredSince\?\.\(stake\)/);
    // The replacing adoptions and the copy's adoption (C2): each reads enteredSince.
    const adopters = [...session.matchAll(/enteredSince\((\w+(?:\.\w+)?)\)/g)].map((match) => match[1]).sort();
    expect(adopters).toEqual(["copy.stake", "copy.stake", "decided", "decision.stake", "decision.stake", "decision.stake", "decision.stake", "stake"]);
    // The close handler reads no count of its own: its busy branch and its words read the predicate.
    const close = body(session, entries.handleNativeCloseRequest);
    expect(close).not.toMatch(/handOvers\.current\.(active|waiting)\(/);
    expect(close.match(/workInHand\(\)/g)).toHaveLength(3);
  });
});

// The kinds of work in hand, each made in a running window with native Quit; `release` ends what is temporary.
type Work = { name: string; make: () => Promise<{ release: () => Promise<void>; kept: () => boolean }>; asks: "question" | "busy" | "refused" };
const SINGLE = 71;
const singleQueued = (sequence: number) => h.session.operations.editorIntents.some((intent) => intent.operation_id === g.coordinateIntent(sequence).operation_id);

/** A submission waiting at the gate with nothing else in hand: a question stopped for it (P9b's window), and the
 * gate's deferred release is held, so the waiting submission is read by the next entry. */
async function waitingAtTheGate(sequence: number) {
  await g.applyEdit(sequence - 1);
  g.native(true);
  const held: Array<() => void> = [];
  const realSetTimeout = window.setTimeout.bind(window);
  const spy = vi.spyOn(window, "setTimeout").mockImplementation(((fn: TimerHandler, delay?: number, ...args: unknown[]) => {
    if (delay === 0 && typeof fn === "function" && fn.toString().includes("decidingRef")) {
      held.push(() => (fn as (...rest: unknown[]) => void)(...args));
      return 999_999 as unknown as number;
    }
    return realSetTimeout(fn, delay, ...args);
  }) as typeof window.setTimeout);
  const first = g.closeRequest("quit");
  await screen.findByTestId("unsaved-changes-prompt");
  act(() => { h.session.operations.handleQueueEditorIntent(g.coordinateIntent(sequence)); });
  fireEvent.click(screen.getByTestId("unsaved-changes-save"));
  await waitFor(() => expect(g.answer(first)?.proceed).toBe(false));
  await waitFor(() => expect(h.session.project.modelEdited).toBe(false));
  expect(held.length).toBeGreaterThan(0);
  expect(h.session.project.handOvers.waiting()).toBe(1);
  expect(h.session.operations.editorIntents).toHaveLength(0);
  return async () => { spy.mockRestore(); await act(async () => { held.splice(0).forEach((run) => run()); }); };
}

const WORK: Work[] = [
  { name: "unsaved edits", asks: "question", make: async () => { await g.applyEdit(SINGLE); return { release: async () => {}, kept: () => h.session.project.modelEdited }; } },
  { name: "a queued registration", asks: "question", make: async () => { g.queueChange(SINGLE); return { release: async () => {}, kept: () => singleQueued(SINGLE) }; } },
  { name: "a change being handed over (a batch at its hash)", asks: "busy", make: async () => {
    const hold = g.holdNextHash();
    let queued: Promise<unknown> | null = null;
    act(() => { queued = h.session.operations.handleQueueOperationBatch(g.plainBatch("batch:in-hand", SINGLE)); });
    await waitFor(() => expect(hold.requested()).toBe(true));
    expect(h.session.project.handOvers.active()).toBe(true);
    return { release: async () => { await act(async () => { await hold.release(); await queued; }); }, kept: () => h.session.operations.queuedBatches.some((entry) => entry.batch.batch_id === "batch:in-hand") };
  } },
  { name: "a submission waiting at the gate", asks: "refused", make: async () => {
    const release = await waitingAtTheGate(SINGLE);
    return { release, kept: () => singleQueued(SINGLE) };
  } }
];

let stateRead: unknown = null;
const STATE = {
  project_id: FIXTURE_ID, state_id: `state:${"2".repeat(32)}`, state_name: "Basis", state_kind: "as_designed",
  created_at: "2026-10-24T10:00:01.000Z", parent_state_id: null, model_hash: `sha256:${"c".repeat(64)}`, record_hash: "r1",
  labels_updated_at: "2026-10-24T10:00:01.000Z", child_state_ids: [], analysis_status: ["HUMAN_REVIEW_REQUIRED"], notes: [], tags: [], assumptions: []
};
type Entry = { name: string; prepare?: () => Promise<void>; start: () => Promise<number | null> | number | null; went: (id: number | null) => boolean; refused: RegExp; closes?: boolean; reload?: boolean };
const ENTRIES: Entry[] = [
  { name: "Quit", start: () => g.closeRequest("quit"), went: (id) => g.answer(id!)?.proceed === true, refused: /^Not quit: /, closes: true },
  { name: "window close", start: () => g.closeRequest("window"), went: (id) => g.answer(id!)?.proceed === true, refused: /^Window not closed: /, closes: true },
  { name: "a browser reload", reload: true, start: () => null, went: () => false, refused: /./ },
  { name: "Open Most Recent Local Project", start: () => { g.menu("file.open-local"); return null; }, went: () => h.session.model.model!.project.id === OTHER.project.id, refused: /^Not opened: / },
  { name: "Open Model Document", prepare: async () => { h.host.document = { outcome: "opened", file_name: "invented-other.json", byte_count: 10, schema_status: "current", document: structuredClone(OTHER), warnings: [] }; },
    start: () => { g.menu("file.open-model"); return null; }, went: () => h.session.model.model!.project.id === OTHER.project.id, refused: /^Not opened: / },
  { name: "New Blank Project", start: () => { g.menu("file.new-blank"); return null; }, went: () => screen.queryByTestId("project-units-dialog") !== null, refused: /^Not created: / },
  { name: "Open State", prepare: async () => {
    const model = structuredClone(fixture.basis_model);
    model.nodes.find((node) => node.id === "node:A")!.position.y = 9;
    const hash = await hashService.computeModelHash(model);
    stateRead = { state: { ...STATE, model_hash: hash!.value }, record: {}, model, model_document_version: { status: "current" } };
    h.host.states = [(stateRead as { state: unknown }).state];
    g.overlayHost((command, _args, next) => command === "read_model_state" ? structuredClone(stateRead) : next());
    await act(async () => { await h.session.project.history.refreshStates(); });
  }, start: () => { act(() => { void h.session.project.history.openState(STATE.state_id); }); return null; },
    went: () => h.session.model.model!.nodes.find((node) => node.id === "node:A")!.position.y === 9, refused: /./ }
];

describe("work in hand, part 2: every kind of work in hand × every entry; nothing goes ahead over it unasked, and it is kept", () => {
  const cases = WORK.flatMap((work) => ENTRIES.map((entry) => ({ work, entry, label: `${work.name} × ${entry.name}` })));
  it.each(cases)("$label", async ({ work, entry }) => {
    projectService.clearBrowserPreviewStore();
    await g.render();
    g.native(true);
    await entry.prepare?.();
    g.native(false);
    const { release, kept } = await work.make();
    g.native(true);
    if (entry.reload) {
      g.native(false);
      const reload = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(reload);
      g.native(true);
      expect(reload.defaultPrevented).toBe(true);
    } else {
      const id = await entry.start();
      if (work.asks === "question") {
        // The entry asks about what is at stake; Cancel keeps it.
        fireEvent.click(await screen.findByTestId("unsaved-changes-cancel"));
      } else if (work.asks === "busy" && entry.closes) {
        // Quit while a change is handed over offers Keep waiting; Escape keeps waiting.
        await screen.findByTestId("quit-while-busy-prompt");
        fireEvent.keyDown(window, { key: "Escape" });
      }
      if (id !== null) await waitFor(() => expect(g.answer(id)).toBeDefined());
      await g.settle(40);
      expect(entry.went(id)).toBe(false);
      if (work.asks !== "question") {
        // Refused at once, with no unsaved-changes question (a question would keep closed the gate the change waits at).
        expect(screen.queryByTestId("unsaved-changes-prompt")).toBeNull();
        if (entry.name !== "Open State") expect(g.projectMessage()).toMatch(entry.refused);
      }
    }
    await release();
    await waitFor(() => expect(kept()).toBe(true));
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    projectService.clearBrowserPreviewStore();
  }, 30_000);
});

describe("work in hand: the reviewers' given cases", () => {
  it("D's P9b: a second Quit before the gate's deferred release, with a submission waiting and nothing else in hand, does not quit", async () => {
    await g.render();
    const release = await waitingAtTheGate(302);
    const second = g.closeRequest("quit");
    await waitFor(() => expect(g.answer(second)).toBeDefined());
    expect(g.answer(second)!.proceed).toBe(false);
    expect(g.projectMessage()).toMatch(/^Not quit: a change is still being added to the review queue/);
    await release();
    await waitFor(() => expect(singleQueued(302)).toBe(true));
  }, 30_000);

  it("D's P9: a second Quit dispatched as the first is answered, before the gate's release, does not quit", async () => {
    await g.render();
    await g.applyEdit(201);
    g.native(true);
    const first = g.closeRequest("quit");
    await screen.findByTestId("unsaved-changes-prompt");
    act(() => { h.session.operations.handleQueueEditorIntent(g.coordinateIntent(202)); });
    let second = 0;
    const base = invokeMock.getMockImplementation()!;
    invokeMock.mockImplementation((command: string, args: Record<string, unknown> = {}) => {
      const reply = base(command, args);
      if (command === "resolve_close_request" && args.requestId === first && second === 0) {
        second = 5999;
        window.dispatchEvent(new CustomEvent("openpipestress-native-close-request", { detail: { requestId: second, attempt: 1, kind: "quit" } }));
      }
      return reply;
    });
    fireEvent.click(screen.getByTestId("unsaved-changes-save"));
    await waitFor(() => expect(g.answer(first)).toBeDefined());
    await waitFor(() => expect(g.answer(second)).toBeDefined());
    expect(g.answer(first)!.proceed).toBe(false);
    expect(g.answer(second)!.proceed).toBe(false);
    await waitFor(() => expect(singleQueued(202)).toBe(true));
  }, 30_000);

  it("D's P1c: Quit in the same turn as the units dialog's Cancel, with a submission waiting, does not quit", async () => {
    await g.render();
    g.native(true);
    g.menu("file.new-blank");
    await screen.findByTestId("project-units-dialog");
    act(() => { h.session.operations.handleQueueEditorIntent(g.coordinateIntent(203)); });
    expect(h.session.project.handOvers.waiting()).toBe(1);
    screen.getByTestId("project-units-cancel").dispatchEvent(new MouseEvent("click", { bubbles: true }));
    window.dispatchEvent(new CustomEvent("openpipestress-native-close-request", { detail: { requestId: 5998, attempt: 1, kind: "quit" } }));
    await waitFor(() => expect(g.answer(5998)).toBeDefined());
    expect(g.answer(5998)!.proceed).toBe(false);
    await waitFor(() => expect(singleQueued(203)).toBe(true));
  }, 30_000);

  it.each(["D's P2", "C's note 9"])("%s: a browser reload with a submission waiting behind New Blank's units dialog asks, on a clean model and an empty page store", async () => {
    projectService.clearBrowserPreviewStore();
    await g.render();
    g.native(false);
    g.menu("file.new-blank");
    await screen.findByTestId("project-units-dialog");
    act(() => { h.session.operations.handleQueueEditorIntent(g.coordinateIntent(103)); });
    expect(h.session.project.handOvers.waiting()).toBe(1);
    expect(h.session.project.handOvers.active()).toBe(false);
    const reload = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(reload);
    expect(reload.defaultPrevented).toBe(true);
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(singleQueued(103)).toBe(true));
  }, 30_000);

  it("C's C2 observation: an Open whose read never replies keeps a submission waiting; the quit question says so, and Quit without saving is the way out", async () => {
    await g.render();
    g.native(true);
    h.host.pendingOpen = g.deferred();
    g.menu("file.open-local");
    await waitFor(() => expect(invokeMock.mock.calls.some(([command]) => command === "open_local_project")).toBe(true));
    g.queueChange(42);
    expect(h.session.project.handOvers.waiting()).toBe(1);
    const id = g.closeRequest("window");
    const prompt = await screen.findByTestId("quit-while-busy-prompt");
    expect(prompt).toHaveTextContent("The open has not finished. A change submitted while it runs is waiting to be added to the review queue; if you close the window now, it is not added.");
    fireEvent.click(screen.getByTestId("quit-while-busy-quit"));
    await waitFor(() => expect(g.answer(id)?.proceed).toBe(true));
  }, 30_000);
});
