// The unsaved-changes guard (W-12 S1; Agent 0, 2026-10-24): every command that
// replaces the working model (Open Most Recent Local Project, a saved project's row,
// Open Model Document…, autosave recovery and MBF adoption, New Blank and the blank
// load/reference model, and Open State), and a quit or window close, asks first
// while the model has edits no save holds. One prompt, one notion of "edited"
// (the session's `modelEdited`), one choice set:
// - Cancel, the default: nothing is replaced and the edits stay;
// - Save Local Project first: Save Local Project's own flow (with its replace
//   prompt) runs, and the command goes ahead only if that save landed and kept
//   everything it was asked to keep, with nothing entered while it ran;
// - Discard: the command goes ahead and the edits are dropped.
// The same prompt also asks while work has been entered that is not yet part
// of the model (`UnappliedWork`). A queued change is written by a save as a
// stored record; after a reopen it is queued again by the rule requeue applies
// (`storedRecordRequeue.ts`), which refuses a record that writes a value only the
// person enters or a support's hanger selection: such a change's value must be
// entered again whether or not a save wrote it, so it stays at stake after a
// save. Run sheet rows drafted (or a cell being typed) and edits to applied rows
// are kept by no save.
// A replacing command reads its `WorkStake` when the person decides, and
// adopts only if no work has been entered since (`workEnteredSince`).
// Called only by the session (`useWorkspaceSession`).
import { useRef, useState } from "react";
import type { MutableRefObject } from "react";

export type UnsavedChangesChoice = "save" | "discard" | "cancel";

/** What the prompt asks about: what the command does, and its verb for the buttons. */
export type UnsavedChangesRequest = {
  /** "Opening local project `project:x`" — the sentence's subject. */
  action: string;
  /** "open it" / "create it". */
  verb: string;
  /** What happens to the working model, when it is not replaced (quit, close). */
  consequence?: string;
};

/** Work entered in this window that is not yet part of the model, which a
 * quit, a close or a replacing open would discard. */
export type UnappliedWork = Readonly<{
  /** Run sheet rows showing entered values (or a cell being typed) that are neither queued nor
   * applied. No save keeps them; the sheet's Queue does. */
  runSheetRows: number;
  /** Applied run sheet rows with a value edited and not applied. No save keeps them, and the sheet
   * cannot queue them. */
  runSheetEditedRows: number;
  /** Queued changes no save has written that a save keeps as records to queue again after reopening. */
  queuedChanges: number;
  /** Queued changes whose stored record cannot be queued again after reopening: their values must
   * be entered again. At stake whether or not a save wrote them. */
  enterAgainChanges: number;
  /** Of `enterAgainChanges`, those no save has written yet (a save still keeps their records). */
  enterAgainUnsaved: number;
}>;

export const NO_UNAPPLIED_WORK: UnappliedWork = Object.freeze({ runSheetRows: 0, runSheetEditedRows: 0, queuedChanges: 0, enterAgainChanges: 0, enterAgainUnsaved: 0 });

export function hasUnappliedWork(work: UnappliedWork): boolean {
  return work.runSheetRows > 0 || work.runSheetEditedRows > 0 || work.queuedChanges > 0 || work.enterAgainChanges > 0;
}

/** Whether a save would keep anything of what is at stake. */
export function saveKeepsSomething(edited: boolean, work: UnappliedWork): boolean {
  return edited || work.queuedChanges > 0 || work.enterAgainUnsaved > 0;
}

const plural = (count: number, noun: string) => `${count} ${noun}${count === 1 ? "" : "s"}`;
const pluralEdit = (count: number) => `${count} edit${count === 1 ? "" : "s"} to applied run sheet rows`;

/** "1 drafted run sheet row and 3 queued changes"; empty when there is none. */
export function unappliedWorkPhrase(work: UnappliedWork): string {
  const parts: string[] = [];
  if (work.runSheetRows > 0) parts.push(plural(work.runSheetRows, "drafted run sheet row"));
  if (work.runSheetEditedRows > 0) parts.push(pluralEdit(work.runSheetEditedRows));
  const queued = work.queuedChanges + work.enterAgainChanges;
  if (queued > 0) parts.push(plural(queued, "queued change"));
  return parts.length > 1 ? `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}` : parts.join("");
}

/** What the prompt says of queued changes no save has written that a save keeps to queue again. */
export function queuedChangesSentence(count: number): string {
  if (count <= 0) return "";
  const one = count === 1;
  return `${plural(count, "queued change")} ${one ? "is" : "are"} not saved. A save keeps ${one ? "it" : "them"} with the project as ${one ? "a record" : "records"} to queue again after reopening, not as part of the model.`;
}

/** What the prompt says of queued changes whose stored record cannot be queued again. */
export function enterAgainSentence(count: number): string {
  if (count <= 0) return "";
  const one = count === 1;
  return `${plural(count, "queued change")} cannot be queued again after reopening: a save keeps only ${one ? "its record" : "their records"}, and you must enter ${one ? "its value" : "their values"} again. Cancel to go back and apply ${one ? "it" : "them"}.`;
}

/** What the prompt says of drafted run sheet rows; empty when there is none. */
export function draftedRowsSentence(count: number): string {
  if (count <= 0) return "";
  const one = count === 1;
  return `${plural(count, "drafted run sheet row")} ${one ? "is" : "are"} not queued, so no save keeps ${one ? "it" : "them"}. Cancel to go back and queue ${one ? "it" : "them"}.`;
}

/** What the prompt says of applied run sheet rows with an edit not applied; empty when there is none. */
export function editedRowsSentence(count: number): string {
  if (count <= 0) return "";
  const one = count === 1;
  return `${count === 1 ? "1 applied run sheet row has an edit" : `${count} applied run sheet rows have edits`} not applied. The sheet cannot queue ${one ? "it" : "them"}, so no save keeps ${one ? "it" : "them"}.`;
}

/** What is still at stake that no save holds, after a save: shown with the save's status for as
 * long as it is true. Empty when there is none. */
export function notInSaveSentence(work: UnappliedWork): string {
  const parts: string[] = [];
  if (work.runSheetRows > 0) {
    const one = work.runSheetRows === 1;
    parts.push(`Not in this save: ${plural(work.runSheetRows, "drafted run sheet row")}; queue ${one ? "it" : "them"} to keep ${one ? "it" : "them"}.`);
  }
  if (work.runSheetEditedRows > 0) {
    parts.push(`Not in this save: ${pluralEdit(work.runSheetEditedRows)}, which the sheet cannot queue.`);
  }
  if (work.enterAgainChanges > 0) {
    const one = work.enterAgainChanges === 1;
    parts.push(`${plural(work.enterAgainChanges, "queued change")} cannot be queued again after reopening: you must enter ${one ? "its value" : "their values"} again.`);
  }
  return parts.join(" ");
}

/** The toolbar's one-line form of `notInSaveSentence` ("Not in save: 1 drafted row"); the full
 * sentence is its title and accessible text. Empty when there is none. */
export function notInSaveShort(work: UnappliedWork): string {
  const parts: string[] = [];
  if (work.runSheetRows > 0) parts.push(plural(work.runSheetRows, "drafted row"));
  if (work.runSheetEditedRows > 0) parts.push(`${work.runSheetEditedRows} applied-row edit${work.runSheetEditedRows === 1 ? "" : "s"}`);
  if (work.enterAgainChanges > 0) parts.push(`${work.enterAgainChanges} change${work.enterAgainChanges === 1 ? "" : "s"} to enter again`);
  return parts.length ? `Not in save: ${parts.join(", ")}` : "";
}

/** What a landed save wrote of the queued changes, read only from a verified write. */
export type SavedQueue = Readonly<{
  /** Records written that can be queued again after reopening. */
  requeue: number;
  /** Records written that cannot: their values must be entered again. */
  enterAgain: number;
}>;

/** What a landed save says of the work that is not part of the model: the queued changes it
 * wrote as records (`kept`, null when the write's reply could not be verified), the queued changes
 * it carried but could not confirm (`unconfirmed`), and what no save holds. */
export function savedWorkSentence(kept: SavedQueue | null, unconfirmed: number, work: UnappliedWork): string {
  const queued = kept && kept.requeue > 0
    ? ` ${plural(kept.requeue, "queued change")} saved with the project as ${kept.requeue === 1 ? "a record" : "records"} to queue again after reopening, not as part of the model.`
    : "";
  const enterAgain = kept && kept.enterAgain > 0
    ? ` ${plural(kept.enterAgain, "queued change")} saved only as ${kept.enterAgain === 1 ? "a record" : "records"}: ${kept.enterAgain === 1 ? "it" : "they"} cannot be queued again after reopening, and you must enter ${kept.enterAgain === 1 ? "its value" : "their values"} again.`
    : "";
  const notConfirmed = unconfirmed > 0
    ? ` ${plural(unconfirmed, "queued change")} not confirmed saved: the store's reply could not be checked against what was sent.`
    : "";
  const rest = notInSaveSentence({ ...work, enterAgainChanges: 0, enterAgainUnsaved: 0 });
  return `${queued}${enterAgain}${notConfirmed}${rest ? ` ${rest}` : ""}`;
}

export type UnsavedChangesPromptState = UnsavedChangesRequest & {
  /** The model has edits no save holds. */
  edited: boolean;
  /** Work entered and not applied, which no save holds. */
  unapplied: UnappliedWork;
  /** Where focus was when the prompt opened; it returns there on close. */
  opener: HTMLElement | null;
  choose: (choice: UnsavedChangesChoice) => void;
};

/** `proceed`: nothing at stake, Discard, or Save first and the save landed and kept it.
 * `cancelled`: Cancel. `not-saved`: Save first did not land. `entered-during-save`: Save first
 * landed, but work was entered while it ran (kept; nothing is closed or replaced).
 * `not-confirmed`: Save first landed, but its reply could not be verified for what it was to keep (the
 * model's edits, the queued changes), so that work stays at stake and nothing is closed or replaced. `busy`: another project operation or prompt owns the session, so no
 * prompt was shown. */
export type UnsavedChangesOutcome = "proceed" | "cancelled" | "not-saved" | "entered-during-save" | "not-confirmed" | "busy";

/** What was at stake when the person decided: the working model (as the session identifies it
 * across a rename), whether it had unsaved edits, the queued changes at stake and the run sheet's
 * entered work. */
export type WorkStake = Readonly<{
  model: unknown;
  edited: boolean;
  queued: ReadonlySet<unknown>;
  sheet: ReadonlySet<string>;
}>;

/** Whether work has been entered since `decided`: a model edit, a queued change, or run sheet work
 * (a committed value or a cell being typed) that was not at stake then. Removing work is not
 * entering it, and a sheet update that enters no value changes no fingerprint. */
export function workEnteredSince(decided: WorkStake, now: WorkStake): boolean {
  if (now.edited && now.model !== decided.model) return true;
  for (const record of now.queued) if (!decided.queued.has(record)) return true;
  for (const item of now.sheet) if (!decided.sheet.has(item)) return true;
  return false;
}

/** The guard's answer, with the stake the command compares at adoption. */
export type UnsavedChangesDecision = Readonly<{ outcome: UnsavedChangesOutcome; stake: WorkStake }>;

export type QuitWhileBusyChoice = "wait" | "quit";

/** What the busy-quit prompt asks about. */
export type QuitWhileBusyRequest = {
  /** "quit" / "close the window". */
  verb: string;
  /** What is still running: "The save you chose before quitting" … */
  running: string;
};

export type QuitWhileBusyPromptState = QuitWhileBusyRequest & {
  opener: HTMLElement | null;
  choose: (choice: QuitWhileBusyChoice) => void;
};

export const PROJECT_SESSION_BUSY = "another project operation or prompt is in progress; nothing was replaced.";

export function unsavedChangesRefusal(outcome: Exclude<UnsavedChangesOutcome, "proceed">, refused: string, kept: { edited: boolean; unapplied: UnappliedWork } = { edited: true, unapplied: NO_UNAPPLIED_WORK }): string {
  if (outcome === "busy") return `${refused}: ${PROJECT_SESSION_BUSY}`;
  if (outcome === "entered-during-save") return `${refused}: work was entered while the save ran. It was kept, and nothing was closed or replaced.`;
  const work = unappliedWorkPhrase(kept.unapplied);
  const what = kept.edited || !work
    ? `the working model and its unsaved edits${work ? `, and ${work},` : ""} were kept.`
    : `the working model and ${work} were kept.`;
  if (outcome === "cancelled") return `${refused}: ${what}`;
  if (outcome === "not-confirmed") return `${refused}: the save's reply could not be checked against what was sent, so ${what}`;
  return `${refused}: the local project was not saved, so ${what}`;
}

/** A replacing command that did not adopt because work was entered while it ran. */
export function workEnteredRefusal(refused: string, whileWhat: string): string {
  return `${refused}: work was entered while ${whileWhat}. The working model and that work were kept.`;
}

export function useUnsavedChangesGuard(deps: {
  /** The session's `modelEdited`, read when a command starts. */
  modelEditedRef: MutableRefObject<boolean>;
  /** Takes the shared modal hold while the prompt is open (`modalHolds.ts`). */
  holdModal: () => () => void;
  /** True while another project operation or prompt owns the session: the
   * guard then shows no prompt (one prompt at a time). */
  projectSessionBusy: () => boolean;
  /** Save Local Project's flow: null when no save landed; `verified` when the store's reply was
   * verified for everything the save was to keep (the model's edits and the queued changes). */
  saveLocalProject: () => Promise<{ verified: boolean } | null>;
  /** The work entered and not yet applied, read when a command starts. */
  unappliedWork?: () => UnappliedWork;
  /** What is at stake now (`WorkStake`). */
  captureStake: () => WorkStake;
}) {
  const [unsavedChangesPrompt, setUnsavedChangesPrompt] = useState<UnsavedChangesPromptState | null>(null);
  const depsRef = useRef(deps);
  depsRef.current = deps;

  const unapplied = () => depsRef.current.unappliedWork?.() ?? NO_UNAPPLIED_WORK;

  /** True when a model-replacing command must ask first. Read synchronously,
   * so a command without edits to protect starts exactly as it did before. */
  function replacingNeedsConfirmation(): boolean {
    return depsRef.current.modelEditedRef.current || hasUnappliedWork(unapplied());
  }

  /** Whether work has been entered since the person decided (`stake`). */
  function enteredSince(stake: WorkStake): boolean {
    return workEnteredSince(stake, depsRef.current.captureStake());
  }

  async function confirmReplacingEdits(request: UnsavedChangesRequest): Promise<UnsavedChangesDecision> {
    if (!replacingNeedsConfirmation()) return { outcome: "proceed", stake: depsRef.current.captureStake() };
    if (depsRef.current.projectSessionBusy()) return { outcome: "busy", stake: depsRef.current.captureStake() };
    const edited = depsRef.current.modelEditedRef.current;
    const work = unapplied();
    const { choice, stake } = await new Promise<{ choice: UnsavedChangesChoice; stake: WorkStake }>((resolve) => {
      const release = depsRef.current.holdModal();
      // Captured before the workspace turns inert, which drops its focus.
      const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      setUnsavedChangesPrompt({
        ...request,
        edited,
        unapplied: work,
        opener,
        choose: (picked) => {
          release();
          setUnsavedChangesPrompt(null);
          // What the person decided about: what is at stake as they answer.
          resolve({ choice: picked, stake: depsRef.current.captureStake() });
        }
      });
    });
    if (choice === "cancel") return { outcome: "cancelled", stake };
    if (choice === "discard") return { outcome: "proceed", stake };
    const landed = await depsRef.current.saveLocalProject();
    if (!landed) return { outcome: "not-saved", stake };
    // Read again once the save has landed: the workspace accepted input while it ran.
    if (enteredSince(stake)) return { outcome: "entered-during-save", stake };
    // Decided from the save's own result, not from state set on render: a reply that could not be
    // verified for what the save was to keep (the model's edits included) keeps that work at stake.
    if (!landed.verified) return { outcome: "not-confirmed", stake };
    return { outcome: "proceed", stake };
  }

  const [quitWhileBusyPrompt, setQuitWhileBusyPrompt] = useState<QuitWhileBusyPromptState | null>(null);
  const quitWhileBusyChoose = useRef<((choice: QuitWhileBusyChoice) => void) | null>(null);

  /** A quit or close while a project operation (including the save a quit is
   * waiting for) is still running: the user chooses explicitly between
   * waiting and quitting now. Never quits silently (Codex r1 P2). */
  function confirmQuitWhileBusy(request: QuitWhileBusyRequest): Promise<QuitWhileBusyChoice> {
    return new Promise<QuitWhileBusyChoice>((resolve) => {
      const release = depsRef.current.holdModal();
      const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      const choose = (picked: QuitWhileBusyChoice) => {
        if (quitWhileBusyChoose.current !== choose) return;
        quitWhileBusyChoose.current = null;
        release();
        setQuitWhileBusyPrompt(null);
        resolve(picked);
      };
      quitWhileBusyChoose.current = choose;
      setQuitWhileBusyPrompt({ ...request, opener, choose });
    });
  }

  /** The operation finished first: the prompt closes as Keep waiting. */
  function dismissQuitWhileBusy() {
    quitWhileBusyChoose.current?.("wait");
  }

  return { unsavedChangesPrompt, replacingNeedsConfirmation, confirmReplacingEdits, enteredSince, quitWhileBusyPrompt, confirmQuitWhileBusy, dismissQuitWhileBusy };
}
