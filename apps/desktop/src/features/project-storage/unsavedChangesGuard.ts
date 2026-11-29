// The unsaved-changes guard (W-12 S1; Agent 0, 2026-10-24; DEL-07-11 REQ-006): every command that
// replaces the working model (Open Most Recent Local Project, a saved project's row,
// Open Model Document…, autosave recovery and MBF adoption, New Blank and the blank
// load/reference model, and Open State), and a quit or window close, asks first
// while the model has edits no save holds. One prompt, one notion of "edited"
// (the session's `modelEdited`), one choice set:
// - Cancel, the default: nothing is replaced and the edits stay;
// - Save Local Project first: Save Local Project's own flow (with its replace
//   prompt) runs, and the command goes ahead only if that save's reply confirmed
//   everything it was to keep, with nothing entered while it ran;
// - Discard: the command goes ahead and what is at stake is dropped.
// The same prompt also asks while work has been entered that is not yet part
// of the model (`UnappliedWork`). A queued change is written by a save as a
// stored record; after a reopen it is queued again by the rule requeue applies
// (`storedRecordRequeue.ts`). A record that rule will refuse is named with the
// rule's own reason and remedy and stays at stake after a save. Run sheet rows
// drafted (or a cell being typed) and edits to applied rows are kept by no save.
// The prompt shows what is at stake as it stands while it is open, and an answer is
// taken only for what it showed: a press made while work it did not show is at
// stake is not taken; the prompt shows that work and stays open.
// A replacing command reads its `WorkStake` when the person decides, and
// adopts only if no work has been entered since (`workEnteredSince`).
// Called only by the session (`useWorkspaceSession`).
import { useRef, useState } from "react";
import type { MutableRefObject } from "react";

export type UnsavedChangesChoice = "save" | "discard" | "cancel";

/** What the prompt asks about: what the command does, and its verb for the buttons. */
export type UnsavedChangesRequest = {
  /** "Opening the saved project X" — the sentence's subject. */
  action: string;
  /** "open it" / "create it". */
  verb: string;
  /** What happens to the working model, when it is not replaced (quit, close). */
  consequence?: string;
};

/** Queued changes whose stored record the reopen will refuse to queue again, grouped by the
 * requeue rule's own words for the refusal (its reason and remedy). */
export type RefusedQueuedChanges = Readonly<{
  /** The requeue rule's refusal, as the reopen says it. */
  reason: string;
  count: number;
  /** Of `count`, those no save has written yet (a save still keeps their records). */
  unsaved: number;
}>;

/** Work entered in this window that is not yet part of the model, which a
 * quit, a close or a replacing open would discard. */
export type UnappliedWork = Readonly<{
  /** Run sheet rows showing entered values (or a cell being typed) that are neither queued nor
   * applied. No save keeps them; the sheet's Queue does. */
  runSheetRows: number;
  /** Applied run sheet rows with a value edited and not applied. No save keeps them, and the sheet
   * cannot queue them. */
  runSheetEditedRows: number;
  /** Queued changes no confirmed save has written that a save keeps as records to queue again. */
  queuedChanges: number;
  /** Queued changes the reopen will refuse to queue again (all reasons), at stake whether or not a
   * save wrote them; `refused` groups them by reason. */
  enterAgainChanges: number;
  /** Of `enterAgainChanges`, those no save has written yet. */
  enterAgainUnsaved: number;
  refused: readonly RefusedQueuedChanges[];
}>;

export const NO_UNAPPLIED_WORK: UnappliedWork = Object.freeze({ runSheetRows: 0, runSheetEditedRows: 0, queuedChanges: 0, enterAgainChanges: 0, enterAgainUnsaved: 0, refused: Object.freeze([]) as readonly RefusedQueuedChanges[] });

export function hasUnappliedWork(work: UnappliedWork): boolean {
  return work.runSheetRows > 0 || work.runSheetEditedRows > 0 || work.queuedChanges > 0 || work.enterAgainChanges > 0;
}

/** Whether a save would keep anything of what is at stake. */
export function saveKeepsSomething(edited: boolean, work: UnappliedWork): boolean {
  return edited || work.queuedChanges > 0 || work.enterAgainUnsaved > 0;
}

const plural = (count: number, noun: string) => `${count} ${noun}${count === 1 ? "" : "s"}`;
const pluralEdit = (count: number) => (count === 1 ? "1 edit to an applied run sheet row" : `${count} edits to applied run sheet rows`);
const list = (parts: readonly string[]) => (parts.length > 1 ? `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}` : parts.join(""));

/** "1 drafted run sheet row and 3 queued changes"; empty when there is none. */
export function unappliedWorkPhrase(work: UnappliedWork): string {
  const parts: string[] = [];
  if (work.runSheetRows > 0) parts.push(plural(work.runSheetRows, "drafted run sheet row"));
  if (work.runSheetEditedRows > 0) parts.push(pluralEdit(work.runSheetEditedRows));
  const queued = work.queuedChanges + work.enterAgainChanges;
  if (queued > 0) parts.push(plural(queued, "queued change"));
  return list(parts);
}

/** What the prompt says of queued changes no save has written that a save keeps to queue again. */
export function queuedChangesSentence(count: number): string {
  if (count <= 0) return "";
  const one = count === 1;
  return `${plural(count, "queued change")} ${one ? "is" : "are"} not saved. A save keeps ${one ? "it" : "them"} with the project as ${one ? "a record" : "records"} to queue again after reopening, not as part of the model.`;
}

/** What the prompt says of queued changes the reopen will refuse for one reason: one paragraph,
 * with the requeue rule's own reason and remedy, as the reopen will say them. */
export function refusedSentence(group: RefusedQueuedChanges): string {
  const one = group.count === 1;
  return `${plural(group.count, "queued change")} cannot be queued again after reopening; the reopen will say: “${group.reason}” A save keeps only ${one ? "its record" : "their records"}. Cancel to go back and apply ${one ? "it" : "them"}.`;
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

/** The prompt's sentences for the work at stake (not the model's edits), one per kind and reason. */
export function atStakeSentences(work: UnappliedWork): string[] {
  return [queuedChangesSentence(work.queuedChanges), ...work.refused.map(refusedSentence), draftedRowsSentence(work.runSheetRows), editedRowsSentence(work.runSheetEditedRows)].filter(Boolean);
}

/** The toolbar's one-line form of what is at stake ("1 queued change not saved · 1 drafted row not
 * queued"): whatever the prompt would ask about other than the model's edits, which the toolbar's
 * "Edited" says, each part true of its own work (a refused change may have been written as a record;
 * it is at stake because the reopen will not queue it). Its full text is `atStakeSentences`. Empty
 * when there is none. */
export function atStakeShort(work: UnappliedWork): string {
  const parts: string[] = [];
  if (work.queuedChanges > 0) parts.push(`${plural(work.queuedChanges, "queued change")} not saved`);
  if (work.enterAgainChanges > 0) parts.push(`${plural(work.enterAgainChanges, "queued change")} the reopen will refuse`);
  if (work.runSheetRows > 0) parts.push(`${plural(work.runSheetRows, "drafted row")} not queued`);
  if (work.runSheetEditedRows > 0) parts.push(`${plural(work.runSheetEditedRows, "applied-row edit")} not applied`);
  return parts.join(" · ");
}

/** What a write that reached the store wrote of the queued changes it carried: those its reply shows
 * stored (by content), by whether the reopen can queue them again; and those it does not show. */
export type SavedQueue = Readonly<{
  requeue: number;
  refused: readonly RefusedQueuedChanges[];
  unconfirmed: number;
}>;

/** What a landed save says of the work that is not part of the model. */
export function savedWorkSentence(saved: SavedQueue, work: UnappliedWork, withdrawn: readonly string[] = []): string {
  const parts: string[] = [];
  if (saved.requeue > 0) parts.push(`${plural(saved.requeue, "queued change")} saved with the project as ${saved.requeue === 1 ? "a record" : "records"} to queue again after reopening, not as part of the model.`);
  for (const group of saved.refused) {
    parts.push(`${plural(group.count, "queued change")} saved only as ${group.count === 1 ? "a record" : "records"} the reopen will refuse to queue again; it will say: “${group.reason}”`);
  }
  if (saved.unconfirmed > 0) parts.push(`${plural(saved.unconfirmed, "queued change")} not confirmed saved: the store's reply does not show ${saved.unconfirmed === 1 ? "it" : "them"} stored.`);
  if (withdrawn.length > 0) parts.push(withdrawnSentence(withdrawn));
  // What the save did not keep of the run sheet, in one sentence.
  const notKept: string[] = [];
  if (work.runSheetRows > 0) {
    const one = work.runSheetRows === 1;
    notKept.push(`${plural(work.runSheetRows, "drafted run sheet row")} (queue ${one ? "it" : "them"} to keep ${one ? "it" : "them"})`);
  }
  if (work.runSheetEditedRows > 0) notKept.push(`${pluralEdit(work.runSheetEditedRows)} (the sheet cannot queue ${work.runSheetEditedRows === 1 ? "it" : "them"})`);
  if (notKept.length) parts.push(`Not in this save: ${list(notKept)}.`);
  return parts.length ? ` ${parts.join(" ")}` : "";
}

/** Queued batches withdrawn when the project was saved as a new project (they bind the old project's model). */
export function withdrawnSentence(batchIds: readonly string[]): string {
  if (batchIds.length === 0) return "";
  const one = batchIds.length === 1;
  return `Withdrawn when the project was saved as a new project: queued batch${one ? "" : "es"} ${list(batchIds)}, prepared on the old project's model; prepare ${one ? "it" : "them"} again.`;
}

export type UnsavedChangesPromptState = UnsavedChangesRequest & {
  /** The model has edits no save holds. */
  edited: boolean;
  /** Work entered and not applied, as it stands now. */
  unapplied: UnappliedWork;
  /** Where focus was when the prompt opened; it returns there on close. */
  opener: HTMLElement | null;
  choose: (choice: UnsavedChangesChoice) => void;
};

/** `proceed`: nothing at stake, Discard, or Save first and the save landed and kept it.
 * `cancelled`: Cancel. `not-saved`: Save first did not land. `entered-during-save`: Save first
 * landed, but work was entered while it ran (kept; nothing is closed or replaced).
 * `not-confirmed`: Save first landed, but its reply did not confirm what it was to keep (the
 * model's edits, the queued changes), so that work stays at stake and nothing is closed or replaced.
 * `busy`: another project operation or prompt owns the session, so no prompt was shown. */
export type UnsavedChangesOutcome = "proceed" | "cancelled" | "not-saved" | "entered-during-save" | "not-confirmed" | "busy";

/** What was at stake when the person decided: the working model (as the session identifies it
 * across a rename), whether it had unsaved edits, the queued changes at stake (by content, each
 * occurrence counted) and the run sheet's entered work. */
export type WorkStake = Readonly<{
  model: unknown;
  edited: boolean;
  queued: readonly string[];
  sheet: ReadonlySet<string>;
}>;

function occurrences(items: readonly string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const item of items) counts.set(item, (counts.get(item) ?? 0) + 1);
  return counts;
}

/** Whether work has been entered since `decided`: a model edit, a queued change, or run sheet work
 * (a committed value or a cell being typed) that was not at stake then. Removing work is not
 * entering it, and a sheet update that enters no value changes no fingerprint. */
export function workEnteredSince(decided: WorkStake, now: WorkStake): boolean {
  if (now.edited && now.model !== decided.model) return true;
  const before = occurrences(decided.queued);
  for (const [record, count] of occurrences(now.queued)) if (count > (before.get(record) ?? 0)) return true;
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

/** Why a guarded command did not go ahead. `kept` is what is at stake as the sentence is said (the
 * model's unsaved edits, the work not in the model): the sentence names only what is true of it, and
 * without it names only the working model. */
export function unsavedChangesRefusal(outcome: Exclude<UnsavedChangesOutcome, "proceed">, refused: string, kept: { edited: boolean; unapplied: UnappliedWork } = { edited: false, unapplied: NO_UNAPPLIED_WORK }): string {
  if (outcome === "busy") return `${refused}: ${PROJECT_SESSION_BUSY}`;
  if (outcome === "entered-during-save") return `${refused}: work was entered while the save ran. It was kept, and nothing was closed or replaced.`;
  const work = unappliedWorkPhrase(kept.unapplied);
  const what = kept.edited
    ? `the working model and its unsaved edits${work ? `, and ${work},` : ""} were kept.`
    : work ? `the working model and ${work} were kept.` : "the working model was kept.";
  if (outcome === "cancelled") return `${refused}: ${what}`;
  if (outcome === "not-confirmed") return `${refused}: the save's reply did not confirm everything it was to keep, so ${what}`;
  return `${refused}: the local project was not saved, so ${what}`;
}

/** A replacing command that did not adopt because work was entered while it ran. */
export function workEnteredRefusal(refused: string, whileWhat: string): string {
  return `${refused}: work was entered while ${whileWhat}. The working model and that work were kept.`;
}

type OpenPrompt = UnsavedChangesRequest & { opener: HTMLElement | null; choose: (choice: UnsavedChangesChoice) => void };

export function useUnsavedChangesGuard(deps: {
  /** The session's `modelEdited`, read when a command starts. */
  modelEditedRef: MutableRefObject<boolean>;
  /** Takes the shared modal hold while the prompt is open (`modalHolds.ts`). */
  holdModal: () => () => void;
  /** True while another project operation or prompt owns the session: the
   * guard then shows no prompt (one prompt at a time). */
  projectSessionBusy: () => boolean;
  /** Save Local Project's flow: null when no save landed; `verified` when the store's reply
   * confirmed everything the save was to keep (the model's edits and the queued changes). */
  saveLocalProject: () => Promise<{ verified: boolean } | null>;
  /** The work entered and not yet applied, as it stands now. */
  unappliedWork?: () => UnappliedWork;
  /** What is at stake now (`WorkStake`). */
  captureStake: () => WorkStake;
}) {
  const [openPrompt, setOpenPrompt] = useState<OpenPrompt | null>(null);
  const [, setShown] = useState(0);
  const depsRef = useRef(deps);
  depsRef.current = deps;
  // The stake the prompt's text was last rendered from: a press is taken only for what it showed.
  const displayedStake = useRef<WorkStake | null>(null);

  const unapplied = () => depsRef.current.unappliedWork?.() ?? NO_UNAPPLIED_WORK;

  // The prompt shows what is at stake as it stands: every render of the session recomputes it, so
  // work that arrives while it is open (a proposal the agent registers, a value entered) is shown.
  let unsavedChangesPrompt: UnsavedChangesPromptState | null = null;
  if (openPrompt) {
    unsavedChangesPrompt = { ...openPrompt, edited: deps.modelEditedRef.current, unapplied: unapplied() };
    displayedStake.current = deps.captureStake();
  }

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
    const { choice, stake } = await new Promise<{ choice: UnsavedChangesChoice; stake: WorkStake }>((resolve) => {
      const release = depsRef.current.holdModal();
      // Captured before the workspace turns inert, which drops its focus.
      const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      displayedStake.current = depsRef.current.captureStake();
      setOpenPrompt({
        ...request,
        opener,
        choose: (picked) => {
          const now = depsRef.current.captureStake();
          // An answer is taken only for what the prompt showed: with work at stake that it did not
          // show (it arrived after its last render), the prompt shows it and stays open. Cancel
          // discards nothing, so it is always taken.
          if (picked !== "cancel" && displayedStake.current && workEnteredSince(displayedStake.current, now)) {
            setShown((value) => value + 1);
            return;
          }
          release();
          setOpenPrompt(null);
          displayedStake.current = null;
          resolve({ choice: picked, stake: now });
        }
      });
    });
    if (choice === "cancel") return { outcome: "cancelled", stake };
    if (choice === "discard") return { outcome: "proceed", stake };
    const landed = await depsRef.current.saveLocalProject();
    if (!landed) return { outcome: "not-saved", stake };
    // Read again once the save has landed: the workspace accepted input while it ran.
    if (enteredSince(stake)) return { outcome: "entered-during-save", stake };
    // Decided from the save's own result, not from state set on render: a reply that did not confirm
    // what the save was to keep (the model's edits included) keeps that work at stake.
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
