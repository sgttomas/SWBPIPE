import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import * as hashService from "../../services/hashService";
import * as projectService from "../../services/projectService";
import { FIXTURE_ID, OTHER, fixture, guardHarness } from "../../test-support/guardHarness";

// L1, the direct Apply (DEL-07-11 REQ-006, rule 2). An Apply is one more producer of work in hand: from its press
// until the model holds the change or it is refused, no replacing command starts and Quit asks to keep waiting.
// The family: 1. every route to the direct Apply passes handleApplyIntent, which accounts it before its first await;
// 2. an Apply held at its first hash, against every entry; 3. each route a person presses (the review panel's Apply,
// a table cell); C's probe is given, with its control.
const g = guardHarness(invokeMock);
const { h } = g;
const openedDocument = { outcome: "opened", file_name: "invented.json", byte_count: 10, schema_status: "current", document: structuredClone(OTHER), warnings: [] };
const STATE = {
  project_id: FIXTURE_ID, state_id: `state:${"5".repeat(32)}`, state_name: "Basis", state_kind: "as_designed",
  created_at: "2026-10-24T10:00:01.000Z", parent_state_id: null, model_hash: `sha256:${"c".repeat(64)}`, record_hash: "r1",
  labels_updated_at: "2026-10-24T10:00:01.000Z", child_state_ids: [], analysis_status: ["HUMAN_REVIEW_REQUIRED"], notes: [], tags: [], assumptions: []
};
const nodeY = () => h.session.model.model!.nodes.find((node) => node.id === "node:A")!.position.y;

describe("L1, part 1: every route to the direct Apply is accounted in one place", () => {
  const src = resolve(__dirname, "../..");
  const session = readFileSync(resolve(src, "features/workspace/workspaceSession.ts"), "utf8");
  const app = readFileSync(resolve(src, "App.tsx"), "utf8");
  it("handleApplyIntent takes the account before its first await and ends it in its finally", () => {
    const body = session.slice(session.indexOf("async function handleApplyIntent("), session.indexOf("// DEL-16-03, Commit: a person's own edit"));
    const account = body.indexOf("const accounted = handOvers.current.account();");
    const firstModelAwait = body.indexOf("await computeModelHash(model)");
    expect(account).toBeGreaterThan(0);
    expect(account).toBeLessThan(firstModelAwait);
    // The only await before it is the preview route's own registration, which hands over for itself.
    expect(body.slice(0, account).match(/await /g)).toEqual(["await "]);
    expect(body.slice(0, account)).toMatch(/await handleQueueOperationBatch\(/);
    expect(body).toMatch(/finally \{\n\s+accounted\(\);/);
  });
  it("the callers of handleApplyIntent are the four routes listed", () => {
    const calls = (text: string) => [...text.matchAll(/\bhandleApplyIntent\b(?!\()|handleApplyIntent\(/g)].length;
    // App.tsx: the destructuring, the table and tree cells (onApplyCellIntent), the review panel (onApply) and the
    // property inspector (onApplyIntent).
    expect(app).toMatch(/onApplyCellIntent=\{handleApplyIntent\}/);
    expect(app).toMatch(/onApply=\{handleApplyIntent\}/);
    expect(app).toMatch(/onApplyIntent=\{handleApplyIntent\}/);
    expect(calls(app)).toBe(4);
    // The session: its definition and the export (Apply next, which nothing called, is removed: the silent Apply).
    expect(calls(session)).toBe(2);
  });
});

type Entry = { name: string; prepare?: () => Promise<void>; start: () => number | null; went: (id: number | null) => boolean; refused: RegExp; busy?: boolean; reload?: boolean; history?: boolean };
const ENTRIES: Entry[] = [
  { name: "Quit", start: () => g.closeRequest("quit"), went: (id) => g.answer(id!)?.proceed === true, refused: /^Not quit: /, busy: true },
  { name: "window close", start: () => g.closeRequest("window"), went: (id) => g.answer(id!)?.proceed === true, refused: /^Window not closed: /, busy: true },
  { name: "a browser reload", reload: true, start: () => null, went: () => false, refused: /./ },
  { name: "Open Most Recent Local Project", start: () => { g.menu("file.open-local"); return null; }, went: () => h.session.model.model!.project.id === OTHER.project.id, refused: /^Not opened: a change is still being added to the review queue or applied to the working model/ },
  { name: "Open Model Document", prepare: async () => { h.host.document = openedDocument; }, start: () => { g.menu("file.open-model"); return null; }, went: () => h.session.model.model!.project.id === OTHER.project.id, refused: /^Not opened: a change is still being added to the review queue or applied to the working model/ },
  { name: "New Blank Project", start: () => { g.menu("file.new-blank"); return null; }, went: () => screen.queryByTestId("project-units-dialog") !== null, refused: /^Not created: a change is still being added to the review queue or applied to the working model/ },
  { name: "Open State", history: true, prepare: async () => {
    const model = structuredClone(fixture.basis_model);
    model.nodes.find((node) => node.id === "node:A")!.position.y = 9;
    const hash = await hashService.computeModelHash(model);
    const read = { state: { ...STATE, model_hash: hash!.value }, record: {}, model, model_document_version: { status: "current" } };
    h.host.states = [read.state];
    g.overlayHost((command, _args, next) => command === "read_model_state" ? structuredClone(read) : next());
    await act(async () => { await h.session.project.history.refreshStates(); });
  }, start: () => { act(() => { void h.session.project.history.openState(STATE.state_id); }); return null; }, went: () => nodeY() === 9, refused: /^Not opened: a change is still being added to the review queue or applied to the working model/ }
];

describe("L1, part 2: an Apply in flight, against every entry; nothing replaces the model under it, and the change lands", () => {
  it.each(ENTRIES)("$name", async (entry) => {
    projectService.clearBrowserPreviewStore();
    await g.render();
    g.native(true);
    await entry.prepare?.();
    g.native(false);
    g.queueChange(81);
    const intent = h.session.operations.editorIntents.at(-1)!;
    const before = nodeY();
    const pending = g.holdNextHash();
    let applied: Promise<boolean> = Promise.resolve(false);
    act(() => { applied = h.session.operations.handleApplyIntent(intent).then((outcome) => outcome.kind === "applied"); });
    await waitFor(() => expect(pending.requested()).toBe(true));
    expect(h.session.project.handOvers.active()).toBe(true);
    if (entry.reload) {
      const reload = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(reload);
      expect(reload.defaultPrevented).toBe(true);
    } else {
      g.native(true);
      const id = entry.start();
      if (entry.busy) {
        // Quit asks to keep waiting, in the widened words; Keep waiting keeps the window.
        const prompt = await screen.findByTestId("quit-while-busy-prompt");
        expect(prompt.querySelector("h2")?.textContent).toBe("A change is still being added to the review queue or applied to the working model");
        fireEvent.click(screen.getByTestId("quit-while-busy-wait"));
        await waitFor(() => expect(g.answer(id!)?.proceed).toBe(false));
      }
      await g.settle(30);
      expect(entry.went(id)).toBe(false);
      expect(screen.queryByTestId("unsaved-changes-prompt")).toBeNull();
      if (!entry.busy) expect(entry.history ? h.session.project.history.historyMessage : g.projectMessage()).toMatch(entry.refused);
    }
    // The stand-in host serves the operation engine in the browser preview's form only.
    g.native(false);
    await act(async () => { await pending.release(); expect(await applied).toBe(true); });
    expect(nodeY()).not.toBe(before);
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    expect(h.session.project.modelEdited).toBe(true);
    expect(h.session.project.handOvers.active()).toBe(false);
    projectService.clearBrowserPreviewStore();
  }, 30_000);

  it("a refused Apply ends its account too: the next command asks about what is at stake", async () => {
    await g.render();
    g.queueChange(82);
    const intent = h.session.operations.editorIntents.at(-1)!;
    const pending = g.holdNextHash();
    let applied: Promise<boolean> = Promise.resolve(true);
    act(() => { applied = h.session.operations.handleApplyIntent(intent).then((outcome) => outcome.kind === "applied"); });
    await waitFor(() => expect(pending.requested()).toBe(true));
    await act(async () => { pending.fail(); expect(await applied).toBe(false); });
    expect(h.session.project.handOvers.active()).toBe(false);
    g.native(true);
    h.host.document = openedDocument;
    g.menu("file.open-model");
    expect(await screen.findByTestId("unsaved-changes-prompt")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
  }, 30_000);
});

describe("L1, part 3: the routes a person presses", () => {
  it("the review panel's Apply: Open Model Document during it is refused, and the change lands", async () => {
    await g.render();
    g.queueChange(83);
    const intent = h.session.operations.editorIntents.at(-1)!;
    const pending = g.holdNextHash();
    fireEvent.click(await screen.findByTestId(`apply-intent-${intent.queue_id}`));
    await waitFor(() => expect(pending.requested()).toBe(true));
    g.native(true);
    h.host.document = openedDocument;
    g.menu("file.open-model");
    await g.settle(30);
    expect(h.session.model.model!.project.id).toBe(FIXTURE_ID);
    expect(g.projectMessage()).toMatch(/^Not opened: a change is still being added to the review queue or applied to the working model/);
    g.native(false);
    await act(async () => { await pending.release(); });
    await waitFor(() => expect(h.session.project.modelEdited).toBe(true));
  }, 30_000);

  it("C's probe, given: a direct material Apply from the table is not lost to Open Model Document", async () => {
    await g.render();
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 1000, 400));
    const material = h.session.model.model!.materials![0];
    const oldValue = material.elastic_modulus.value;
    const newValue = oldValue + 1_000_000;
    fireEvent.click(screen.getByTestId("layout-mode-grid"));
    fireEvent.click(screen.getByTestId("entity-grid-type-materials"));
    const table = screen.getByTestId("material-engineering-table");
    const cell = await screen.findByTestId("table-cell-" + material.id + "-elastic");
    await waitFor(() => expect(cell.parentElement).toHaveAttribute("aria-readonly", "false"));
    fireEvent.doubleClick(cell);
    fireEvent.change(within(table).getByRole("textbox"), { target: { value: String(newValue) } });
    const pending = g.holdNextHash();
    g.native(true);
    fireEvent.click(within(table).getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(pending.requested()).toBe(true));
    expect(h.session.project.handOvers.active()).toBe(true);
    h.host.document = openedDocument;
    g.menu("file.open-model");
    await g.settle(30);
    // Not replaced, and said; no question over a change on its way.
    expect(h.session.model.model?.project.id).toBe(FIXTURE_ID);
    expect(screen.queryByTestId("unsaved-changes-prompt")).toBeNull();
    expect(g.projectMessage()).toMatch(/^Not opened: a change is still being added to the review queue or applied to the working model/);
    g.native(false);
    await act(async () => { await pending.release(); });
    await waitFor(() => expect(h.session.model.model?.materials?.[0]?.elastic_modulus.value).toBe(newValue));
    expect(h.session.project.modelEdited).toBe(true);
  }, 30_000);

  it("C's control, given: the same material value applies when the model is allowed to stay open", async () => {
    await g.render();
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 1000, 400));
    const material = h.session.model.model!.materials![0];
    const value = material.elastic_modulus.value + 1_000_000;
    fireEvent.click(screen.getByTestId("layout-mode-grid"));
    fireEvent.click(screen.getByTestId("entity-grid-type-materials"));
    const table = screen.getByTestId("material-engineering-table");
    const cell = await screen.findByTestId("table-cell-" + material.id + "-elastic");
    await waitFor(() => expect(cell.parentElement).toHaveAttribute("aria-readonly", "false"));
    fireEvent.doubleClick(cell);
    fireEvent.change(within(table).getByRole("textbox"), { target: { value: String(value) } });
    fireEvent.click(within(table).getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(h.session.model.model?.materials?.[0]?.elastic_modulus.value).toBe(value));
    expect(h.session.project.modelEdited).toBe(true);
  }, 30_000);
});
