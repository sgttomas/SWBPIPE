// The unsaved-changes guard (W-12 S1; Agent 0, 2026-10-24): every command that
// replaces the working model (Open Most Recent Local Project, a saved project's row,
// Open Model Document…, New Blank and the blank load/reference model, and Open
// State) asks first while the model has edits no save holds. One prompt, one
// notion of "edited" (the session's `modelEdited`), one choice set:
// - Cancel, the default: nothing is replaced and the edits stay;
// - Save Local Project first: Save Local Project's own flow (with its replace
//   prompt) runs, and the command goes ahead only if that save landed;
// - Discard: the command goes ahead and the edits are dropped.
// The same prompt also asks while work has been entered that is not yet part
// of the model (`UnappliedWork`). Changes queued for review are written by a
// save as retained records, to be queued again after a reopen: they are asked
// about while no save has written them, and Save first keeps them that way.
// Drafted run sheet rows are kept by no save: the prompt says so, and that
// queueing them is what keeps them.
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
  /** Run sheet rows with typed values that are neither queued nor applied. No save keeps them. */
  runSheetRows: number;
  /** Changes queued for review and not applied (single changes and the changes of queued batches)
   * that no save has written since the queue last changed. A save keeps them as retained records. */
  queuedChanges: number;
}>;

export const NO_UNAPPLIED_WORK: UnappliedWork = Object.freeze({ runSheetRows: 0, queuedChanges: 0 });

export function hasUnappliedWork(work: UnappliedWork): boolean {
  return work.runSheetRows > 0 || work.queuedChanges > 0;
}

const plural = (count: number, noun: string) => `${count} ${noun}${count === 1 ? "" : "s"}`;

/** "1 drafted run sheet row and 3 queued changes"; empty when there is none. */
export function unappliedWorkPhrase(work: UnappliedWork): string {
  const parts: string[] = [];
  if (work.runSheetRows > 0) parts.push(plural(work.runSheetRows, "drafted run sheet row"));
  if (work.queuedChanges > 0) parts.push(plural(work.queuedChanges, "queued change"));
  return parts.join(" and ");
}

/** What the prompt says of queued changes no save has written; empty when there is none. */
export function queuedChangesSentence(count: number): string {
  if (count <= 0) return "";
  const one = count === 1;
  return `${plural(count, "queued change")} ${one ? "is" : "are"} not saved. A save keeps ${one ? "it" : "them"} with the project as ${one ? "a record" : "records"} to queue again after reopening, not as part of the model.`;
}

/** What the prompt says of drafted run sheet rows; empty when there is none. */
export function draftedRowsSentence(count: number): string {
  if (count <= 0) return "";
  const one = count === 1;
  return `${plural(count, "drafted run sheet row")} ${one ? "is" : "are"} not queued, so no save keeps ${one ? "it" : "them"}. Cancel to go back and queue ${one ? "it" : "them"}.`;
}

/** What a landed save says of the work that is not part of the model: the queued changes it
 * wrote as records, and the drafted run sheet rows it could not hold. Empty when there is none. */
export function savedWorkSentence(queuedChangesWritten: number, runSheetRows: number): string {
  const queued = queuedChangesWritten > 0
    ? ` ${plural(queuedChangesWritten, "queued change")} saved with the project as ${queuedChangesWritten === 1 ? "a record" : "records"} to queue again after reopening, not as part of the model.`
    : "";
  const rows = runSheetRows > 0
    ? ` Not in this save: ${plural(runSheetRows, "drafted run sheet row")}; queue ${runSheetRows === 1 ? "it" : "them"} to keep ${runSheetRows === 1 ? "it" : "them"}.`
    : "";
  return `${queued}${rows}`;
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

/** `proceed`: no edits, Discard, or Save first and the save landed.
 * `cancelled`: Cancel. `not-saved`: Save first did not land. `busy`: another
 * project operation or prompt owns the session, so no prompt was shown. */
export type UnsavedChangesOutcome = "proceed" | "cancelled" | "not-saved" | "busy";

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
  const work = unappliedWorkPhrase(kept.unapplied);
  const what = kept.edited || !work
    ? `the working model and its unsaved edits${work ? `, and ${work},` : ""} were kept.`
    : `the working model and ${work} were kept.`;
  return outcome === "cancelled"
    ? `${refused}: ${what}`
    : `${refused}: the local project was not saved, so ${what}`;
}

export function useUnsavedChangesGuard(deps: {
  /** The session's `modelEdited`, read when a command starts. */
  modelEditedRef: MutableRefObject<boolean>;
  /** Takes the shared modal hold while the prompt is open (`modalHolds.ts`). */
  holdModal: () => () => void;
  /** True while another project operation or prompt owns the session: the
   * guard then shows no prompt (one prompt at a time). */
  projectSessionBusy: () => boolean;
  /** Save Local Project's flow; true when the save landed. */
  saveLocalProject: () => Promise<boolean>;
  /** The work entered and not yet applied, read when a command starts. */
  unappliedWork?: () => UnappliedWork;
}) {
  const [unsavedChangesPrompt, setUnsavedChangesPrompt] = useState<UnsavedChangesPromptState | null>(null);
  const depsRef = useRef(deps);
  depsRef.current = deps;

  /** True when a model-replacing command must ask first. Read synchronously,
   * so a command without edits to protect starts exactly as it did before. */
  function replacingNeedsConfirmation(): boolean {
    return depsRef.current.modelEditedRef.current || hasUnappliedWork(depsRef.current.unappliedWork?.() ?? NO_UNAPPLIED_WORK);
  }

  async function confirmReplacingEdits(request: UnsavedChangesRequest): Promise<UnsavedChangesOutcome> {
    if (!replacingNeedsConfirmation()) return "proceed";
    if (depsRef.current.projectSessionBusy()) return "busy";
    const edited = depsRef.current.modelEditedRef.current;
    const unapplied = depsRef.current.unappliedWork?.() ?? NO_UNAPPLIED_WORK;
    const choice = await new Promise<UnsavedChangesChoice>((resolve) => {
      const release = depsRef.current.holdModal();
      // Captured before the workspace turns inert, which drops its focus.
      const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      setUnsavedChangesPrompt({
        ...request,
        edited,
        unapplied,
        opener,
        choose: (picked) => {
          release();
          setUnsavedChangesPrompt(null);
          resolve(picked);
        }
      });
    });
    if (choice === "cancel") return "cancelled";
    if (choice === "discard") return "proceed";
    return (await depsRef.current.saveLocalProject()) ? "proceed" : "not-saved";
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

  return { unsavedChangesPrompt, replacingNeedsConfirmation, confirmReplacingEdits, quitWhileBusyPrompt, confirmQuitWhileBusy, dismissQuitWhileBusy };
}
