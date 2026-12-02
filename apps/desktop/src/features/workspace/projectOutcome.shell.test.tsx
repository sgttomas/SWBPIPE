// DEL-07-11 REQ-011, AC-010, VER-010: the outcome of a project command, as the rendered shell shows it. The mounted
// application over the run sheet's invented fixture and a native host whose replies the test sets (`guardHarness`).
// What is asserted is what is SHOWN: an element attached, not under [hidden], [inert] or an `.inactive` pane (which
// the shell's stylesheet hides: `modelledVisibility`), with the stylesheet loaded so that jsdom's computed style
// applies its `display` rules (`toBeVisible`). jsdom lays nothing out, so where the band sits in the window is read
// from the document's order and the stylesheet's rules; the launched walkthrough's pictures carry the rest (VER-010).
//
// What this file holds, each from the Model stage (the page a person is on) and from the Libraries page:
// - each kind's status beside the project's name: progress ("Opening …"), done ("Opened", "Saved"), not done ("Not
//   saved"), cancelled ("Not saved: cancelled"), unconfirmed ("Save not confirmed"), and a notice (the withheld run:
//   status "Opened");
// - the band's region: the statement shown for not done and unconfirmed, absent for done, cancelled and progress; the
//   notice in its own region beneath it; neither replaces the other;
// - after a refused save nothing reads "Saved": neither the status nor the backup's "Saved. …" line;
// - a band that arrives while the Replace prompt is open is not shown over it, and is shown when it closes; the
//   store's refusal after Replace is shown in the band;
// - Close, and focus returned to where it was; the next project command closes the band;
// - the Results item's words while the stored run is withheld ("Stored run not opened"), and pressing it says the
//   sentence again as the notice, beside a refusal's statement (the caption through solves, an edit and the replacing save is
//   `withheldRunCaption.session`'s);
// - at a window 1024 wide the band is in the page's flow, between the toolbar and the workspace.
// All data are invented.
import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import * as projectService from "../../services/projectService";
import * as historyService from "../../services/modelStateService";
import * as modelDocumentSave from "../model-file/modelDocumentSave";
import * as storedDocumentExport from "../model-file/storedDocumentExport";
import * as handoffPackageSave from "../handoff/handoffPackageSave";
import type { LocalProjectEnvelope, PreviewModel } from "../../types";
import { FIXTURE_ID, OTHER, guardHarness } from "../../test-support/guardHarness";
import { modelledVisibility } from "../../test-support/modelledVisibility";
import { deferred, storedEnvelope, verifiedSaveReply } from "../../test-support/workLossHost";
import { BACKUP_LINE, PROGRESS_WORDS, withoutContained, copyUnconfirmed, RAIL_WITHHELD_CAPTION, RAIL_WITHHELD_TITLE, afterDone, blankUnconfirmed, checkSentence, writerUnconfirmed, ownRefusal, plain, projectUnconfirmed, saveFailed, withheldRun } from "./outcomeWords";
import * as hashService from "../../services/hashService";
import { describeStoredResultWithheld, storedResultWithheldSizes } from "../../services/previewService";

const g = guardHarness(invokeMock);
const { h } = g;

// The shell's stylesheet, so that a pane it hides is hidden to the computed style too.
const STYLESHEET = readFileSync(resolve(process.cwd(), "src/styles.css"), "utf8");
let sheet: HTMLStyleElement | null = null;
beforeEach(() => {
  sheet = document.createElement("style");
  sheet.textContent = STYLESHEET;
  document.head.appendChild(sheet);
});
afterEach(() => { sheet?.remove(); sheet = null; });

/** Shown: attached, under nothing hidden or inert, in no pane the stylesheet hides, and displayed. */
function expectShown(element: HTMLElement | null): HTMLElement {
  expect(element).not.toBeNull();
  expect(modelledVisibility(element!)).toBe(true);
  expect(element).toBeVisible();
  return element!;
}
const status = () => screen.queryByTestId("toolbar-project-status");
const progressStatus = () => screen.queryByTestId("toolbar-opening-status");
const band = () => screen.queryByTestId("project-outcome-band");
const bandLead = () => screen.queryByTestId("project-outcome-band-lead");
const bandMessage = () => screen.queryByTestId("project-outcome-band-message");
const noticeBand = () => screen.queryByTestId("project-notice-band");
const noticeMessage = () => screen.queryByTestId("project-notice-band-message");
const backupLine = () => screen.queryByTestId("backup-status");
const bandDetails = () => screen.queryByTestId("project-outcome-band-details");
const noticeDetails = () => screen.queryByTestId("project-notice-band-details");
/** DEL-07-11 REQ-011 (Agent 0's form): the statement shows the words module's first line, and keeps the command's own
 * sentence (the project line's, `own`) word for word behind Details; `words`, where given, is the module's sentence the
 * case is about. */
function expectStatement(own: string | RegExp, words?: ReturnType<typeof ownRefusal>) {
  const statement = h.session.project.projectStatus.statement!;
  expect(statement).not.toBeNull();
  if (typeof own === "string") expect(statement.message).toBe(own); else expect(statement.message).toMatch(own);
  expect(expectShown(bandMessage()).textContent).toBe(statement.said.line);
  // Behind Details (closed, so not shown until opened), in the band's statement.
  // Word for word, as the Project page shows it (Agent 0, decisions 15, item 1).
  expect(bandDetails()).toHaveTextContent(statement.message);
  if (words) expect(statement.said).toEqual(words);
}
/** The withheld run's notice (N3, Agent 0), its service's sentence behind Details. */
function expectWithheldNotice() {
  const service = describeStoredResultWithheld(WITHHELD as never);
  expect(expectShown(noticeMessage())).toHaveTextContent(withheldRun("too-large", WITHHELD.code, service, storedResultWithheldSizes(WITHHELD as never)).line);
  expect(noticeDetails()).toHaveTextContent(/so its saved run was not opened/);
}
/** A running command's status (S1 to S4): its short word, its own sentence the title. */
function expectProgress(sentence: string) {
  const shown = expectShown(progressStatus());
  expect(Object.values(PROGRESS_WORDS)).toContain(shown.textContent);
  expect(shown).toHaveAttribute("title", plain(sentence));
}
const RESULTS_REASON = () => document.getElementById("rail-reason-results");

const REFUSAL = "STORED-RUN-NOT-REPLACED: Not saved. Project `project:invented` holds a stored run of this same model, and this save carries no result.";
const WITHHELD = { code: "STORED-RESULT-TOO-LARGE", result_bytes: 70_000_000, analysis_run_bytes: 1_000, limit_bytes: 67_108_864 };

type Page = "model" | "libraries";
const PAGES: ReadonlyArray<[string, Page]> = [["on the Model stage", "model"], ["on the Libraries page", "libraries"]];

async function onPage(page: Page) {
  await g.render();
  if (page === "libraries") {
    fireEvent.click(screen.getByTestId("rail-page-libraries"));
    await waitFor(() => expect(screen.getByTestId("workspace-dock")).toHaveAttribute("data-page", "libraries"));
  }
  // The Project page's strip, which holds the same sentence, is not shown on either page.
  expect(modelledVisibility(screen.getByTestId("local-project-message"))).toBe(false);
}

/** The native host's save: refused by the store with `REFUSAL`, from the next call on. */
function refuseSaves() {
  g.overlayHost((command, _args, next) => {
    if (command === "save_local_project") throw REFUSAL;
    return next();
  });
}

/** The browser store's open of `OTHER`, with its stored run withheld for size. AC-010's "an open that withholds its run",
 * for the oversize run, is held here rather than by a picture (VER-010): a stored run over the 64 MiB limit needs a solve
 * of a model large enough to give one, and the walkthrough's only such fixture (ui-foundation-10000) is never solved. The
 * summary read refused and the restore refused are the launched walkthrough's pictures. */
function openWithheld() {
  const envelope = { ...storedEnvelope(OTHER), stored_result_withheld: WITHHELD } as unknown as LocalProjectEnvelope;
  return vi.spyOn(projectService, "openStoredProject").mockResolvedValue({ envelope, native: null });
}

describe.each(PAGES)("the outcome of a project command, %s (DEL-07-11 REQ-011)", (_where, page) => {
  it("progress and done: an open says it is opening, then \"Opened\"; neither opens the band", async () => {
    await onPage(page);
    const held = deferred<{ envelope: LocalProjectEnvelope; native: null } | null>();
    vi.spyOn(projectService, "openStoredProject").mockReturnValue(held.promise as never);
    act(() => { void h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    await waitFor(() => expect(progressStatus()).not.toBeNull());
    expectProgress(`Opening ${OTHER.project.name}…`);
    expect(band()).toBeNull();
    await act(async () => { held.resolve({ envelope: storedEnvelope(OTHER), native: null }); await held.promise; });
    await waitFor(() => expect(status()).not.toBeNull());
    expect(expectShown(status())).toHaveTextContent(/^Opened$/);
    expect(progressStatus()).toBeNull();
    expect(band()).toBeNull();
  }, 30_000);

  it("not done: a refused save says \"Not saved\" and opens the band; nothing of the earlier save's \"Saved.\" is left", async () => {
    await onPage(page);
    g.native(true);
    g.menu("file.save-local");
    // The earlier save: done, and its backup line is the one statement of it.
    await waitFor(() => expect(backupLine()).not.toBeNull());
    expect(expectShown(backupLine())).toHaveTextContent(BACKUP_LINE.off);
    expect(status()).toBeNull();
    expect(band()).toBeNull();
    refuseSaves();
    g.menu("file.save-local");
    await waitFor(() => expect(status()).not.toBeNull());
    expect(expectShown(status())).toHaveTextContent(/^Not saved$/);
    expect(backupLine()).toBeNull();
    expect(screen.queryByText(/^Saved/)).toBeNull();
    const shown = expectShown(band());
    expect(shown.querySelector("[role=alert]")).not.toBeNull();
    expect(expectShown(bandLead())).toHaveTextContent("Not saved");
    expectStatement(`Save failed: ${REFUSAL}`, saveFailed(REFUSAL, `Save failed: ${REFUSAL}`));
  }, 30_000);

  it("cancelled: Cancel at the Replace prompt says \"Not saved: cancelled\", quietly, without the band", async () => {
    await onPage(page);
    g.native(true);
    g.collideOnSave();
    g.menu("file.save-local");
    fireEvent.click(await screen.findByTestId("replace-project-cancel"));
    await waitFor(() => expect(status()).not.toBeNull());
    expect(expectShown(status())).toHaveTextContent(/^Not saved: cancelled$/);
    expect(status()).not.toHaveAttribute("aria-live", "off");
    expect(band()).toBeNull();
    expect(g.projectMessage()).toMatch(/^Not saved: the stored project/);
  }, 30_000);

  // AC-010's "a save whose reply is not confirmed", held here rather than by a picture (VER-010): it needs a native reply
  // whose hash disagrees with what was written, which the launched application cannot be made to give.
  it("unconfirmed: a save whose reply is not verified says \"Save not confirmed\" and opens the band, with how to see", async () => {
    await onPage(page);
    g.native(true);
    g.overlayHost((command, args, next) => {
      if (command !== "save_local_project") return next();
      const request = args.request as { model: PreviewModel; editor_intents: unknown[] };
      return verifiedSaveReply(request.model, request.editor_intents, "Saved current project model snapshot without external file copies.")
        .then((reply) => ({ ...reply, model_hash: { ...reply.model_hash!, value: `sha256:${"0".repeat(64)}` } }));
    });
    g.menu("file.save-local");
    await waitFor(() => expect(status()).not.toBeNull());
    expect(expectShown(status())).toHaveTextContent(/^Save not confirmed$/);
    expect(expectShown(bandLead())).toHaveTextContent("Save not confirmed");
    expectStatement(/^The save's reply could not be verified.*To see whether it does, open File > Open Local Project… and read when this project was last saved\.$/);
    // B9 (Agent 0): the first line is the unconfirmed write's, whatever its reason.
    const unconfirmedSaid = h.session.project.projectStatus.statement!.said;
    expect(unconfirmedSaid.line).toBe(projectUnconfirmed({ message: h.session.project.projectStatus.statement!.message, code: unconfirmedSaid.code }).line);
  }, 30_000);

  it("a notice: an open that withholds its run is \"Opened\" with the band's notice; the Results item reads \"Stored run not opened\"; a refusal then a press on it shows both", async () => {
    await onPage(page);
    openWithheld();
    await act(async () => { await h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    await waitFor(() => expect(status()).not.toBeNull());
    expect(expectShown(status())).toHaveTextContent(/^Opened$/);
    // A notice, in its own region: no statement, announced as a status, without the alert's first words.
    expect(band()).toBeNull();
    const shown = expectShown(noticeBand());
    expect(shown).toHaveAccessibleName("Notice about the project");
    expect(shown.querySelector("[role=status]")).not.toBeNull();
    expect(shown.querySelector("[role=alert]")).toBeNull();
    expectWithheldNotice();
    // The Results item, wherever the person is.
    const results = expectShown(screen.getByTestId("rail-stage-results"));
    expect(results).toHaveAttribute("aria-disabled", "true");
    // R2 (Agent 0): the title names the stored run in every state the caption shows, at rest and disabled included.
    expect(results).toHaveAttribute("title", RAIL_WITHHELD_TITLE);
    expect(RESULTS_REASON()).toHaveTextContent(/^Stored run not opened$/);
    // Said at rest too, under the label, in the rail's caption (Agent 0).
    const caption = expectShown(screen.queryByTestId("rail-caption-results"));
    expect(caption.textContent).toBe(RAIL_WITHHELD_CAPTION);
    expect(caption).toHaveAttribute("data-caption-kind", "stale");
    // Closed by its own Close, then said again by pressing the item.
    fireEvent.click(screen.getByTestId("project-notice-band-close"));
    expect(noticeBand()).toBeNull();
    fireEvent.click(results);
    expectWithheldNotice();
    expect(expectShown(status())).toHaveTextContent(/^Opened$/);
    // Reader B's finding 6 (Agent 0: neither replaces the other): a refused save's statement, then a press on the item.
    // The save's start clears no notice that is still true; the press does not replace the refusal.
    refuseSaves();
    g.native(true);
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Not saved$/));
    expectWithheldNotice();
    fireEvent.click(screen.getByTestId("rail-stage-results"));
    expect(expectShown(bandLead())).toHaveTextContent("Not saved");
    expectStatement(`Save failed: ${REFUSAL}`, saveFailed(REFUSAL, `Save failed: ${REFUSAL}`));
    expectWithheldNotice();
    expect(expectShown(status())).toHaveTextContent(/^Not saved$/);
    // Each Close closes its own.
    fireEvent.click(screen.getByTestId("project-notice-band-close"));
    expect(noticeBand()).toBeNull();
    expectStatement(`Save failed: ${REFUSAL}`, saveFailed(REFUSAL, `Save failed: ${REFUSAL}`));
    // The caption through solves, an edit and a run that replaces the stored one, which this mounted shell's host cannot
    // run (it has no solver replay), is held in `withheldRunCaption.session.test.tsx`, over the session's rendered rail
    // and band with the native job transport's replay, the operation applier and the store's save.
  }, 30_000);
});

describe("the band (DEL-07-11 REQ-011)", () => {
  it("a band that arrives while the Replace prompt is open is not shown over it, and is shown once it closes; the store's refusal after Replace is shown", async () => {
    await g.render();
    g.native(true);
    const stored = { project_id: FIXTURE_ID, project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "rev:stored", saved_state_count: 0 };
    const gate = deferred<void>();
    let saves = 0;
    g.overlayHost(async (command, _args, next) => {
      if (command === "find_local_project") return stored;
      if (command === "save_local_project") {
        saves += 1;
        if (saves === 1) throw `PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`;
        await gate.promise;
        throw REFUSAL;
      }
      return next();
    });
    g.menu("file.save-local");
    await screen.findByTestId("replace-project-prompt");
    // A quit while the prompt is open is refused, and its band waits for the prompt.
    g.closeRequest("quit");
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Not quit: a dialog is open/));
    expect(band()).toBeNull();
    fireEvent.click(screen.getByTestId("replace-project-replace"));
    await waitFor(() => expect(screen.queryByTestId("replace-project-prompt")).toBeNull());
    expect(expectShown(bandLead())).toHaveTextContent("Not quit");
    expectStatement(/^Not quit: a dialog is open/);
    expect(h.session.project.projectStatus.statement!.said).toEqual(ownRefusal(h.session.project.projectStatus.statement!.message));
    await act(async () => { gate.resolve(); await gate.promise; });
    await waitFor(() => expectStatement(`Save failed: ${REFUSAL}`, saveFailed(REFUSAL, `Save failed: ${REFUSAL}`)));
    expect(expectShown(bandLead())).toHaveTextContent("Not saved");
    expect(expectShown(status())).toHaveTextContent(/^Not saved$/);
  }, 30_000);

  it("Close closes it and returns focus to where it was; in the keyboard's order it follows the toolbar", async () => {
    await g.render();
    g.native(true);
    refuseSaves();
    // Focus is put on a toolbar control BEFORE the band mounts (reader C), then the refused save runs inside act: its
    // band's render and effects are flushed, and the control still has focus, so the band never took it.
    const before = screen.getByTestId("toggle-inspector");
    act(() => before.focus());
    expect(band()).toBeNull();
    await act(async () => { await h.session.project.handleSaveProject(); });
    expectShown(band());
    expect(document.activeElement).toBe(before);
    // In document order (the keyboard's, no positive tabindex) Close comes after every toolbar control and before the
    // workspace; Details (the store's own sentence, Agent 0) comes first, then Close.
    const close = screen.getByTestId("project-outcome-band-close");
    expect(close).toHaveAccessibleName("Close message");
    expect(close.tabIndex).toBe(0);
    expect(before.compareDocumentPosition(close) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const controls = band()!.querySelectorAll("button, summary, [tabindex]");
    expect([...controls].map((control) => control.tagName.toLowerCase())).toEqual(["summary", "button"]);
    expect(controls[1]).toBe(close);
    act(() => close.focus());
    fireEvent.click(close);
    expect(band()).toBeNull();
    expect(document.activeElement).toBe(before);
    // Closed, it stays closed: the status still says the outcome.
    expect(expectShown(status())).toHaveTextContent(/^Not saved$/);
  }, 30_000);

  // AC-010's "each full statement stays until closed or until the next project command": its "never on a timer" half is
  // held here (ten minutes on fake timers), as a ten-minute wait is not a walkthrough step; staying, Close and the next
  // command are the walkthrough's pictures.
  it("the next project command closes it, never a timer", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      await g.render();
      g.native(true);
      refuseSaves();
      g.menu("file.save-local");
      await waitFor(() => expect(band()).not.toBeNull());
      await act(async () => { vi.advanceTimersByTime(10 * 60_000); });
      expectShown(band());
      // The next Save Local Project, held at the store: the band is gone from its start, which says it is in progress.
      const gate = deferred<void>();
      g.overlayHost(async (command, _args, next) => {
        if (command !== "save_local_project") return next();
        await gate.promise;
        throw REFUSAL;
      });
      g.menu("file.save-local");
      await waitFor(() => expect(band()).toBeNull());
      expectProgress(`Saving ${h.session.model.model!.project.name}…`);
      expect(status()).toBeNull();
      // Its own outcome opens the band again.
      await act(async () => { gate.resolve(); await gate.promise; });
      await waitFor(() => expect(band()).not.toBeNull());
    } finally {
      vi.useRealTimers();
    }
  }, 30_000);

  // The close at a command's start is the only means for the commands that publish no progress (Open Model Document,
  // Import MBF, a listing, a quit or a close that does not save first): Open Model Document, held at its chooser before it
  // publishes anything, closes the band by its start alone.
  it("the next project command closes it even when it says nothing yet: Open Model Document held at its chooser", async () => {
    await g.render();
    g.native(true);
    refuseSaves();
    g.menu("file.save-local");
    await waitFor(() => expect(band()).not.toBeNull());
    const seen = h.session.project.projectStatus.seq;
    h.host.pendingDocument = deferred();
    g.menu("file.open-model");
    await waitFor(() => expect(band()).toBeNull());
    // Nothing was published, and only the start closed the band. Agent 0's first rule (round two): the status shows the
    // progress or the outcome of the latest command that began, and of no other, so nothing of the refused save stands
    // beside the name while the chooser is open (this replaces the earlier expectation that "Not saved" stood).
    expect(h.session.project.projectStatus.seq).toBe(seen);
    expect(status()).toBeNull();
    expect(screen.queryByText(/^Not saved$/)).toBeNull();
    await act(async () => { h.host.pendingDocument!.resolve({ outcome: "cancelled" }); });
    await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Not opened: cancelled$/));
  }, 30_000);

  it("at a window 1024 wide it is in the page's flow, under the toolbar and above the workspace, and wraps", async () => {
    await g.render();
    Object.defineProperty(window, "innerWidth", { configurable: true, value: 1024 });
    act(() => { window.dispatchEvent(new Event("resize")); });
    g.native(true);
    refuseSaves();
    g.menu("file.save-local");
    await waitFor(() => expect(band()).not.toBeNull());
    const shown = expectShown(band());
    const toolbar = screen.getByTestId("workspace-toolbar");
    const body = document.querySelector(".shell-body")!;
    // Directly after the toolbar in the shell's column, before the workspace; never inside it (the inspector, the
    // view controls).
    expect(toolbar.nextElementSibling).toBe(shown);
    expect(shown.compareDocumentPosition(body) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(body.contains(shown)).toBe(false);
    expect(toolbar.contains(shown)).toBe(false);
    const style = getComputedStyle(shown);
    // Not taken out of the flow: no rule places it (jsdom computes only declared values; the default is static).
    expect(["", "static", "relative"]).toContain(style.position);
    expect(style.display).toBe("flex");
    expect(style.flexWrap).toBe("wrap");
  }, 30_000);
});

// Agent 0: a save and a creation say they are in progress, in the open's form, and nothing earlier stands beside the
// progress words while they do (no "Opened", no "Saved", no backup line). Their outcome then replaces them.
describe("a command in progress says so, alone (DEL-07-11 REQ-011)", () => {
  /** The status beside the project's name is the progress words and nothing else of an earlier outcome. */
  function expectProgressAlone(words: string) {
    expectProgress(words);
    expect(status()).toBeNull();
    expect(backupLine()).toBeNull();
    expect(band()).toBeNull();
  }

  it("Save Local Project: \"Saving <name>…\" alone while the store writes, after an earlier save's \"Saved. Backups are off.\"; then \"Saved\"", async () => {
    await g.render();
    g.native(true);
    g.menu("file.save-local");
    await waitFor(() => expect(backupLine()).not.toBeNull());
    h.host.pendingSave = deferred();
    g.menu("file.save-local");
    const name = h.session.model.model!.project.name;
    await waitFor(() => expect(progressStatus()).not.toBeNull());
    await waitFor(() => expectProgressAlone(`Saving ${name}…`));
    await act(async () => { h.host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(backupLine()).toHaveTextContent(BACKUP_LINE.off));
    expect(progressStatus()).toBeNull();
  }, 30_000);

  it("Save as New Local Project: \"Saving <name>…\" alone while the store writes", async () => {
    await g.render();
    const held = deferred<LocalProjectEnvelope>();
    const create = vi.spyOn(projectService, "createLocalProject").mockReturnValue(held.promise);
    g.menu("file.new-local");
    await waitFor(() => expect(create).toHaveBeenCalled());
    await waitFor(() => expectProgressAlone(`Saving ${h.session.model.model!.project.name}…`));
    const [model, intents] = create.mock.calls[0] as unknown as [PreviewModel, unknown[]];
    await act(async () => { held.resolve(await verifiedSaveReply(model, intents, "Created local browser-preview project snapshot without external file copies.")); });
    await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Saved$/));
  }, 30_000);

  it("New Blank: \"Creating <name>…\" alone while the store writes; then \"Created\"", async () => {
    await g.render();
    const held = deferred<LocalProjectEnvelope>();
    const create = vi.spyOn(projectService, "createLocalProject").mockReturnValue(held.promise);
    act(() => { void h.session.project.handleCreateBlankProject(); });
    await waitFor(() => expect(create).toHaveBeenCalled());
    const [model] = create.mock.calls[0] as unknown as [PreviewModel];
    await waitFor(() => expectProgressAlone(`Creating ${model.project.name}…`));
    await act(async () => { held.resolve(await verifiedSaveReply(model, [], "Created local SQLite project snapshot without external file copies.")); });
    await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Created$/));
  }, 30_000);

  it("Save Model Document: \"Saving <name>…\" alone while the file is chosen and written", async () => {
    await g.render();
    const held = deferred<Awaited<ReturnType<typeof modelDocumentSave.saveModelDocumentFile>>>();
    const save = vi.spyOn(modelDocumentSave, "saveModelDocumentFile").mockReturnValue(held.promise);
    g.menu("file.save-model-document");
    fireEvent.click(await screen.findByTestId("model-document-save-intent"));
    fireEvent.click(screen.getByTestId("model-document-save-confirm"));
    await waitFor(() => expect(save).toHaveBeenCalled());
    await waitFor(() => expectProgressAlone(`Saving ${h.session.model.model!.project.name}…`));
    await act(async () => { held.resolve({ outcome: "cancelled" }); });
    await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Not saved: cancelled$/));
  }, 30_000);

  it("the recovery export: \"Saving <the stored document>…\" alone while it is written", async () => {
    await g.render();
    g.native(true);
    vi.spyOn(projectService, "openStoredProject").mockRejectedValue(new projectService.StoredProjectUnitsRefusal("Model document refused: MODEL-FILE-SHAPE at project.units.", OTHER.project.id));
    const held = deferred<Awaited<ReturnType<typeof storedDocumentExport.saveStoredModelDocumentFile>>>();
    const save = vi.spyOn(storedDocumentExport, "saveStoredModelDocumentFile").mockReturnValue(held.promise);
    act(() => { void h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    fireEvent.click(await screen.findByTestId("model-document-save-intent"));
    fireEvent.click(screen.getByTestId("model-document-save-confirm"));
    await waitFor(() => expect(save).toHaveBeenCalled());
    await waitFor(() => expectProgressAlone(`Saving ${storedDocumentExport.storedProjectDescription(OTHER.project.id)}…`));
    await act(async () => { held.resolve({ outcome: "cancelled" }); });
    await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Not saved: cancelled$/));
  }, 30_000);

  // Commit 10 (the second reader's blocking 4; Agent 0's words): the recovery export refused INGRESS-RAW-BODY-REQUIRED may
  // have written its file by its first send: "Save not confirmed", never "Not saved".
  it("the recovery export refused INGRESS-RAW-BODY-REQUIRED: \"Save not confirmed\", the native sentence its message", async () => {
    await g.render();
    g.native(true);
    vi.spyOn(projectService, "openStoredProject").mockRejectedValue(new projectService.StoredProjectUnitsRefusal("Model document refused: MODEL-FILE-SHAPE at project.units.", OTHER.project.id));
    vi.spyOn(storedDocumentExport, "saveStoredModelDocumentFile").mockRejectedValue(new Error("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_stored_model_document_file`'s arguments as raw UTF-8 JSON bytes."));
    act(() => { void h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    fireEvent.click(await screen.findByTestId("model-document-save-intent"));
    fireEvent.click(screen.getByTestId("model-document-save-confirm"));
    await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Save not confirmed$/));
    const statement = h.session.project.projectStatus.statement!;
    // The error's own message word for word (R1), and the export's target kept behind Details (R3, finding 4).
    expect(statement.message).toBe("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_stored_model_document_file`'s arguments as raw UTF-8 JSON bytes.");
    expect(statement.said.line).toBe(writerUnconfirmed("stored-document", statement.message).line);
    expect(statement.said.details).toEqual([statement.message, `the stored project \`${OTHER.project.id}\``]);
    expect(screen.getByTestId("project-outcome-band-code").textContent).toBe("INGRESS-RAW-BODY-REQUIRED");
  }, 30_000);

  it("Save Handoff: its save-first in its own words, then \"Saving <name>…\" alone while the package is written", async () => {
    await g.render();
    g.native(true);
    h.host.pendingSave = deferred();
    const held = deferred<Awaited<ReturnType<typeof handoffPackageSave.saveHandoffPackage>>>();
    const pack = vi.spyOn(handoffPackageSave, "saveHandoffPackage").mockReturnValue(held.promise);
    vi.spyOn(historyService, "saveModelState").mockImplementation((async () => ({ outcome: "saved", state: { state_id: "state:invented", state_name: "Invented basis", project_id: h.session.model.model!.project.id } })) as never);
    g.menu("file.save-handoff");
    const dialog = await screen.findByTestId("handoff-save-dialog");
    const stateName = dialog.querySelector<HTMLInputElement>("[data-testid=handoff-save-state-name]");
    if (stateName) {
      fireEvent.change(stateName, { target: { value: "Invented basis" } });
      fireEvent.click(screen.getByTestId("handoff-save-state-confirm"));
    }
    fireEvent.click(screen.getByTestId("handoff-save-intent"));
    fireEvent.click(screen.getByTestId("handoff-save-confirm"));
    await waitFor(() => expect(progressStatus()).not.toBeNull());
    await waitFor(() => expectProgressAlone("A handoff basis state needs its project's stored copy: saving the local project first."));
    await act(async () => { h.host.pendingSave!.resolve(undefined); });
    await waitFor(() => expect(pack).toHaveBeenCalled());
    await waitFor(() => expectProgressAlone(`Saving ${h.session.model.model!.project.name}…`));
    await act(async () => { held.resolve({ outcome: "cancelled" }); });
    await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Not saved: cancelled$/));
  }, 30_000);
});

// The wording piece's fourth defect (Agent 0): a throw after an open or an import was done turned "Opened" into "Not
// opened" (or "Imported" into "Not imported"). The open stays done; what failed afterwards is a notice in Agent 0's
// words, the failure behind Details.
describe("what fails after an open is done is a notice, and the open stays done", () => {
  const editedMark = () => screen.queryByTestId("project-edited");
  /** Every hash of the opened model fails (the open's own, after its done, among them). */
  function failHashesOf(projectId: string) {
    const real = hashService.computeModelHash;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (model) => {
      if (model.project.id === projectId) throw new Error("invented hash failure");
      return real(model);
    });
  }
  it("Open Local Project, the model's hash: \"Opened\" stands; the notice says why the project shows as edited", async () => {
    await g.render();
    vi.spyOn(projectService, "openStoredProject").mockResolvedValue({ envelope: storedEnvelope(OTHER), native: null } as never);
    failHashesOf(OTHER.project.id);
    await act(async () => { await h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    await waitFor(() => expect(noticeBand()).not.toBeNull());
    expect(expectShown(status())).toHaveTextContent(/^Opened$/);
    expect(band()).toBeNull();
    expect(noticeMessage()?.textContent).toBe(afterDone("project-model", "invented hash failure").line);
    expect(noticeDetails()).toHaveTextContent("invented hash failure");
    expect(expectShown(editedMark())).toHaveTextContent("Edited");
    // Agent 0's added sentence names the unsaved-changes prompt's own button: opening the project again asks about
    // the edit the failed hash implies, and its button that opens without saving carries exactly that label.
    const named = /choose "([^"]+)" when asked about unsaved edits\.$/.exec(noticeMessage()?.textContent ?? "");
    expect(named?.[1]).toBe("Open without saving");
    let again: Promise<unknown> = Promise.resolve();
    act(() => { again = h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    expect(await screen.findByTestId("unsaved-changes-discard")).toHaveTextContent(new RegExp(`^${named![1]}$`));
    fireEvent.click(screen.getByTestId("unsaved-changes-cancel"));
    await act(async () => { await again; });
  }, 30_000);

  // Agent 0, decisions 10: a failed open names the command the person chose: "Opening the autosave failed: …" for an
  // autosave, "Import MBF failed: …" for an import (commit 10), in the project line's message.
  it.each([
    ["open_autosave", /^Opening the autosave failed: Error: invented read failure$/],
    ["import_mbf", /^Import MBF failed: Error: invented read failure$/],
    ["open_model", /^Open model document failed: Error: invented read failure$/]
  ] as const)("a failed %s names the command the person chose", async (operation, said) => {
    await g.render();
    const source = { action: "Opening an invented document", read: async () => { throw new Error("invented read failure"); }, opened: () => "", operation, fileName: "invented.mbf" };
    await act(async () => { await h.session.project.handleOpenModelDocument(source as never); });
    // Behind Details the message word for word, as the Project page shows it (Agent 0, decisions 15, item 1, withdrawing
    // commit 12's stripping); the failure's own text, contained in it, is not shown twice (13b).
    const message = h.session.project.projectStatus.message;
    expect(message).toMatch(said);
    expect(h.session.project.projectStatus.statement!.said.details).toEqual([message, "Error: invented read failure"]);
    expect(withoutContained(h.session.project.projectStatus.statement!.said.details)).toEqual([message]);
  }, 30_000);

  // R1 (Agent 0, decisions 15, item 1, withdrawing commit 12's stripping; round two's readers' shell12 probes and
  // finding 10): behind Details the session's message word for word, as the Project page shows it; a refusal's wrapper
  // names the command the person chose (decisions 20: "Import MBF refused (<file>):", "Opening the autosave was refused
  // (<file>):"); nothing names a command not run, and no name is cut, shortened or cleaned.
  it.each([
    ["import_mbf", "Loop): ID-WEST.mbf", "Import MBF refused", "Not imported"],
    ["import_mbf", "Loop\nwest.mbf", "Import MBF refused", "Not imported"],
    ["import_mbf", "Loop `A` 1.mbf", "Import MBF refused", "Not imported"],
    ["open_autosave", "Loop `A`.json", "Opening the autosave was refused", "Not opened"],
    ["open_model", "Loop): ID-WEST.json", "Open model document refused", "Not opened"]
  ] as const)("R1: a %s refusal of %j shows its message word for word, naming the command chosen", async (operation, file, wrapper, lead) => {
    await g.render();
    for (const diagnostics of [
      [{ code: "MBF-IMPORT-REVIEW-STALE", path: "", message: "The review is stale." }],
      [{ code: "MBF-IMPORT-REVIEW-STALE", path: "", message: "The review is stale." }, { code: "MODEL-FILE-SHAPE", path: "/nodes/0", message: "Shape `x` is invalid." }]
    ]) {
      const source = { action: "Reading an invented document", operation, fileName: file, opened: () => "", read: async () => ({ outcome: "refused", file_name: file, diagnostics }) };
      await act(async () => { await h.session.project.handleOpenModelDocument(source as never); });
      const statement = h.session.project.projectStatus.statement!;
      expect(statement.lead).toBe(lead);
      expect(statement.message.startsWith(`${wrapper} (${file}): MBF-IMPORT-REVIEW-STALE: The review is stale.`)).toBe(true);
      expect(statement.said.details[0]).toBe(statement.message);
      for (const paragraph of statement.said.details) {
        expect(paragraph).not.toMatch(/^File: |^Stored project: /);
        if (operation !== "open_model") expect(paragraph).not.toContain("Open model document");
      }
      // Rendered: the band's Details shows the message whole, the name exactly as it is.
      expect([...bandDetails()!.querySelectorAll("p")].map((p) => p.textContent)).toContain(statement.message);
    }
  }, 30_000);

  it("R1: a service's sentence that begins with words like a wrapper (\"Save failed:\") is shown whole behind Details", async () => {
    await g.render();
    const original = "Save failed: the producer could not finish.";
    const real = hashService.computeModelHash;
    vi.spyOn(projectService, "openStoredProject").mockResolvedValue({ envelope: storedEnvelope(OTHER), native: null } as never);
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (model) => {
      if (model.project.id === OTHER.project.id) throw new Error(original);
      return real(model);
    });
    await act(async () => { await h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    await waitFor(() => expect(noticeDetails()).not.toBeNull());
    expect([...noticeDetails()!.querySelectorAll("p")].map((p) => p.textContent).some((text) => text?.includes(original))).toBe(true);
  }, 30_000);

  // Commit 10 (the second reader's blocking 6, its own sequence: review-astra/probe-after.txt; Agent 0: "A notice that says
  // the project shows as edited ends when it no longer does").
  it("the notice that says the project shows as edited ends once a verified save clears the Edited mark", async () => {
    await g.render();
    vi.spyOn(projectService, "openStoredProject").mockResolvedValue({ envelope: storedEnvelope(OTHER), native: null } as never);
    const real = hashService.computeModelHash;
    let failing = true;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (model) => {
      if (failing && model.project.id === OTHER.project.id) throw new Error("invented transient hash fault");
      return real(model);
    });
    await act(async () => { await h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    expect(screen.getByTestId("project-edited")).toBeVisible();
    expect(noticeMessage()).toHaveTextContent("shows the project as edited");
    failing = false;
    g.native(true);
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
    expect(screen.queryByTestId("project-edited")).toBeNull();
    await waitFor(() => expect(noticeMessage()?.textContent ?? "").not.toContain("shows the project as edited"));
    // Ended for good: an edit after it does not bring the notice back.
    expect(h.session.project.projectStatus.notice?.source).not.toBe("after-open-edited");
  }, 30_000);

  // Round two's should-fix (Astra's original-after probe, asserted on every render): the notice's standing is derived in
  // render from the "Edited" mark, so no render shows the mark gone with the notice standing.
  it("no render shows the Edited mark gone while the notice that says the project shows as edited stands", async () => {
    await g.render();
    vi.spyOn(projectService, "openStoredProject").mockResolvedValue({ envelope: storedEnvelope(OTHER), native: null } as never);
    const real = hashService.computeModelHash;
    let failing = true;
    vi.spyOn(hashService, "computeModelHash").mockImplementation(async (model) => {
      if (failing && model.project.id === OTHER.project.id) throw new Error("invented transient hash fault");
      return real(model);
    });
    const inconsistent: string[] = [];
    const look = () => {
      const notice = screen.queryByTestId("project-notice-band-message")?.textContent ?? "";
      if (!screen.queryByTestId("project-edited") && notice.includes("shows the project as edited")) inconsistent.push(notice);
    };
    const observer = new MutationObserver(look);
    observer.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
    try {
      await act(async () => { await h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
      expect(screen.getByTestId("project-edited")).toBeVisible();
      expect(noticeMessage()).toHaveTextContent("shows the project as edited");
      failing = false;
      g.native(true);
      g.menu("file.save-local");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
      look();
      expect(screen.queryByTestId("project-edited")).toBeNull();
      expect(noticeMessage()?.textContent ?? "").not.toContain("shows the project as edited");
    } finally {
      observer.disconnect();
    }
    expect(inconsistent).toEqual([]);
  }, 30_000);

  it("Open Local Project, the stored project's hash: \"Opened\" stands; the notice names that hash", async () => {
    await g.render();
    vi.spyOn(projectService, "openStoredProject").mockResolvedValue({ envelope: storedEnvelope(OTHER), native: null } as never);
    vi.spyOn(hashService, "computeProjectEnvelopeHash").mockRejectedValueOnce(new Error("invented envelope hash failure"));
    await act(async () => { await h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
    await waitFor(() => expect(noticeBand()).not.toBeNull());
    expect(expectShown(status())).toHaveTextContent(/^Opened$/);
    expect(band()).toBeNull();
    expect(noticeMessage()?.textContent).toBe(afterDone("project-stored", "invented envelope hash failure").line);
  }, 30_000);

  it.each([
    ["open_model", "document", /^Opened$/],
    ["open_autosave", "autosave", /^Opened$/],
    ["import_mbf", "import", /^Imported$/]
  ] as const)("a document source (%s), the model's hash: the open stays done; the notice says after what", async (operation, what, word) => {
    await g.render();
    const source = {
      action: "Opening an invented document",
      read: async () => ({ outcome: "opened", file_name: "invented.json", byte_count: 2, schema_status: "current", document: OTHER, warnings: [] }),
      opened: () => "Opened invented.json.",
      operation,
      fileName: "invented.mbf"
    };
    failHashesOf(OTHER.project.id);
    await act(async () => { await h.session.project.handleOpenModelDocument(source as never); });
    await waitFor(() => expect(noticeBand()).not.toBeNull());
    expect(expectShown(status())).toHaveTextContent(word);
    expect(band()).toBeNull();
    expect(noticeMessage()?.textContent).toBe(afterDone(what, "invented hash failure").line);
  }, 30_000);
});

// The wording piece's sixth commit (Agent 0, on the read-only determination): the ingress refuses the transport's
// fallback resend of a save or a create whose first send may already have committed, and after it the window can no
// longer send any raw-body command. It is told as unconfirmed in Agent 0's words, and the session believes the store
// may hold the write: the base the save carried stays retired, so the next save asks before anything is replaced.
describe("a save or a create refused INGRESS-RAW-BODY-REQUIRED is unconfirmed, never \"Not saved\"", () => {
  const RAW = "INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes.";
  /** The ninth commit (Agent 0): in a window that can no longer save, no surface says a sentence of ours about a next
   * save or about checking in this window: not the band, not its Details, not the Project page's line. */
  // (A copy's check, Agent 0's words, follows "Reload the window or restart SWBPIPE.": it is not a check in this window.)
  const OURS_UNTRUE = /next save|To see whether it does|To check, open File|look for it under/;
  const surfaces = () => [screen.getByTestId("project-outcome-band").textContent ?? "", ...[...screen.getByTestId("project-outcome-band").querySelectorAll("details p")].map((p) => p.textContent ?? ""), h.session.project.projectStatus.message ?? ""];
  // R4 (Agent 0, decisions 22, finding 13): one last sentence for the raw save in place, true for a first save (the
  // write named no base) and for a stored project alike; "shows when the project was last saved" is folded into it.
  it("finding 13: the raw save in place says the same, true, last sentence for a first save and for a stored project", async () => {
    await g.render();
    g.native(true);
    const bases: Array<string | null> = [];
    let refuse = true;
    g.overlayHost((command, args, next) => {
      if (command !== "save_local_project") return next();
      bases.push((args.request as { expected_base: string | null }).expected_base);
      if (refuse) throw { code: "INVALID_REQUEST", message: RAW };
      return next();
    });
    const LAST = "Reload the window or restart SWBPIPE, then use File > Open Local Project… to see whether the project is listed and when it was last saved.";
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Save not confirmed$/));
    expect(bases[0]).toBeNull();
    const first = h.session.project.projectStatus.statement!.said;
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    // A verified save, so the project is stored and the session holds its base; then the same refusal.
    refuse = false;
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    refuse = true;
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Save not confirmed$/));
    expect(bases.at(-1)).not.toBeNull();
    const stored = h.session.project.projectStatus.statement!.said;
    for (const said of [first, stored]) {
      expect(said.line.endsWith(LAST)).toBe(true);
      expect(said.details.join(" ")).not.toContain("shows when the project was last saved");
    }
    expect(first.line).toBe(stored.line);
  }, 30_000);

  it("Save Local Project: \"Save not confirmed\", Agent 0's statement, its code; the next save asks", async () => {
    await g.render();
    g.native(true);
    const bases: Array<string | null> = [];
    let writes = 0;
    g.overlayHost((command, args, next) => {
      if (command !== "save_local_project") return next();
      bases.push((args.request as { expected_base: string | null }).expected_base);
      writes += 1;
      if (writes === 2) throw { code: "INVALID_REQUEST", message: RAW };
      return next();
    });
    // A verified save first, so that the session holds a stored base.
    g.menu("file.save-local");
    await waitFor(() => expect(g.projectMessage()).toMatch(/^Saved/));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Save not confirmed$/));
    const statement = h.session.project.projectStatus.statement!;
    expect(statement.said).toEqual(projectUnconfirmed({ message: statement.message, failure: statement.message }));
    expect(expectShown(bandMessage()).textContent).toBe(statement.said.line);
    expect(screen.getByTestId("project-outcome-band-code").textContent).toBe("INGRESS-RAW-BODY-REQUIRED");
    // The message is the native refusal's own sentence, nothing composed around it (it is also the Project page's line).
    expect(statement.message).toMatch(/^(INVALID_REQUEST: )?INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes\.$/);
    for (const text of surfaces()) expect(text).not.toMatch(OURS_UNTRUE);
    // What the session believes: the store may hold the write. The base the refused save carried stays retired, so
    // the next save names none: the store then asks before anything is replaced.
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    g.menu("file.save-local");
    await waitFor(() => expect(bases).toHaveLength(3));
    expect(bases[1]).not.toBeNull();
    expect(bases[2]).toBeNull();
  }, 30_000);

  it("New Blank: \"Creation not confirmed\", Agent 0's statement composed for a new project, its code", async () => {
    await g.render();
    vi.spyOn(projectService, "createLocalProject").mockRejectedValue(new Error("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `create_local_project`'s arguments as raw UTF-8 JSON bytes."));
    await act(async () => { await h.session.project.handleCreateBlankProject(); });
    await waitFor(() => expect(status()).toHaveTextContent(/^Creation not confirmed$/));
    const statement = h.session.project.projectStatus.statement!;
    const asked = (projectService.createLocalProject as unknown as { mock: { calls: [PreviewModel][] } }).mock.calls[0][0];
    expect(statement.said.line).toBe(blankUnconfirmed(asked.project.name, { message: statement.message, failure: statement.message, sentAt: 0 }).line);
    expect(screen.getByTestId("project-outcome-band-code").textContent).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(statement.message).toBe("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `create_local_project`'s arguments as raw UTF-8 JSON bytes.");
    expect(statement.said.details).toContain(asked.project.id);
    for (const text of surfaces()) expect(text).not.toMatch(OURS_UNTRUE);
  }, 30_000);

  // R3 (Agent 0, decisions 15 and 20; round two's findings 3, 4 and 12, Astra's shell.probe sequences): each write is
  // told as itself.
  async function saveHandoff() {
    g.menu("file.save-handoff");
    const dialog = await screen.findByTestId("handoff-save-dialog");
    const stateName = dialog.querySelector<HTMLInputElement>("[data-testid=handoff-save-state-name]");
    if (stateName) {
      fireEvent.change(stateName, { target: { value: "Invented basis" } });
      fireEvent.click(screen.getByTestId("handoff-save-state-confirm"));
    }
    fireEvent.click(screen.getByTestId("handoff-save-intent"));
    fireEvent.click(screen.getByTestId("handoff-save-confirm"));
  }
  it.each([
    ["refused INGRESS-RAW-BODY-REQUIRED", "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_model_state`'s arguments as raw UTF-8 JSON bytes.", "Save not confirmed",
      "the handoff's basis state may or may not have been saved, and its package was not written. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then open the project.", "INGRESS-RAW-BODY-REQUIRED"],
    ["failed otherwise", "MODEL-STATE-WRITE-FAILED: the state could not be written.", "Not saved", "the handoff's basis state was not saved, so its package was not written.", "MODEL-STATE-WRITE-FAILED"]
  ])("Save Handoff, its basis state %s: told as the basis state's, and no package is sent", async (_how, reason, lead, line, code) => {
    await g.render();
    g.native(true);
    const basis = vi.spyOn(historyService, "saveModelState").mockRejectedValue(new Error(reason));
    const pack = vi.spyOn(handoffPackageSave, "saveHandoffPackage");
    await saveHandoff();
    await waitFor(() => expect(h.session.project.projectStatus.statement?.lead).toBe(lead));
    expect(basis).toHaveBeenCalledTimes(1);
    expect(pack).not.toHaveBeenCalled();
    const statement = h.session.project.projectStatus.statement!;
    expect(statement.said.line).toBe(line);
    expect(statement.said.code).toBe(code);
    expect(bandMessage()?.textContent ?? "").not.toContain("handoff package was written");
    expect(statement.said.details.join(" ")).toContain(reason);
    if (lead === "Save not confirmed") expect(statement.said.details).toContain("After you open the project with File > Open Local Project…, its saved states are listed under Model History on the Project page.");
  }, 30_000);

  it("Save Handoff, its package's reply lost after the basis state was saved: the basis state's confirmation stays in the statement", async () => {
    await g.render();
    g.native(true);
    vi.spyOn(historyService, "saveModelState").mockImplementation((async () => ({ outcome: "saved", state: { state_id: "state:invented", state_name: "Invented basis", project_id: h.session.model.model!.project.id } })) as never);
    vi.spyOn(handoffPackageSave, "saveHandoffPackage").mockRejectedValue(new Error("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_handoff_package`'s arguments as raw UTF-8 JSON bytes."));
    await saveHandoff();
    await waitFor(() => expect(h.session.project.projectStatus.statement?.lead).toBe("Save not confirmed"));
    const statement = h.session.project.projectStatus.statement!;
    expect(statement.said.line.startsWith("SWBPIPE could not confirm whether the handoff package was written.")).toBe(true);
    expect(statement.said.details.some((paragraph) => /as the handoff basis; it stays saved\.$/.test(paragraph))).toBe(true);
  }, 30_000);

  // Round three's S2 (Agent 0, decisions 24; Astra's project-receipt probe): a recovery file written whose receipt cannot be
  // read is unconfirmed on the band, never "Not saved".
  it("S2: the stored project's recovery export whose receipt is unreadable is \"Save not confirmed\"", async () => {
    await g.render();
    g.native(true);
    const id = OTHER.project.id;
    vi.spyOn(projectService, "openStoredProject").mockRejectedValue(new projectService.StoredProjectUnitsRefusal("Missing project.units", id));
    let writes = 0;
    g.overlayHost((command, _args, next) => {
      if (command !== "save_stored_model_document_file") return next();
      writes += 1;
      return { outcome: "saved", file_name: "Loop - project.json" };
    });
    act(() => { void h.session.project.handleOpenProject(id, OTHER.project.name); });
    fireEvent.click(await screen.findByTestId("model-document-save-intent"));
    fireEvent.click(screen.getByTestId("model-document-save-confirm"));
    await waitFor(() => expect(h.session.project.projectStatus.statement?.said.code).toBe("MODEL-DOC-SAVE-RECEIPT-INVALID"));
    expect(writes).toBe(1);
    expect(bandLead()).toHaveTextContent(/^Save not confirmed$/);
    // Commit 17 (decision 25, C): the export's own wrapper says "not confirmed", never "refused", on the Project page.
    expect(h.session.project.projectStatus.message).toMatch(/^Save of the stored project `[^`]+` not confirmed: MODEL-DOC-SAVE-RECEIPT-INVALID/);
  }, 30_000);

  // Round three's S4, commit 17 (Agent 0, decision 25, B; the readers' causes: changed, removed, not looked up): the
  // native code is the same for each, so one sentence true of every cause; the native sentence behind Details.
  it.each(["the file changed", "the file removed", "the file could not be looked up"])("S4, %s: an import whose chosen file is not confirmed as reviewed says so, and to choose a file", async () => {
    await g.render();
    const native = "The chosen file or its identity file changed since it was chosen. Choose it again.";
    const source = { action: "Importing a model batch file", operation: "import_mbf", fileName: "units_si.mbf", opened: () => "",
      read: async () => ({ outcome: "refused", file_name: "units_si.mbf", diagnostics: [{ code: "MBF-IMPORT-SOURCE-CHANGED", path: "", message: native }] }) };
    await act(async () => { await h.session.project.handleOpenModelDocument(source as never); });
    const statement = h.session.project.projectStatus.statement!;
    expect(statement.lead).toBe("Not imported");
    expect(statement.said.line).toBe("SWBPIPE could not confirm that the chosen file and its identity file are as they were when reviewed. Use File > Import MBF… to choose a file.");
    expect(statement.said.code).toBe("MBF-IMPORT-SOURCE-CHANGED");
    expect(statement.said.details.join(" ")).toContain(native);
  }, 30_000);

  it("the stored project's recovery export refused INGRESS-RAW-BODY-REQUIRED keeps the project's id behind Details", async () => {
    await g.render();
    g.native(true);
    const id = OTHER.project.id;
    vi.spyOn(projectService, "openStoredProject").mockRejectedValue(new projectService.StoredProjectUnitsRefusal("Missing project.units", id));
    vi.spyOn(storedDocumentExport, "saveStoredModelDocumentFile").mockRejectedValue(new Error("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send save_stored_model_document_file arguments as raw UTF-8 JSON bytes."));
    act(() => { void h.session.project.handleOpenProject(id, OTHER.project.name); });
    fireEvent.click(await screen.findByTestId("model-document-save-intent"));
    fireEvent.click(screen.getByTestId("model-document-save-confirm"));
    await waitFor(() => expect(bandLead()).toHaveTextContent("Save not confirmed"));
    expect(h.session.project.projectStatus.statement!.said.details.join(" ")).toContain(id);
    expect([...bandDetails()!.querySelectorAll("p")].map((p) => p.textContent).join(" ")).toContain(id);
  }, 30_000);

  // R2 (round two, Gemini's nit 2): New Blank takes a suffixed id only on the store's own PROJECT-ID-EXISTS refusal, read
  // where the refusal puts its code; a failure that merely names it is the failure, and nothing is sent again.
  it("New Blank: a failure whose text contains PROJECT-ID-EXISTS elsewhere is not read as that refusal", async () => {
    await g.render();
    const create = vi.spyOn(projectService, "createLocalProject").mockRejectedValue(new Error("STORE-SQL-ERROR: the row for project:PROJECT-ID-EXISTS could not be written"));
    await act(async () => { await h.session.project.handleCreateBlankProject(); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(create).toHaveBeenCalledTimes(1);
    expect(h.session.project.projectStatus.statement!.said.code).toBe("STORE-SQL-ERROR");
    create.mockReset();
    create.mockRejectedValueOnce(new Error("PROJECT-ID-EXISTS: project `p` is already stored.")).mockRejectedValueOnce(new Error("STORE-SQL-ERROR: stop"));
    await act(async () => { await h.session.project.handleCreateBlankProject(); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(create).toHaveBeenCalledTimes(2);
  }, 30_000);

  // R2 / commit 10's rule (round two, Gemini's should-fix 2, its tampered summary.project_id probe): a copy whose reply
  // names another project is unconfirmed with the integrity check's own sentence and code, never with no code.
  it("Save as a new project whose reply names another project: the integrity sentence behind Details, and its code", async () => {
    await g.render();
    g.native(true);
    const stored = { project_id: FIXTURE_ID, project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "rev:stored", saved_state_count: 0 };
    g.overlayHost(async (command, args, next) => {
      if (command === "find_local_project") return args.projectId === FIXTURE_ID ? stored : null;
      const model = command === "save_local_project" ? (args.request as { model: PreviewModel }).model : null;
      if (model?.project.id === FIXTURE_ID) {
        throw `PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`;
      }
      if (model) {
        const reply = await next() as { summary: { project_id: string } };
        return { ...reply, summary: { ...reply.summary, project_id: "project:tampered" } };
      }
      return next();
    });
    g.menu("file.save-local");
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(status()).toHaveTextContent(/^Save not confirmed$/));
    const statement = h.session.project.projectStatus.statement!;
    expect(statement.said.code).toBe("PROJECT-PERSISTENCE-RESPONSE-INTEGRITY");
    expect(statement.said.details).toContain("PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the returned project identity does not match the requested project");
  }, 30_000);

  it("Save as New: \"Save not confirmed\", the native sentence alone as its message, the copy's id behind Details", async () => {
    await g.render();
    g.native(true);
    // The store holds this project under another revision (as `collideOnSave`): the save asks to replace, and Save as
    // New writes a copy (a save of the renamed model), refused INGRESS-RAW-BODY-REQUIRED.
    const NATIVE = "INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes.";
    const stored = { project_id: FIXTURE_ID, project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "rev:stored", saved_state_count: 0 };
    let asked: PreviewModel | null = null;
    g.overlayHost((command, args, next) => {
      if (command === "find_local_project") return args.projectId === FIXTURE_ID ? stored : null;
      const model = command === "save_local_project" ? (args.request as { model: PreviewModel }).model : null;
      if (model?.project.id === FIXTURE_ID) {
        throw `PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`;
      }
      if (model) {
        asked = model;
        throw { code: "INVALID_REQUEST", message: NATIVE };
      }
      return next();
    });
    g.menu("file.save-local");
    const before = Date.now();
    fireEvent.click(await screen.findByTestId("replace-project-save-as-new"));
    await waitFor(() => expect(status()).toHaveTextContent(/^Save not confirmed$/));
    const after = Date.now();
    const statement = h.session.project.projectStatus.statement!;
    const copy = asked as unknown as PreviewModel;
    expect(statement.said.line).toBe(copyUnconfirmed(copy.project.name, { message: statement.message, failure: statement.message, sentAt: 0 }).line);
    expect(statement.message).toMatch(/^(INVALID_REQUEST: )?INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes\.$/);
    expect(statement.said.details).toContain(copy.project.id);
    for (const text of surfaces()) expect(text).not.toMatch(OURS_UNTRUE);
    // Agent 0, decisions 10: the copy's check, behind Details, names the attempt's send time as the listing writes it.
    expect([checkSentence(copy.project.name, before), checkSentence(copy.project.name, after)]).toContain(statement.said.details[0]);
  }, 30_000);
});
