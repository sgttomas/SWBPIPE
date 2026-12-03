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
// of the model (`UnappliedWork`). Rule 1: every queued change is asked about
// for as long as it is queued, whatever an earlier save wrote; nothing
// remembered of earlier writes takes one out. A save writes it as a stored
// record; after a reopen it is queued again by the rule requeue applies
// (`storedRecordRequeue.ts`). A record that rule will refuse is named with the
// rule's own reason and remedy. Run sheet rows drafted (or a cell being typed)
// and edits to applied rows are kept by no save.
// Rule 2: while a change is still being added to the queue (a hand-over,
// `handOvers.ts`) a replacing command does not start, and Quit gets the
// quit-while-busy question.
// The prompt shows what is at stake as it stands while it is open, and an answer is
// taken only for what it showed: a press made while work it did not show is at
// stake is not taken; the prompt shows that work and stays open.
// A replacing command reads its `WorkStake` when the person decides, and
// adopts only if no work has been entered since (`workEnteredSince`).
// Called only by the session (`useWorkspaceSession`).
import { useEffect, useRef, useState } from "react";
import type { MutableRefObject } from "react";
import { cancelled, notDone, unconfirmed, type ProjectOutcome } from "../workspace/projectOutcome";
import { RAW_BODY_REQUIRED, carrying, checkSentence, copyUnconfirmed, fromService, notAllConfirmed, projectUnconfirmed, type GuardedCommand, type Said, type UnconfirmedWrite } from "../workspace/outcomeWords";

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
  /** What the records can do now, by the operation engine's last word on them: applied (it passed), not
   * as they stand (it refused them), or not yet known (not checked). The prompt's remedy follows it. */
  standing?: EngineStanding;
}>;

/** The operation engine's last word on a queued change: "passed", "refused", or "unknown" (not checked). */
export type EngineStanding = "passed" | "refused" | "unknown";

/** Work entered in this window that is not yet part of the model, which a
 * quit, a close or a replacing open would discard. */
export type UnappliedWork = Readonly<{
  /** Run sheet rows showing entered values (or a cell being typed) that are neither queued nor
   * applied. No save keeps them; the sheet's Queue does. */
  runSheetRows: number;
  /** Applied run sheet rows with a value edited and not applied. No save keeps them, and the sheet
   * cannot queue them. */
  runSheetEditedRows: number;
  /** Queued changes (not in the model), which a save keeps as records to queue again. */
  queuedChanges: number;
  /** Queued changes the reopen will refuse to queue again (all reasons); `refused` groups them by
   * reason. */
  enterAgainChanges: number;
  refused: readonly RefusedQueuedChanges[];
}>;

export const NO_UNAPPLIED_WORK: UnappliedWork = Object.freeze({ runSheetRows: 0, runSheetEditedRows: 0, queuedChanges: 0, enterAgainChanges: 0, refused: Object.freeze([]) as readonly RefusedQueuedChanges[] });

export function hasUnappliedWork(work: UnappliedWork): boolean {
  return work.runSheetRows > 0 || work.runSheetEditedRows > 0 || work.queuedChanges > 0 || work.enterAgainChanges > 0;
}

/** Whether a save would keep anything of what is at stake. */
export function saveKeepsSomething(edited: boolean, work: UnappliedWork): boolean {
  return edited || work.queuedChanges > 0 || work.enterAgainChanges > 0;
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

/** What the prompt says of queued changes (Agent 0's words). `cannotSave`: the window can no longer save (DEL-07-07, round
 * one's B1), so nothing is said of what a save would keep. */
export function queuedChangesSentence(count: number, cannotSave = false): string {
  if (count <= 0) return "";
  const one = count === 1;
  const what = `${plural(count, "queued change")} ${one ? "is" : "are"} not in the model.`;
  return cannotSave ? what : `${what} A save keeps ${one ? "it" : "them"} with the project as ${one ? "a record" : "records"} to queue again after reopening.`;
}

/** What the prompt's third button gives up, where a save is offered: said in its own paragraph. */
export function withoutSavingSentence(edited: boolean, work: UnappliedWork): string {
  const lost = [edited ? "the model's unsaved edits" : "", work.runSheetRows + work.runSheetEditedRows > 0 ? "the run sheet's work" : ""].filter(Boolean);
  const queued = work.queuedChanges + work.enterAgainChanges > 0;
  const lostPart = lost.length ? `${list(lost)} ${lost.length === 1 && !lost[0].endsWith("edits") ? "is" : "are"} lost` : "";
  const queuedPart = queued ? "queued changes are kept only as far as an earlier save wrote them" : "";
  const parts = [lostPart, queuedPart].filter(Boolean);
  return parts.length ? `Without saving, ${parts.join(", and ")}.` : "";
}

/** What the prompt says of queued changes the reopen will refuse for one reason: one paragraph,
 * with the requeue rule's own reason and remedy, as the reopen will say them. In a question (`inQuestion`),
 * what Cancel lets the person do follows what the records can do (`standing`): apply them only where the
 * operation engine passed them. Outside a question (the toolbar's text) no Cancel is named. Not said in a window that can
 * no longer save (`queuedStakeSentences`). */
export function refusedSentence(group: RefusedQueuedChanges, inQuestion = true): string {
  const one = group.count === 1;
  const it = one ? "it" : "them";
  const remedy = !inQuestion ? ""
    : group.standing === "passed" ? ` Cancel to go back and apply ${it}.`
    : group.standing === "refused" ? ` Cancel to go back to ${it} in the review queue; the operation engine refuses ${it} as ${one ? "it stands" : "they stand"}, so correct or remove ${it} there.`
    : ` Cancel to go back to ${it} in the review queue and validate ${it} there.`;
  return `${plural(group.count, "queued change")} cannot be queued again after reopening; the reopen will say: “${group.reason}” A save keeps only ${one ? "its record" : "their records"}.${remedy}`;
}

/** What the prompt says of drafted run sheet rows; empty when there is none. Outside a question (the
 * toolbar's text) no Cancel is named. `cannotSave` (round one's B1, Agent 0's words): a window that can no longer write
 * cannot queue them either. */
export function draftedRowsSentence(count: number, inQuestion = true, cannotSave = false): string {
  if (count <= 0) return "";
  const one = count === 1;
  if (cannotSave) return `${plural(count, "drafted run sheet row")} ${one ? "is" : "are"} not queued, and cannot be queued in this window.`;
  return `${plural(count, "drafted run sheet row")} ${one ? "is" : "are"} not queued, so no save keeps ${one ? "it" : "them"}.${inQuestion ? ` Cancel to go back and queue ${one ? "it" : "them"}.` : ""}`;
}

/** What the prompt says of applied run sheet rows with an edit not applied; empty when there is none. `cannotSave` (round
 * one's B1, Agent 0): nothing is said of a save. */
export function editedRowsSentence(count: number, cannotSave = false): string {
  if (count <= 0) return "";
  const one = count === 1;
  const what = `${count === 1 ? "1 applied run sheet row has an edit" : `${count} applied run sheet rows have edits`} not applied. The sheet cannot queue ${one ? "it" : "them"}`;
  return cannotSave ? `${what}.` : `${what}, so no save keeps ${one ? "it" : "them"}.`;
}

/** What the prompt and the toolbar's text say of queued changes: the queued sentence, then one paragraph per reason the
 * reopen will refuse. `cannotSave` (DEL-07-07, PR 689 round two's S3, Agent 0): no save is offered and no remedy can be
 * carried out, so no paragraph is said of the refused groups, and the queued sentence's count includes their changes. */
export function queuedStakeSentences(work: UnappliedWork, inQuestion = true, cannotSave = false): { queued: string; refused: string[] } {
  if (cannotSave) return { queued: queuedChangesSentence(work.queuedChanges + work.enterAgainChanges, true), refused: [] };
  return { queued: queuedChangesSentence(work.queuedChanges), refused: work.refused.map((group) => refusedSentence(group, inQuestion)) };
}

/** The sentences for the work at stake (not the model's edits), one per kind and reason: the prompt's
 * (`inQuestion`, the default), or, for the toolbar's text with no question open, without any Cancel. `cannotSave`: in a
 * window that can no longer save, the prompt's sentences for that state (DEL-07-07). */
export function atStakeSentences(work: UnappliedWork, inQuestion = true, cannotSave = false): string[] {
  const { queued, refused } = queuedStakeSentences(work, inQuestion, cannotSave);
  return [queued, ...refused, draftedRowsSentence(work.runSheetRows, inQuestion, cannotSave), editedRowsSentence(work.runSheetEditedRows, cannotSave)].filter(Boolean);
}

/** The toolbar's one-line form of what is at stake ("2 queued changes not in the model · 1 drafted row
 * not queued"): whatever the prompt would ask about other than the model's edits, which the toolbar's
 * "Edited" says, for as long as it is so. Its full text is `atStakeSentences`. Empty when there is none. */
export function atStakeShort(work: UnappliedWork): string {
  const parts: string[] = [];
  const queued = work.queuedChanges + work.enterAgainChanges;
  // Rule 1's words, whole: what the reopen will refuse is said in the note's full text, the prompt and the save.
  if (queued > 0) parts.push(`${plural(queued, "queued change")} not in the model`);
  if (work.runSheetRows > 0) parts.push(`${plural(work.runSheetRows, "drafted row")} not queued`);
  if (work.runSheetEditedRows > 0) parts.push(`${plural(work.runSheetEditedRows, "applied-row edit")} not applied`);
  return parts.join(" · ");
}

/** What a write that reached the store wrote of the queued changes it carried, by whether the reopen can queue them
 * again. Said only of a write whose reply is its own, so every change it carried is stored (PR 644: a reply that is not
 * the write's own ends in the third class, and the sentence for changes "not confirmed saved" was removed). */
export type SavedQueue = Readonly<{
  requeue: number;
  refused: readonly RefusedQueuedChanges[];
}>;

/** What a landed save says of the work that is not part of the model. */
export function savedWorkSentence(saved: SavedQueue, work: UnappliedWork, withdrawn: readonly string[] = []): string {
  const parts: string[] = [];
  if (saved.requeue > 0) parts.push(`${plural(saved.requeue, "queued change")} saved with the project as ${saved.requeue === 1 ? "a record" : "records"} to queue again after reopening, not as part of the model.`);
  for (const group of saved.refused) {
    parts.push(`${plural(group.count, "queued change")} saved only as ${group.count === 1 ? "a record" : "records"} the reopen will refuse to queue again; it will say: “${group.reason}”`);
  }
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

/** Queued batches withdrawn when the project was saved as a new project (they bind the old project's model). `cannotSave`
 * (DEL-07-07, PR 689 round two, Agent 0): a window that can no longer write cannot prepare them again, so that clause is
 * not said. */
export function withdrawnSentence(batchIds: readonly string[], cannotSave = false): string {
  if (batchIds.length === 0) return "";
  const one = batchIds.length === 1;
  const what = `Withdrawn when the project was saved as a new project: queued batch${one ? "" : "es"} ${list(batchIds)}, prepared on the old project's model`;
  return cannotSave ? `${what}.` : `${what}; prepare ${one ? "it" : "them"} again.`;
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
 * `busy`: another project operation or prompt owns the session, so no prompt was shown.
 * `hand-over`: a change is still being added to the review queue (rule 2), so nothing started.
 * `entered-while-asked`: a change was submitted while the question was open; it waits at the gate (C1) and
 * is queued once the question closes, so the command does not go on (nothing entered is lost unsaid). */
export type UnsavedChangesOutcome = "proceed" | "cancelled" | "not-saved" | "entered-during-save" | "entered-while-asked" | "not-confirmed" | "not-kept" | "busy" | "hand-over";

/** What Save first's save allows (C5, the session's `saveContinuation`): go on, or why not. `not-kept`: the
 * write did not carry everything at stake when the person chose Save (a copy withdrew a batch), said in
 * `detail`. */
/** `opened`: the project the window is on after the save, where it is not the one the command was chosen on (a copy
 * the save took up), named in the refusal (repair e). */
/** `written` (DEL-07-11 REQ-011), on a save that did not confirm: what the save left in the store, which decides the
 * outcome's kind (a value, never the words): a write in place or a copy whose reply could not be verified, or a copy
 * whose reply verified and that this window did not take up. */
export type SaveWritten = "in-place-unverified" | "copy-unverified" | "copy-verified";
/** `copy`: the copy a Save first wrote or sent and did not take up, by the name and id it asked for (the words name it). */
export type SaveContinuation = { proceed: true } | { proceed: false; outcome: "not-saved" | "entered-during-save" | "not-confirmed" | "not-kept"; detail?: string; opened?: string; written?: SaveWritten; copy?: Readonly<{ name: string; id: string; sentAt: number; entered?: boolean }> };

/** What was at stake when the person decided: the working model (as the session identifies it
 * across a rename), whether it had unsaved edits, the queued changes at stake (by registration: each
 * single change's queue id and each batch member's registration key, C4) and the run sheet's entered work. */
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
/** `held`: the tickets of the submissions waiting at the gate when the person chose (D, round four): the refusal of a
 * command stopped for them says what became of these, and of nothing else. `savedFirst`: the command goes on after the
 * person's Save first, whose save returned confirmed (PR 689's final repair: New Blank says it, as the handoff does). */
export type UnsavedChangesDecision = Readonly<{ outcome: UnsavedChangesOutcome; stake: WorkStake; detail?: string; opened?: string; held?: readonly number[]; written?: SaveWritten; copy?: Readonly<{ name: string; id: string; sentAt: number; entered?: boolean }>; savedFirst?: true }>;

/** `dismissed`: the question closed without the person's choice (the operation ended, or another prompt took the window). */
export type QuitWhileBusyChoice = "wait" | "quit" | "dismissed";

/** What the busy-quit prompt asks about. */
export type QuitWhileBusyRequest = {
  /** "quit" / "close the window". */
  verb: string;
  /** What is still running: "The save you chose before quitting" … */
  running: string;
  /** The question's title, where it is not "A project operation is still running". */
  title?: string;
  /** Its sentence, where it is not "<running> has not finished. …". */
  detail?: string;
};

export const HAND_OVER_TITLE = "A change is still being added to the review queue or applied to the working model";

/** "quitting" / "closing the window": the verb's -ing form for the questions' sentences. */
const again = (verb: string) => (verb === "quit" ? "quitting" : "closing the window");

/** The quit-while-busy question while a change is still being added to the review queue (rule 2). It
 * promises only what completion does: the question closes, and asking again asks about the change. */
export function handOverQuitRequest(verb: string): QuitWhileBusyRequest {
  return { verb, running: "Adding a change to the review queue or applying it to the working model", title: HAND_OVER_TITLE, detail: `It is not in the queue or the model yet. If you keep waiting, this question closes once it is, or once it is refused, and ${again(verb)} again asks about what is at stake then. If you ${verb} now, it is not added or applied, and work not saved is lost.` };
}

/** What a project operation is, for the words of the question asked while it runs (b). */
export type ProjectOperationKind = "save" | "create" | "open" | "export" | "list" | "history" | "operation";

/** The quit-while-busy question while a project operation runs, in words of that operation: the question
 * closes when it ends (and asking again asks about what is at stake then). */
export function projectOperationQuitRequest(kind: ProjectOperationKind, verb: string, waiting = false): QuitWhileBusyRequest {
  const words: Record<ProjectOperationKind, { title: string; running: string; now: string }> = {
    save: { title: "A save of the local project is still running", running: "The save", now: "the save may not finish" },
    create: { title: "A new local project is still being saved", running: "The save", now: "the save may not finish" },
    open: { title: "A project is still being opened", running: "The open", now: "the open stops" },
    export: { title: "A file is still being written", running: "The file", now: "the file may not be written" },
    list: { title: "The local projects are still being listed", running: "The list", now: "the list is not shown" },
    history: { title: "A saved state or run is still being read or written", running: "It", now: "it may not finish" },
    operation: { title: "A project operation is still running", running: "It", now: "it may not finish" }
  };
  const { title, running, now } = words[kind];
  // C2: an operation whose reply never comes keeps a submitted change waiting; the question says so, and that
  // quitting is the way out of the wait, at the cost of that change.
  const held = waiting ? ` A change submitted while it runs is waiting to be added to the review queue; if you ${verb} now, it is not added.` : "";
  return { verb, running, title, detail: `${running} has not finished.${held} If you keep waiting, this question closes when it ends, and ${again(verb)} again asks about what is at stake then. If you ${verb} now, ${now}, and work not saved is lost.` };
}

/** The question for a repeated quit while the save chosen for the first is running: completion goes on
 * with the first quit when the save kept everything at stake, or says why not. */
export function chosenSaveQuitRequest(verb: string): QuitWhileBusyRequest {
  return { verb, running: "The save you chose", title: "The save you chose is still running", detail: `If you keep waiting, ${again(verb)} goes on once the save has kept everything at stake; if it does not, this question closes and the window says why. If you ${verb} now, the save may not finish, and work not saved is lost.` };
}

export type QuitWhileBusyPromptState = QuitWhileBusyRequest & {
  opener: HTMLElement | null;
  choose: (choice: QuitWhileBusyChoice) => void;
};

export const PROJECT_SESSION_BUSY = "another project operation or prompt is in progress; nothing was replaced.";
export const HAND_OVER_BUSY = "a change is still being added to the review queue or applied to the working model; nothing was replaced. Try again once it is in the queue or the model.";

/** Why a guarded command did not go ahead. `kept` is what is at stake as the sentence is said (the
 * model's unsaved edits, the work not in the model): the sentence names only what is true of it, and
 * without it names only the working model. */
export function unsavedChangesRefusal(outcome: Exclude<UnsavedChangesOutcome, "proceed">, refused: string, kept: { edited: boolean; unapplied: UnappliedWork } = { edited: false, unapplied: NO_UNAPPLIED_WORK }, detail?: string, opened?: string): string {
  if (outcome === "busy") return `${refused}: ${PROJECT_SESSION_BUSY}`;
  if (outcome === "hand-over") return `${refused}: ${HAND_OVER_BUSY}`;
  if (outcome === "entered-during-save") return `${refused}: ${ENTERED_WHILE_SAVING}. It was kept, and nothing was closed or replaced.`;
  if (outcome === "entered-while-asked") return enteredWhileAskedRefusal(refused, "waiting");
  const work = unappliedWorkPhrase(kept.unapplied);
  const what = kept.edited
    ? `the working model and its unsaved edits${work ? `, and ${work},` : ""} were kept.`
    : work ? `the working model and ${work} were kept.` : "the working model was kept.";
  if (outcome === "cancelled") return `${refused}: ${what}`;
  // A save whose reply could not be verified (`detail`): the store may hold it, so it is said as not confirmed (repair e).
  if (outcome === "not-confirmed" && detail) return `${refused}: ${detail}. Nothing was closed or replaced, and ${what}`;
  if (outcome === "not-confirmed") return `${refused}: the save's reply did not confirm everything it was to keep, so ${what}`;
  // A copy the save took up: the window is on it now, and the sentence names it (C, repair e).
  if (outcome === "not-kept" && opened) return `${refused}: ${detail ?? "the save did not keep everything that was at stake"}; nothing was closed. The window is now on the saved copy, ${opened}, and ${what}`;
  if (outcome === "not-kept") return `${refused}: ${detail ?? "the save did not keep everything that was at stake"}; nothing was closed or replaced, and ${what}`;
  return `${refused}: the local project was not saved, so ${what}`;
}

/** DEL-07-11 REQ-011: how a person sees whether an unconfirmed write is in the store. A write in place: the store's
 * listing (File > Open Local Project…, which lists the store each time it opens) says when the project was last saved. */
export const CHECK_LAST_SAVED = "To see whether it does, open File > Open Local Project… and read when this project was last saved.";
/** A blank or a copy, under an id of its own: it is listed there, or not. */
/** The guard's words for work entered while its Save first ran (also beside a copy's possible write, round two's
 * finding 9). */
export const ENTERED_WHILE_SAVING = "work was entered while the save ran";
export const LOOK_FOR_IT = "To see whether it does, use File > Open Local Project… to look for it.";

/** DEL-07-11 REQ-011: a guarded command that did not go ahead, its words and kind together, from the guard's outcome
 * and what its save left (values, never the words). The person's Cancel is cancelled; a save-first whose reply did not
 * confirm is unconfirmed, unless the copy it wrote verified (then the command is not done); every other is not done. A
 * write in place says how to read whether the store holds it, a copy how to look for it; each after the words that
 * the store may hold it (Agent 0), which a save's `detail` already says and which are then not said twice. A reply
 * that did not confirm everything (no write named) has no antecedent for either, and none is added.
 *
 * The message is the guard's own sentence (the project line's, word for word); the band's words come from the words
 * module (Agent 0's form): `command` names what did not happen (rule 5), and `saveFirst`, the Save first's own refusal
 * where it made one, is carried by a not-saved refusal (its code, and its first line and sentence behind Details). */
export function guardRefusalOutcome(
  outcome: Exclude<UnsavedChangesOutcome, "proceed">,
  refused: string,
  kept: { edited: boolean; unapplied: UnappliedWork },
  decision: { detail?: string; opened?: string; written?: SaveWritten; copy?: Readonly<{ name: string; id: string; sentAt: number; entered?: boolean }> } = {},
  command: GuardedCommand = "quit",
  saveFirst: { lead: string | null; said: Said; message: string } | null = null
): ProjectOutcome {
  const { detail, opened, written, copy } = decision;
  const words = unsavedChangesRefusal(outcome, refused, kept, detail, opened);
  const own = () => fromService(words, [refused]);
  switch (outcome) {
    case "cancelled": return cancelled(words);
    case "not-confirmed": {
      if (written === "copy-verified") return notDone(words, own());
      // The commit 10 repair (both readers, Agent 0: repaired where the statement is built): the Save first's own
      // sentence, its code (whatever it is) and its Details stay with the guarded command's statement.
      const save = (message: string): UnconfirmedWrite => ({ message, failure: saveFirst?.message ?? null, code: saveFirst?.said.code ?? null, also: saveFirst?.said.details ?? [] });
      // The wording piece's ninth commit (Agent 0): a Save first refused INGRESS-RAW-BODY-REQUIRED. The window can no
      // longer save, so the guard's sentence carries the native refusal's own sentence in place of the save's
      // after-dispatch detail, and says nothing of a next save or of how to check in this window.
      if (saveFirst?.said.code === RAW_BODY_REQUIRED && (written === "in-place-unverified" || written === "copy-unverified")) {
        const native = saveFirst.message.replace(/\.$/, "");
        const message = unsavedChangesRefusal(outcome, refused, kept, written === "copy-unverified" && copy
          ? `${native}; a copy was sent to be saved as a new local project, "${copy.name}" (${copy.id}), and the store may hold it${copy.entered ? `; ${ENTERED_WHILE_SAVING}` : ""}`
          : native);
        return unconfirmed(message, written === "copy-unverified" && copy ? copyUnconfirmed(copy.name, { ...save(message), sentAt: copy.sentAt }, command) : projectUnconfirmed(save(message), command));
      }
      if (written === "in-place-unverified") {
        const message = `${words}${detail ? "" : " The store may hold this save."} ${CHECK_LAST_SAVED}`;
        return unconfirmed(message, projectUnconfirmed(save(message), command));
      }
      if (written === "copy-unverified") {
        // A copy's check is by its name and save time (Agent 0): the source and the copy share their name.
        const message = `${words}${detail ? "" : " The store may hold this copy."} ${copy ? checkSentence(copy.name, copy.sentAt) : LOOK_FOR_IT}`;
        return unconfirmed(message, copy ? copyUnconfirmed(copy.name, { ...save(message), sentAt: copy.sentAt }, command) : projectUnconfirmed(save(message), command));
      }
      return unconfirmed(words, notAllConfirmed(command, words));
    }
    case "not-saved": {
      if (!saveFirst || saveFirst.lead !== "Not saved") return notDone(words, own());
      // B13 (Agent 0): the Save first's refusal, carried: its code at the end of the line, its first line and its own
      // sentence behind Details, with the rest of its Details whole (PR 689's final repair, item 2: a renamed copy's id).
      const base = own();
      const first = saveFirst.said.line ? `${saveFirst.lead ?? ""}${saveFirst.lead ? ": " : ""}${saveFirst.said.line}` : saveFirst.lead ?? "";
      return notDone(words, carrying(base, saveFirst.said.code, [first, saveFirst.message, ...saveFirst.said.details.filter((item) => item !== saveFirst.message), words]));
    }
    case "entered-during-save": case "entered-while-asked": case "not-kept": case "busy": case "hand-over":
      return notDone(words, own());
  }
}

/** Repair e: a command stopped for a change submitted while its question was open. The change waits at the gate
 * when the command stops (`waiting`); once it has been handed over, the sentence says what became of it: added to
 * the review queue, or not (its reason is said beside the queue). Never "added" before it was. */
export function enteredWhileAskedRefusal(refused: string, held: "waiting" | "added" | "not-added"): string {
  const what = held === "waiting" ? "It is waiting to be added to the review queue"
    : held === "added" ? "It was added to the review queue"
    : "It was not added to the review queue; Review changes says why";
  return `${refused}: a change was submitted while the question was open. ${what}, and nothing was closed or replaced.`;
}

/** A replacing command that did not adopt because work was entered while it ran. */
export function workEnteredRefusal(refused: string, whileWhat: string): string {
  return `${refused}: work was entered while ${whileWhat}. The working model and that work were kept.`;
}

type OpenPrompt = UnsavedChangesRequest & { opener: HTMLElement | null; choose: (choice: UnsavedChangesChoice) => void };

/** What is in hand now (repair a): the model's unsaved edits, the work entered and not in the model (the queue's
 * registrations, the run sheet's work), a change being handed over, and a submission waiting at the closed gate.
 * Read through `workInHand` only, by every entry (a replacing command, Quit and window close, a reload) and every
 * adoption (`enteredSince`); guardWorkInHand's scan fails on a second reader. */
export type WorkInHand = Readonly<{ edited: boolean; unapplied: UnappliedWork; handOver: boolean; waiting: boolean }>;

export function useUnsavedChangesGuard(deps: {
  /** The session's `modelEdited`, read when a command starts. */
  modelEditedRef: MutableRefObject<boolean>;
  /** Takes the shared modal hold while the prompt is open (`modalHolds.ts`). */
  holdModal: () => () => void;
  /** True while another project operation or prompt owns the session: the
   * guard then shows no prompt (one prompt at a time). */
  projectSessionBusy: () => boolean;
  /** Save Local Project's flow, then the one decision whether its continuation goes on (C5): given the
   * stake when the person chose Save. */
  saveLocalProject: (stake: WorkStake) => Promise<SaveContinuation>;
  /** The work entered and not yet applied, as it stands now. */
  unappliedWork?: () => UnappliedWork;
  /** What is at stake now (`WorkStake`). */
  captureStake: () => WorkStake;
  /** A change is still being added to the review queue (rule 2, `handOvers.ts`). */
  handOverInProgress?: () => boolean;
  /** A submission waits at the closed gate (C1): entered work not yet in the queue. */
  submissionWaiting?: () => boolean;
  /** D: the tickets of the submissions waiting at the gate now, and their outcomes once handed over. */
  heldTickets?: () => readonly number[];
  settleHeld?: (tickets: readonly number[]) => Promise<boolean[]>;
  /** Keeps the hand-over gate closed while a question is being decided: from the prompt's opening
   * until the command it decided has begun its own operation (rule 2). */
  holdGate?: () => () => void;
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
    const work = workInHand();
    unsavedChangesPrompt = { ...openPrompt, edited: work.edited, unapplied: work.unapplied };
    displayedStake.current = deps.captureStake();
  }

  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  /** Repair e: once a change submitted while a question was open has been handed over (nothing on its way), whether
   * it was added to the queue since `stake`; null if the session ended first. Read through `workInHand`. */
  async function heldSettled(held: readonly number[]): Promise<boolean | null> {
    // D (round four): the held submissions' own outcomes, read from their tickets; work entered meanwhile by anything
    // else is not theirs (reader E's finding 5).
    const settle = depsRef.current.settleHeld;
    if (!settle || held.length === 0) return null;
    const credited = await settle(held);
    if (!mounted.current) return null;
    return credited.every(Boolean);
  }

  /** The one predicate of work in hand (repair a): every entry and every adoption reads it, and nothing else. */
  function workInHand(): WorkInHand {
    return {
      edited: depsRef.current.modelEditedRef.current,
      unapplied: unapplied(),
      handOver: Boolean(depsRef.current.handOverInProgress?.()),
      waiting: Boolean(depsRef.current.submissionWaiting?.())
    };
  }
  /** A change on its way: being handed over, or waiting at the gate to begin. */
  const onItsWay = (work: WorkInHand) => work.handOver || work.waiting;

  /** True when a model-replacing command must ask first (or answer that a change is on its way). Read
   * synchronously, so a command without anything in hand starts exactly as it did before. */
  function replacingNeedsConfirmation(): boolean {
    const work = workInHand();
    return onItsWay(work) || work.edited || hasUnappliedWork(work.unapplied);
  }

  /** Whether work has been entered since the person decided (`stake`), or a change is on its way: a replacing
   * command reads this at its adoption, and adopts only when neither (C2). */
  function enteredSince(stake: WorkStake): boolean {
    return workEnteredSince(stake, depsRef.current.captureStake()) || onItsWay(workInHand());
  }

  async function confirmReplacingEdits(request: UnsavedChangesRequest): Promise<UnsavedChangesDecision> {
    // Rule 2: a change on its way (handed over, or waiting at the gate) makes the session busy, whatever else is at
    // stake. A waiting one is answered at once, with no question: a question would keep closed the gate it waits at.
    if (onItsWay(workInHand())) return { outcome: "hand-over", stake: depsRef.current.captureStake() };
    const needed = replacingNeedsConfirmation();
    if (needed && depsRef.current.projectSessionBusy()) return { outcome: "busy", stake: depsRef.current.captureStake() };
    // C2: the command owns the gate from its press, in every branch (the clean one too): nothing is handed
    // over from here until the command has taken its own operation. The hold is taken synchronously in the
    // press's turn and released a task after the decision returns, by when the command has taken its
    // operation in the continuation of this await (or has stopped).
    const releaseGate = depsRef.current.holdGate?.() ?? (() => {});
    try {
      if (!needed) return { outcome: "proceed", stake: depsRef.current.captureStake() };
      return await decide(request);
    } finally {
      setTimeout(releaseGate, 0);
    }
  }

  async function decide(request: UnsavedChangesRequest): Promise<UnsavedChangesDecision> {
    const { choice, stake, asked, held } = await new Promise<{ choice: UnsavedChangesChoice; stake: WorkStake; asked: boolean; held: readonly number[] }>((resolve) => {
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
          // A submission made while the question was open waits at the gate: it is entered work the
          // question did not show, so neither Discard nor Save first goes on past it (C1).
          resolve({ choice: picked, stake: now, asked: workInHand().waiting, held: depsRef.current.heldTickets?.() ?? [] });
        }
      });
    });
    if (choice === "cancel") return { outcome: "cancelled", stake };
    if (choice === "discard") return asked ? { outcome: "entered-while-asked", stake, held } : { outcome: "proceed", stake };
    // C5: the save, then the one decision whether its continuation goes on (`saveContinuation`).
    const after = await depsRef.current.saveLocalProject(stake);
    // A submission waiting since the question (`asked`) is said as such, not as work entered during the
    // save; a save that did not land, keep or confirm is said first.
    if (asked && (after.proceed || after.outcome === "entered-during-save")) return { outcome: "entered-while-asked", stake, held };
    if (!after.proceed) return { outcome: after.outcome, stake, ...(after.detail ? { detail: after.detail } : {}), ...(after.opened ? { opened: after.opened } : {}), ...(after.written ? { written: after.written } : {}), ...(after.copy ? { copy: after.copy } : {}) };
    return { outcome: "proceed", stake, savedFirst: true };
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
    quitWhileBusyChoose.current?.("dismissed");
  }

  return { unsavedChangesPrompt, replacingNeedsConfirmation, confirmReplacingEdits, enteredSince, workInHand, heldSettled, quitWhileBusyPrompt, confirmQuitWhileBusy, dismissQuitWhileBusy };
}
