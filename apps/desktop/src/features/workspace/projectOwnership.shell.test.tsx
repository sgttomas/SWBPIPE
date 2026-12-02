// DEL-07-11 REQ-011 (Agent 0): an outcome is published as the status only by the command that still owns it; a superseded
// one's sentence goes where the session attributes it (a notice), or nowhere where that is the rule. The ownership list
// of the repair, as a table: each row is a publication that can arrive after a newer command, or a refusal that meets a
// running one, with what owns the status then and where the sentence goes. Mounted application, invented data, the shell's
// stylesheet loaded so that what is asserted is what is SHOWN (as `projectOutcome.shell.test.tsx`).
//
// Rows held elsewhere, by the harness each needs:
// - an MBF export closed after it committed, finishing after a new project session: a notice; the new project's status
//   stands ("Opened"): `App.mbfExportDialog.test.tsx`;
// - a quit refused while a save's own Replace prompt is open, then the save refused: under the save's ownership, and the
//   save's later refusal is the next statement: `projectOutcome.shell.test.tsx`, "the band" (its done or its cancel leave
//   the quit's statement standing: the rows below);
// - Issue 519's late write, added to a newer line: the Issue 519 tests (`guardC2Ownership.test.tsx` and its family);
// - a withheld run's notice and a refusal's statement, neither replacing the other: `projectOutcome.shell.test.tsx`.
import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import type { PreviewModel } from "../../types";
import reviewCases from "../../../../../fixtures/caepipe_mbf/invented/desktop_export/review_cases.json";
import { RETIREMENT_ID, retireMbfExportSession, type MbfCancelReceipt, type MbfRetirementId } from "../caepipe-mbf/mbfExportCancel";
import type { MbfReviewPayload } from "../caepipe-mbf/mbfExport";
import { FIXTURE_ID, OTHER, guardHarness } from "../../test-support/guardHarness";
import { verifiedSaveReply } from "../../test-support/workLossHost";
import { modelledVisibility } from "../../test-support/modelledVisibility";
import { BACKUP_LINE, STILL_OPEN_WAITING, backupNotice, handoffAfterKept, keptStored, ownRefusal, plain, saveFailed, unwrapped, type Said } from "./outcomeWords";

const g = guardHarness(invokeMock);
const { h } = g;

const STYLESHEET = readFileSync(resolve(process.cwd(), "src/styles.css"), "utf8");
let sheet: HTMLStyleElement | null = null;
beforeEach(() => {
  sheet = document.createElement("style");
  sheet.textContent = STYLESHEET;
  document.head.appendChild(sheet);
});
afterEach(() => { sheet?.remove(); sheet = null; });

function expectShown(element: HTMLElement | null): HTMLElement {
  expect(element).not.toBeNull();
  expect(modelledVisibility(element!)).toBe(true);
  expect(element).toBeVisible();
  return element!;
}
const status = () => screen.queryByTestId("toolbar-project-status");
const progressStatus = () => screen.queryByTestId("toolbar-opening-status");
const bandLead = () => screen.queryByTestId("project-outcome-band-lead");
const bandMessage = () => screen.queryByTestId("project-outcome-band-message");
const noticeMessage = () => screen.queryByTestId("project-notice-band-message");
const bandDetails = () => screen.queryByTestId("project-outcome-band-details");
const noticeDetails = () => screen.queryByTestId("project-notice-band-details");
/** A notice's first line as the band shows it: the words module's line, then its code (Agent 0's form). */
const noticeText = (said: Said) => (said.code ? `${said.line} ${said.code}` : said.line);
/** N12 (Agent 0): a backup refused for the folder, told as a notice; its diagnostics behind Details. */
const backupRefused = (name: string) => noticeText(backupNotice("not-written", name, "BACKUP-FOLDER-UNAVAILABLE", []));
const backupRefusedAnyName = () => new RegExp(`^${backupRefused("\u0000").replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace("\u0000", '[^"]+')}$`);
/** The statement: the words module's first line, the command's own sentence (`own`) word for word behind Details. */
function expectStatement(own: string | RegExp, words?: Said) {
  const statement = h.session.project.projectStatus.statement!;
  expect(statement).not.toBeNull();
  if (typeof own === "string") expect(statement.message).toBe(own); else expect(statement.message).toMatch(own);
  expect(expectShown(bandMessage()).textContent).toBe(statement.said.line);
  expect(bandDetails()).toHaveTextContent(plain(unwrapped(statement.message).text)); // without our wrapper (commit 12)
  expect(statement.said).toEqual(words ?? ownRefusal(statement.message));
}

const STORED = { project_id: FIXTURE_ID, project_name: "Stored invented", storage_mode: "local_sqlite", created_at_unix: 1760000000, updated_at_unix: 1760086400, revision: "rev:stored", saved_state_count: 0 };
const REFUSAL = "STORED-RUN-NOT-REPLACED: Not saved. Project `project:invented` holds a stored run of this same model, and this save carries no result.";

/** Each row: a publication, what owns the status when it is made, and where its sentence goes. */
const ROWS: ReadonlyArray<{ row: string; owner: string; goes: string; run: () => Promise<void> }> = [
  {
    row: "Keep waiting at a quit while Open Local Project runs",
    owner: "the open (no fresh request while a project operation runs: one rule for every quit or close)",
    goes: "the status, until the open's outcome replaces it; the open is adopted",
    run: async () => {
      g.native(true);
      h.host.pendingOpen = g.deferred();
      act(() => { void h.session.project.handleOpenProject(OTHER.project.id, OTHER.project.name); });
      await waitFor(() => expect(progressStatus()).not.toBeNull());
      g.closeRequest("quit");
      fireEvent.click(await screen.findByTestId("quit-while-busy-wait"));
      await waitFor(() => expect(status()).toHaveTextContent(STILL_OPEN_WAITING));
      await act(async () => { h.host.pendingOpen!.resolve(g.storedEnvelope(structuredClone(OTHER))); });
      await waitFor(() => expect(h.session.model.model?.project.id).toBe(OTHER.project.id));
      await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Opened$/));
    }
  },
  {
    row: "a quit refused while the Save Model Document prompt is open",
    owner: "the Save Model Document command (its prompt's opening began it; the quit begins nothing while it is in progress)",
    goes: "the statement, held while the prompt is open; the prompt's Cancel does not remove it",
    run: async () => {
      g.native(true);
      g.menu("file.save-model-document");
      await screen.findByTestId("model-document-save-dialog");
      g.closeRequest("quit");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Not quit: a dialog is open/));
      expect(bandMessage()).toBeNull();
      fireEvent.click(screen.getByTestId("model-document-save-cancel"));
      await waitFor(() => expect(screen.queryByTestId("model-document-save-dialog")).toBeNull());
      // The Cancel is the status's last command; the refusal published while the prompt was open is shown now.
      expect(expectShown(status())).toHaveTextContent(/^Not saved: cancelled$/);
      expect(expectShown(bandLead())).toHaveTextContent("Not quit");
      expectStatement(/^Not quit: a dialog is open/);
    }
  },
  {
    // Round two, reader D 3: the prompt's confirmation never removes the refusal it held (acquiring the operation after
    // the prompt begins nothing and clears nothing).
    row: "a quit refused under the Save Model Document prompt, then the prompt confirmed",
    owner: "the Save Model Document command",
    goes: "the statement, shown when the prompt closes and standing through the save's progress and its outcome",
    run: async () => {
      g.native(true);
      const held = g.deferred<unknown>();
      g.overlayHost((command, _args, next) => (command === "save_model_document_file" ? held.promise : next()));
      g.menu("file.save-model-document");
      const dialog = await screen.findByTestId("model-document-save-dialog");
      g.closeRequest("quit");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Not quit: a dialog is open/));
      fireEvent.click(within(dialog).getByTestId("model-document-save-intent"));
      fireEvent.click(within(dialog).getByTestId("model-document-save-confirm"));
      await waitFor(() => expect(screen.queryByTestId("model-document-save-dialog")).toBeNull());
      await waitFor(() => expect(progressStatus()).not.toBeNull());
      expect(expectShown(bandLead())).toHaveTextContent("Not quit");
      expectStatement(/^Not quit: a dialog is open/);
      await act(async () => { held.resolve({ outcome: "cancelled" }); });
      await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Not saved: cancelled$/));
      expectStatement(/^Not quit: a dialog is open/);
    }
  },
  {
    // Round two, reader C 4: a Quit refusal held under a save's Replace prompt stays through the save's done (or its
    // cancel), until its Close or the next begin; the save's outcome goes to the status beside the name.
    row: "a quit refused under a save's Replace prompt, then Replace and the save done",
    owner: "the save (its operation runs)",
    goes: "the statement, standing through the save's done; the status says \"Saved. …\"",
    run: async () => {
      g.native(true);
      let saves = 0;
      g.overlayHost((command, args, next) => {
        if (command === "find_local_project") return args.projectId === FIXTURE_ID ? STORED : null;
        if (command === "save_local_project" && ++saves === 1) throw `PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`;
        return next();
      });
      g.menu("file.save-local");
      await screen.findByTestId("replace-project-prompt");
      g.closeRequest("quit");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Not quit: a dialog is open/));
      fireEvent.click(screen.getByTestId("replace-project-replace"));
      // The save's done, said with its backup line (one statement with it).
      await waitFor(() => expect(screen.queryByTestId("backup-status")).not.toBeNull());
      expect(expectShown(screen.getByTestId("backup-status"))).toHaveTextContent(/^Saved\. /);
      expect(expectShown(bandLead())).toHaveTextContent("Not quit");
      expectStatement(/^Not quit: a dialog is open/);
    }
  },
  {
    row: "a quit refused under a save's Replace prompt, then the prompt's Cancel",
    owner: "the save (its operation runs)",
    goes: "the statement, standing through the save's cancel; the status says \"Not saved: cancelled\"",
    run: async () => {
      g.native(true);
      g.collideOnSave();
      g.menu("file.save-local");
      await screen.findByTestId("replace-project-prompt");
      g.closeRequest("quit");
      await waitFor(() => expect(g.projectMessage()).toMatch(/^Not quit: a dialog is open/));
      fireEvent.click(screen.getByTestId("replace-project-cancel"));
      await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Not saved: cancelled$/));
      expectStatement(/^Not quit: a dialog is open/);
    }
  },
  {
    row: "a quit-while-busy question the window dismissed (the save's own Replace prompt took the window)",
    owner: "the save",
    goes: "nowhere: the person chose nothing; the Replace prompt's outcome is what is said",
    run: async () => {
      g.native(true);
      const gate = g.deferred<void>();
      g.overlayHost(async (command, args, next) => {
        if (command === "find_local_project") return args.projectId === FIXTURE_ID ? STORED : null;
        if (command === "save_local_project" && (args.request as { model: PreviewModel }).model.project.id === FIXTURE_ID) {
          await gate.promise;
          throw `PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`;
        }
        return next();
      });
      g.menu("file.save-local");
      await waitFor(() => expect(progressStatus()).not.toBeNull());
      g.closeRequest("quit");
      await screen.findByTestId("quit-while-busy-prompt");
      await act(async () => { gate.resolve(); });
      await screen.findByTestId("replace-project-prompt");
      expect(screen.queryByTestId("quit-while-busy-prompt")).toBeNull();
      expect(screen.queryByText(/you chose to keep waiting/)).toBeNull();
      expect(g.projectMessage()).not.toMatch(/^Not quit/);
      fireEvent.click(screen.getByTestId("replace-project-cancel"));
      await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Not saved: cancelled$/));
      expect(screen.queryByText(/you chose to keep waiting/)).toBeNull();
    }
  },
  {
    row: "a backup refused after its save no longer stands (DEL-02-05 REQ-035)",
    owner: "a later refused save",
    goes: "a notice, in the backup's own sentence; the refusal's statement stands",
    run: async () => {
      g.native(true);
      const backup = g.deferred<unknown>();
      let saves = 0;
      g.overlayHost((command, _args, next) => {
        if (command === "write_project_backup") return backup.promise;
        if (command === "save_local_project" && ++saves > 1) throw REFUSAL;
        return next();
      });
      // A verified save, its backup still writing.
      g.menu("file.save-local");
      await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Saved$/));
      // A later save, refused: the earlier save no longer stands.
      g.menu("file.save-local");
      await waitFor(() => expect(status()).toHaveTextContent(/^Not saved$/));
      // The earlier save's backup is refused now.
      await act(async () => { backup.resolve({ outcome: "refused", diagnostics: [{ code: "BACKUP-FOLDER-UNAVAILABLE", message: "Invented: the folder is not there." }] }); });
      await waitFor(() => expect(noticeMessage()).not.toBeNull());
      expect(expectShown(noticeMessage()).textContent).toMatch(backupRefusedAnyName());
      expect(noticeDetails()).toHaveTextContent("Invented: the folder is not there");
      expect(expectShown(bandLead())).toHaveTextContent("Not saved");
      expectStatement(`Save failed: ${REFUSAL}`, saveFailed(REFUSAL, `Save failed: ${REFUSAL}`));
      expect(expectShown(status())).toHaveTextContent(/^Not saved$/);
    }
  },
  {
    // Round two, reader D 4: a later save whose reply is not confirmed advances the writes, and schedules no backup; the
    // earlier backup's refusal is still told, by its own write.
    row: "a backup refused after a later save whose reply is not confirmed (DEL-02-05 REQ-035)",
    owner: "the later save (not confirmed)",
    goes: "a notice, in the backup's own sentence; the later save's statement stands",
    run: async () => {
      g.native(true);
      const backup = g.deferred<unknown>();
      let saves = 0;
      g.overlayHost((command, args, next) => {
        if (command === "write_project_backup") return backup.promise;
        if (command === "save_local_project" && ++saves > 1) {
          const request = args.request as { model: PreviewModel; editor_intents: unknown[] };
          return verifiedSaveReply(request.model, request.editor_intents, "Saved current project model snapshot without external file copies.")
            .then((reply) => ({ ...reply, model_hash: { ...reply.model_hash!, value: `sha256:${"0".repeat(64)}` } }));
        }
        return next();
      });
      g.menu("file.save-local");
      await waitFor(() => expect(expectShown(status())).toHaveTextContent(/^Saved$/));
      g.menu("file.save-local");
      await waitFor(() => expect(status()).toHaveTextContent(/^Save not confirmed$/));
      await act(async () => { backup.resolve({ outcome: "refused", diagnostics: [{ code: "BACKUP-FOLDER-UNAVAILABLE", message: "Invented: the folder is not there." }] }); });
      await waitFor(() => expect(noticeMessage()).not.toBeNull());
      expect(expectShown(noticeMessage()).textContent).toMatch(backupRefusedAnyName());
      expect(noticeDetails()).toHaveTextContent("Invented: the folder is not there");
      expect(expectShown(bandLead())).toHaveTextContent("Save not confirmed");
    }
  },
  {
    row: "a backup written after its save no longer stands",
    owner: "a later refused save",
    goes: "nowhere: a verified backup has nothing the person must be told",
    run: async () => {
      g.native(true);
      const backup = g.deferred<unknown>();
      let saves = 0;
      g.overlayHost((command, _args, next) => {
        if (command === "write_project_backup") return backup.promise;
        if (command === "save_local_project" && ++saves > 1) throw REFUSAL;
        return next();
      });
      g.menu("file.save-local");
      await waitFor(() => expect(status()).toHaveTextContent(/^Saved$/));
      g.menu("file.save-local");
      await waitFor(() => expect(status()).toHaveTextContent(/^Not saved$/));
      await act(async () => { backup.resolve({ outcome: "written", file_name: "invented-backup.json", warnings: [] }); });
      await g.settle();
      expect(noticeMessage()).toBeNull();
      expect(screen.queryByTestId("backup-status")).toBeNull();
      expectStatement(`Save failed: ${REFUSAL}`, saveFailed(REFUSAL, `Save failed: ${REFUSAL}`));
    }
  }
];

describe("who owns the status, by the table (DEL-07-11 REQ-011)", () => {
  it.each(ROWS)("$row: owned by $owner; said $goes", async ({ run }) => {
    await g.render();
    await run();
  }, 30_000);
});

// Agent 0's condition for not joining Save Model State's and Record Run's own not-done into the project statement: History's
// line says their outcome, and it is SHOWN when it says it. Both are started only from the History panel's forms, on the
// Project page (no menu item, palette entry or shortcut starts either: read in `HistoryPanel.tsx`, the menu table and the
// toolkit), so the person is on the page whose line says the outcome.
describe("Save Model State's outcome on History's line (DEL-07-11 REQ-011, Agent 0's condition)", () => {
  it("started from the History panel, its save-first cancelled at Replace: History's line says it, shown", async () => {
    await g.render();
    g.native(true);
    g.collideOnSave();
    act(() => { h.session.chrome.setActiveSection("project"); });
    const open = await screen.findByTestId("model-state-save-open");
    fireEvent.click(open);
    const form = await screen.findByTestId("model-state-save-form");
    fireEvent.change(within(form).getByTestId("model-state-save-name"), { target: { value: "Invented basis" } });
    fireEvent.click(within(form).getByTestId("model-state-save-submit"));
    fireEvent.click(await screen.findByTestId("replace-project-cancel"));
    const line = await screen.findByTestId("model-history-message");
    await waitFor(() => expect(line).toHaveTextContent("Not saved: the local project was not saved, so the model state was not saved."));
    expectShown(line);
    expect(within(screen.getByTestId("model-history-panel")).getByTestId("model-history-message")).toBe(line);
  }, 30_000);
});

// DEL-07-11 REQ-011 (Agent 0, option (d)): a command's prerequisite save that ended not confirmed or cancelled leads the
// command's one statement, and the command's own not-done follows in its existing words. Save Handoff, with its save-first
// cancelled at the Replace prompt: the person cancelled the save's Replace, not the handoff, so the handoff not saved is
// the command's outcome, a statement led "Not saved" (H5). The unconfirmed forms (H1 to H4) are `guardWriteEndings`'s.
describe("Save Handoff whose save-first ended cancelled: one statement, the save's sentence first", () => {
  it("cancelled at Replace: \"Not saved\", and the band says the save's cancel and then that no package was saved", async () => {
    await g.render();
    g.native(true);
    g.collideOnSave();
    g.menu("file.save-handoff");
    const dialog = await screen.findByTestId("handoff-save-dialog");
    const stateName = dialog.querySelector<HTMLInputElement>("[data-testid=handoff-save-state-name]");
    if (stateName) {
      fireEvent.change(stateName, { target: { value: "Invented basis" } });
      fireEvent.click(screen.getByTestId("handoff-save-state-confirm"));
    }
    fireEvent.click(screen.getByTestId("handoff-save-intent"));
    fireEvent.click(screen.getByTestId("handoff-save-confirm"));
    fireEvent.click(await screen.findByTestId("replace-project-cancel"));
    await waitFor(() => expect(h.session.project.projectOperation).toBe("save_handoff_needs_project"));
    expect(expectShown(status())).toHaveTextContent(/^Not saved$/);
    expect(expectShown(bandLead())).toHaveTextContent("Not saved");
    // B37c (Agent 0): the save-first's Replace cancelled; the command's own sentence behind Details.
    const statement = h.session.project.projectStatus.statement!;
    expect(statement.message).toMatch(/^Not saved: the stored project "Stored invented" \(project:[^)]+\), last saved .+ was kept\. Save handoff refused: no basis state and no package were saved\.$/);
    expect(expectShown(bandMessage()).textContent).toBe(handoffAfterKept(keptStored("Stored invented", ""), "").line);
    expect(bandDetails()).toHaveTextContent(plain(unwrapped(statement.message).text)); // without our wrapper (commit 12)
  }, 30_000);
});

// Round three, reader F 2 (Agent 0: "a backup outcome that must be told is told as a notice whenever its line did not
// stand, whether a later write or a settings change displaced it"): a verified save whose backup is pending; Appearance's
// Choose folder and enable All backups…, its folder chooser cancelled (a settings change, no write); the backup refused.
// Without the chooser, the toolbar's backup line says it, and there is no notice.
describe("a backup refusal whose line a settings change displaced (DEL-02-05 REQ-035 under DEL-07-11 REQ-011)", () => {
  it.each([false, true])("the backup folder chooser visited while the backup was pending: %s", async (visitChooser) => {
    await g.render();
    g.native(true);
    const backup = g.deferred<unknown>();
    let writes = 0;
    let settings = 0;
    g.overlayHost((command, _args, next) => {
      if (command === "get_autosave_settings") {
        return { settings: { autosave_minutes: 0, backup_folder: "/invented/previous-backups", backup_keep: null }, source: "stored", status: null };
      }
      if (command === "write_project_backup") {
        writes += 1;
        return backup.promise;
      }
      if (command === "configure_project_backup") {
        settings += 1;
        return { outcome: "cancelled" };
      }
      return next();
    });
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Saved$/));
    expect(writes).toBe(1);
    if (visitChooser) {
      const enable = screen.getByTestId("backup-enable");
      const fieldset = enable.closest("fieldset")!;
      const disclosure = enable.closest("details")!;
      fireEvent.click(disclosure.querySelector("summary")!);
      fireEvent.click(within(fieldset).getByRole("checkbox"));
      fireEvent.click(enable);
      await waitFor(() => expect(settings).toBe(1));
      await g.settle();
    }
    await act(async () => { backup.resolve({ outcome: "refused", diagnostics: [{ code: "BACKUP-FOLDER-UNAVAILABLE", message: "Invented: the folder is not there." }] }); });
    await g.settle();
    if (visitChooser) {
      // The save still stands beside the name; its backup's line could not take the toolbar, so it is told as a notice.
      expect(expectShown(status())).toHaveTextContent(/^Saved$/);
      expect(screen.queryByTestId("backup-status")).toBeNull();
      expect(expectShown(noticeMessage()).textContent).toMatch(backupRefusedAnyName());
      expect(noticeDetails()).toHaveTextContent("Invented: the folder is not there");
    } else {
      expect(expectShown(screen.getByTestId("backup-status"))).toHaveTextContent(BACKUP_LINE["not-written"]);
      expect(screen.getByTestId("backup-status").getAttribute("title")).toContain("Saved. Backup not written: BACKUP-FOLDER-UNAVAILABLE");
      expect(noticeMessage()).toBeNull();
    }
  }, 30_000);
});

// Round three, reader E 1 (Agent 0: a late settle publishes while its command OWNS the status; a notice does not change
// the owner): a save runs; while it runs something is published under it or beside it (a Keep waiting, a closed export's
// notice, a quit refused at its Replace prompt); a selection moves the session on (its outcome settles late, Issue 519);
// the save succeeds. Its outcome is the status, never "Saving …" or the earlier line left standing.
describe("a save's late outcome, published by its ownership (SEQ-1a, 1b, 1c)", () => {
  const CASES = reviewCases.cases as Record<string, { review_text: string }>;
  const mbfPayload = (name: string) => JSON.parse(CASES[name].review_text) as MbfReviewPayload;
  let nativeEpoch = 0;
  const receipt = (args: Record<string, unknown>, tooLate = 0): MbfCancelReceipt => ({
    cancelled: 0, too_late: tooLate, epoch: ++nativeEpoch, retirement_id: args[RETIREMENT_ID] as MbfRetirementId
  });
  afterEach(async () => { await retireMbfExportSession(); });
  const savedShown = () => {
    // The save's done: said beside the name (or by its backup line, which replaces that element).
    expect(h.session.project.projectStatus.command?.operation).toBe("save");
    expect(h.session.project.projectStatus.command?.outcome.kind).toBe("done");
    expect(progressStatus()).toBeNull();
    expect(expectShown(status() ?? screen.getByTestId("backup-status")).textContent).toMatch(/^Saved/);
  };

  it("SEQ-1a: Keep waiting at a quit, a selection, the save done: \"Saved\", not \"Still open\"", async () => {
    await g.render();
    g.native(true);
    const saveGate = g.deferred<unknown>();
    g.overlayHost((command, args, next) => {
      if (command === "save_local_project") {
        const req = args.request as { model: PreviewModel; editor_intents: unknown[] };
        return saveGate.promise.then(() => verifiedSaveReply(req.model, req.editor_intents, "Saved local project."));
      }
      return next();
    });
    g.menu("file.save-local");
    await waitFor(() => expect(progressStatus()).not.toBeNull());
    g.closeRequest("quit");
    fireEvent.click(await screen.findByTestId("quit-while-busy-wait"));
    await waitFor(() => expect(status()).toHaveTextContent(STILL_OPEN_WAITING));
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { saveGate.resolve(undefined); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle();
    savedShown();
    expect(screen.queryByText(/^Still open: you chose to keep waiting$/)).toBeNull();
  }, 30_000);

  it("SEQ-1b: a closed export's notice while the save runs, a selection, the save done: \"Saved\", not \"Saving …\"; the notice stays", async () => {
    await g.render();
    g.native(true);
    const mbfSaveGate = g.deferred<unknown>();
    const saveGate = g.deferred<unknown>();
    let mbfSaveCalled = false;
    g.overlayHost((command, args, next) => {
      if (command === "review_mbf_export") return { outcome: "reviewed", review: mbfPayload("degc-default") };
      if (command === "save_mbf_export") { mbfSaveCalled = true; return mbfSaveGate.promise; }
      if (command === "cancel_mbf_export") return receipt(args, 1);
      if (command === "save_local_project") {
        const req = args.request as { model: PreviewModel; editor_intents: unknown[] };
        return saveGate.promise.then(() => verifiedSaveReply(req.model, req.editor_intents, "Saved local project."));
      }
      return next();
    });
    g.menu("file.export-mbf");
    await screen.findByTestId("mbf-export-dialog");
    await waitFor(() => expect(screen.getByTestId("mbf-export-profile")).toBeTruthy());
    fireEvent.click(screen.getByTestId("mbf-export-intent"));
    fireEvent.click(screen.getByTestId("mbf-export-save"));
    await waitFor(() => expect(mbfSaveCalled).toBe(true));
    fireEvent.click(screen.getByTestId("mbf-export-cancel"));
    await waitFor(() => expect(screen.queryByTestId("mbf-export-dialog")).toBeNull());
    g.menu("file.save-local");
    await waitFor(() => expect(progressStatus()).toHaveAttribute("title", expect.stringMatching(/^Saving /)));
    await act(async () => { mbfSaveGate.resolve({ outcome: "saved", mbf: { file_name: "swbpipe-model.mbf", byte_count: 900, sha256: "a".repeat(64), replaced_existing: false, durability: "durable" }, identity_file: { file_name: "swbpipe-model.swbpipe-ids.json", byte_count: 2000, sha256: "b".repeat(64), replaced_existing: false, durability: "durable" }, durability: "durable", path_containment: "best_effort_non_adversarial", limitation: "invented limitation", warnings: [] }); });
    await waitFor(() => expect(noticeMessage()).not.toBeNull());
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { saveGate.resolve(undefined); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle();
    savedShown();
    expect(expectShown(noticeMessage())).toHaveTextContent(/^The export of /);
  }, 30_000);

  it("SEQ-1c: a quit refused at the save's Replace prompt, Replace, a selection, the save done: \"Saved\" beside the name, the refusal in the band", async () => {
    await g.render();
    g.native(true);
    const saveGate = g.deferred<unknown>();
    let saves = 0;
    g.overlayHost((command, args, next) => {
      if (command === "find_local_project") return args.projectId === FIXTURE_ID ? STORED : null;
      if (command === "save_local_project") {
        if (++saves === 1) throw `PROJECT-ID-EXISTS: project \`${FIXTURE_ID}\` is already stored; replacing it needs the user's confirmation.`;
        const req = args.request as { model: PreviewModel; editor_intents: unknown[] };
        return saveGate.promise.then(() => verifiedSaveReply(req.model, req.editor_intents, "Saved local project."));
      }
      return next();
    });
    g.menu("file.save-local");
    await screen.findByTestId("replace-project-prompt");
    g.closeRequest("quit");
    await waitFor(() => expect(h.session.project.projectStatus.statement?.lead).toBe("Not quit"));
    fireEvent.click(screen.getByTestId("replace-project-replace"));
    await waitFor(() => expect(screen.queryByTestId("replace-project-prompt")).toBeNull());
    act(() => { h.session.selection.handleSelectEntity({ type: "node", id: "node:A" }); });
    await act(async () => { saveGate.resolve(undefined); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle();
    savedShown();
    expect(expectShown(bandLead())).toHaveTextContent("Not quit");
    expectStatement(/^Not quit: a dialog is open/);
  }, 30_000);
});

// Round three, reader E 2 (Agent 0: an owner from an earlier project session is never returned as current; a refusal then
// begins its own, by the one rule): a save; History's Open State (a new project session, without a begin); the backup
// folder chooser held open (a dialog no command began) and Quit; then a History operation running and Keep waiting.
describe("a quit refused after Open State, with no command begun in the new session (SEQ-2)", () => {
  it("is said: \"Not quit\" while the chooser is open, then \"Still open\" while a History operation runs", async () => {
    await g.render();
    g.native(true);
    const stateModel = structuredClone(h.session.model.model!);
    const { computeModelHash } = await import("../../services/hashService");
    const stateHash = (await computeModelHash(stateModel))!.value;
    const stateSummary = {
      state_id: "state:001", project_id: FIXTURE_ID, state_name: "Saved basis", kind: "milestone",
      model_hash: stateHash, created_at_unix: 1760000000, labels_updated_at: "2026-10-24T00:00:00Z",
      parent_state_id: null, tags: [], notes: [], assumptions: [],
      analysis_status: "NOT_SOLVED", model_document_version: stateModel.schema_version
    };
    const chooser = g.deferred<unknown>();
    const labels = g.deferred<unknown>();
    g.overlayHost((command, _args, next) => {
      if (command === "list_model_states") return [stateSummary];
      if (command === "list_analysis_runs") return [];
      if (command === "read_model_state") return { state: stateSummary, model: stateModel, model_document_version: stateModel.schema_version };
      if (command === "edit_model_state_labels") return labels.promise;
      if (command === "configure_project_backup") return chooser.promise;
      return next();
    });
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectStatus.command?.operation).toBe("save"));
    await act(async () => { await h.session.project.history.refreshStates(FIXTURE_ID); });
    await waitFor(() => expect(h.session.project.history.states?.length).toBe(1));
    await act(async () => { expect(await h.session.project.history.openState("state:001")).toBe(true); });

    act(() => { void h.session.project.autosave.configureBackup(true, 5, true); });
    g.closeRequest("quit");
    await waitFor(() => expect(h.session.project.projectStatus.command?.operation).toBe("quit_dialog_open"));
    await act(async () => { chooser.resolve({ outcome: "cancelled" }); });
    await g.settle();
    expect(expectShown(status())).toHaveTextContent(/^Not quit$/);
    expectStatement(/^Not quit: a dialog is open\. Finish or cancel it first; nothing was closed\.$/);

    act(() => { void h.session.project.history.editLabels("state:001", { state_name: "Renamed", tags: [], notes: [], assumptions: [] }); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(true));
    g.closeRequest("quit");
    fireEvent.click(await screen.findByTestId("quit-while-busy-wait"));
    await waitFor(() => expect(expectShown(status())).toHaveTextContent(STILL_OPEN_WAITING));
    await act(async () => { labels.resolve({ ...stateSummary, state_name: "Renamed" }); });
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
  }, 30_000);
});

// Round three, reader E 4 (Agent 0: a notice about a WRITE is not ended by the project session's change; its sentence
// names what it is of): a late write's outcome arrives while New Blank's units dialog is open (the band says nothing over a
// prompt), then Create opens the new project in a new session. The notice is shown then, naming the earlier project.
describe("a late write's notice across a replacing command's prompt (SEQ-4a, 4b)", () => {
  const CASES = reviewCases.cases as Record<string, { review_text: string }>;
  const mbfPayload = (name: string) => JSON.parse(CASES[name].review_text) as MbfReviewPayload;
  let nativeEpoch = 0;
  const receipt = (args: Record<string, unknown>, tooLate = 0): MbfCancelReceipt => ({
    cancelled: 0, too_late: tooLate, epoch: ++nativeEpoch, retirement_id: args[RETIREMENT_ID] as MbfRetirementId
  });
  afterEach(async () => { await retireMbfExportSession(); });

  it("SEQ-4a: a backup refused while the units dialog is open is shown after Create, naming its project", async () => {
    await g.render();
    g.native(true);
    const backup = g.deferred<unknown>();
    g.overlayHost((command, _args, next) => {
      if (command === "write_project_backup") return backup.promise;
      return next();
    });
    const savedName = h.session.model.model!.project.name;
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Saved$/));
    g.menu("file.new-blank");
    await screen.findByTestId("project-units-dialog");
    await act(async () => { backup.resolve({ outcome: "refused", diagnostics: [{ code: "BACKUP-FOLDER-UNAVAILABLE", message: "Invented: disk full." }] }); });
    await g.settle();
    expect(noticeMessage()).toBeNull();
    fireEvent.click(screen.getByTestId("project-units-create"));
    await waitFor(() => expect(screen.queryByTestId("project-units-dialog")).toBeNull());
    await waitFor(() => expect(status()).toHaveTextContent(/^Created$/));
    await g.settle();
    expect(h.session.model.model!.project.name).not.toBe(savedName);
    expect(expectShown(noticeMessage()).textContent).toBe(backupRefused(savedName));
    expect(noticeDetails()).toHaveTextContent("Invented: disk full");
  }, 30_000);

  it("SEQ-4b: a closed export with no confirmed result, settled while the units dialog is open, is shown after Create, naming its project", async () => {
    await g.render();
    g.native(true);
    const mbfSave = g.deferred<unknown>();
    let mbfSaveCalled = false;
    g.overlayHost((command, args, next) => {
      if (command === "review_mbf_export") return { outcome: "reviewed", review: mbfPayload("degc-default") };
      if (command === "save_mbf_export") { mbfSaveCalled = true; return mbfSave.promise; }
      if (command === "cancel_mbf_export") return receipt(args, 1);
      return next();
    });
    const exportedName = h.session.model.model!.project.name;
    g.menu("file.export-mbf");
    await screen.findByTestId("mbf-export-dialog");
    await waitFor(() => expect(screen.getByTestId("mbf-export-profile")).toBeTruthy());
    fireEvent.click(screen.getByTestId("mbf-export-intent"));
    fireEvent.click(screen.getByTestId("mbf-export-save"));
    await waitFor(() => expect(mbfSaveCalled).toBe(true));
    fireEvent.click(screen.getByTestId("mbf-export-cancel"));
    await waitFor(() => expect(screen.queryByTestId("mbf-export-dialog")).toBeNull());
    g.menu("file.new-blank");
    await screen.findByTestId("project-units-dialog");
    await act(async () => { mbfSave.resolve({ outcome: "refused", diagnostics: [{ code: "INGRESS-RAW-BODY-REQUIRED", path: "", message: "Fallback resend." }] }); });
    await g.settle();
    expect(noticeMessage()).toBeNull();
    fireEvent.click(screen.getByTestId("project-units-create"));
    await waitFor(() => expect(screen.queryByTestId("project-units-dialog")).toBeNull());
    await waitFor(() => expect(status()).toHaveTextContent(/^Created$/));
    await g.settle();
    expect(expectShown(noticeMessage()).textContent).toContain(`The export of "${exportedName}"`);
    expect(bandMessage()).toBeNull();
  }, 30_000);
});

// Repair 4 (Agent 0, decision (A): "a refused write left untold with no second command's prompt or dialog open when the
// reply comes, and DEL-02-05 REQ-035 requires it told"; the returned reader's sequence): a clean project saved, its backup
// pending; File > Open Local Project (no prompt: nothing is unsaved); the backup refused before, or after, the open adopts
// the next project session. Either way it is told, as a notice naming the saved project.
describe("a backup refused across a clean Open Local Project (repair 4)", () => {
  it.each(["before adoption", "after adoption"])("a refusal received %s is told, naming its project", async (timing) => {
    await g.render();
    g.native(true);
    const savedName = h.session.model.model!.project.name;
    const backup = g.deferred<unknown>();
    const open = g.deferred<ReturnType<typeof g.storedEnvelope>>();
    let backups = 0;
    let opens = 0;
    g.overlayHost((command, _args, next) => {
      if (command === "write_project_backup") { backups += 1; return backup.promise; }
      if (command === "open_local_project") { opens += 1; return open.promise; }
      return next();
    });
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Saved$/));
    expect(backups).toBe(1);
    g.menu("file.open-local");
    await waitFor(() => expect(opens).toBe(1));
    expect(document.querySelector('[aria-modal="true"]')).toBeNull();
    const refuse = async () => {
      await act(async () => { backup.resolve({ outcome: "refused", diagnostics: [{ code: "BACKUP-FOLDER-UNAVAILABLE", message: "Invented refusal." }] }); });
      await g.settle();
    };
    if (timing === "before adoption") await refuse();
    await act(async () => { open.resolve(g.storedEnvelope(h.host.other)); });
    await waitFor(() => expect(status()).toHaveTextContent(/^Opened$/));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(h.session.model.model!.project.id).toBe(h.host.other.project.id);
    if (timing === "after adoption") await refuse();
    expect(document.querySelector('[aria-modal="true"]')).toBeNull();
    expect(screen.queryByTestId("backup-status")).toBeNull();
    expect(expectShown(noticeMessage()).textContent).toBe(backupRefused(savedName));
    expect(noticeDetails()).toHaveTextContent("Invented refusal");
    expect(expectShown(status())).toHaveTextContent(/^Opened$/);
  }, 30_000);
});

// Repair 5 (Agent 0, decision (A): "The stop is a bright line and this is inside it: a refused write that never reaches
// the screen, with no prompt or dialog open"; the Astra reader's sequence): A saved; B opened from the list and saved; B
// reopened (Open Most Recent) while both backups are pending; both refused while the open reads, in either order. Their
// tells wait on the open and run together when it releases. A notice that tells of a write is not replaced by a later
// notice: the later one is shown beneath it in the same region, and its Close closes what is shown.
describe("two backup refusals told together after one clean open (repair 5)", () => {
  const parts = () => screen.queryAllByTestId("project-notice-band-part").map((part) => part.textContent);
  async function twoPendingBackupsAcrossAnOpen() {
    await g.render();
    g.native(true);
    const projectA = h.session.model.model!.project;
    const projectB = h.host.other.project;
    const openedB = await verifiedSaveReply(h.host.other, [], "Opened.");
    const reopen = g.deferred<typeof openedB>();
    const replies = [g.deferred<unknown>(), g.deferred<unknown>()];
    const projects: string[] = [];
    let opens = 0;
    g.overlayHost((command, args, next) => {
      // A later save's backup stays pending: only the two refusals are told.
      if (command === "write_project_backup") { projects.push(args.projectId as string); return replies[projects.length - 1]?.promise ?? new Promise(() => {}); }
      if (command === "open_local_project") return ++opens === 1 ? openedB : reopen.promise;
      return next();
    });
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Saved$/));
    g.menu("file.list-local");
    const row = await screen.findByTestId(`project-saved-open-${projectB.id}`);
    await waitFor(() => expect(row).toBeEnabled());
    fireEvent.click(row);
    await waitFor(() => expect(status()).toHaveTextContent(/^Opened$/));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    g.menu("file.save-local");
    await waitFor(() => expect(status()).toHaveTextContent(/^Saved$/));
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    expect(projects).toEqual([projectA.id, projectB.id]);
    g.menu("file.open-local");
    await waitFor(() => expect(opens).toBe(2));
    expect(document.querySelector('[aria-modal="true"]')).toBeNull();
    const refuse = async (index: number, marker: string) => {
      await act(async () => { replies[index].resolve({ outcome: "refused", diagnostics: [{ code: "BACKUP-FOLDER-UNAVAILABLE", message: marker }] }); });
      await g.settle();
    };
    const finishOpen = async () => {
      await act(async () => { reopen.resolve(openedB); });
      await waitFor(() => expect(status()).toHaveTextContent(/^Opened$/));
      await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
      await g.settle();
    };
    return { projectA, projectB, refuse, finishOpen };
  }
  /** Each refusal is told by its project (its marker, the diagnostic, is behind Details). */
  const sentence = (name: string, _marker: string) => backupRefused(name);

  it.each(["A first", "B first"])("both refusals are shown, in the order they arrived, and one Close closes both (%s)", async (order) => {
    const { projectA, projectB, refuse, finishOpen } = await twoPendingBackupsAcrossAnOpen();
    const arrivals = order === "A first" ? [[0, "Invented refusal of A"], [1, "Invented refusal of B"]] as const : [[1, "Invented refusal of B"], [0, "Invented refusal of A"]] as const;
    for (const [index, marker] of arrivals) await refuse(index, marker);
    expect(noticeMessage()).toBeNull();
    await finishOpen();
    expect(document.querySelector('[aria-modal="true"]')).toBeNull();
    const said = (index: number, marker: string) => sentence(index === 0 ? projectA.name : projectB.name, marker);
    expectShown(noticeMessage());
    expect(parts()).toEqual(arrivals.map(([index, marker]) => said(index, marker)));
    for (const part of screen.getAllByTestId("project-notice-band-part")) expectShown(part);
    fireEvent.click(screen.getByTestId("project-notice-band-close"));
    await g.settle();
    expect(noticeMessage()).toBeNull();
  }, 30_000);

  it("the next command's begin leaves the joined backup notices (they are not ended by it); their Close closes them", async () => {
    const { projectA, projectB, refuse, finishOpen } = await twoPendingBackupsAcrossAnOpen();
    await refuse(0, "Invented refusal of A");
    await refuse(1, "Invented refusal of B");
    await finishOpen();
    g.menu("file.save-local");
    await waitFor(() => expect(h.session.project.projectBusy).toBe(false));
    await g.settle();
    expect(parts()).toEqual([sentence(projectA.name, "Invented refusal of A"), sentence(projectB.name, "Invented refusal of B")]);
    fireEvent.click(screen.getByTestId("project-notice-band-close"));
    await g.settle();
    expect(noticeMessage()).toBeNull();
  }, 30_000);

  it("a single notice is shown as before: one sentence, no parts, and its Close closes it", async () => {
    const { projectA, refuse, finishOpen } = await twoPendingBackupsAcrossAnOpen();
    await refuse(0, "Invented refusal of A");
    await finishOpen();
    expect(expectShown(noticeMessage()).textContent).toBe(sentence(projectA.name, "Invented refusal of A"));
    expect(parts()).toEqual([]);
    expect(screen.getByTestId("project-notice-band-close")).toHaveAttribute("aria-label", "Close notice");
    fireEvent.click(screen.getByTestId("project-notice-band-close"));
    await g.settle();
    expect(noticeMessage()).toBeNull();
  }, 30_000);
});
