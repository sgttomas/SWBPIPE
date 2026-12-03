// DEL-07-11 REQ-011: the outcome of a project command. Every publication of the project status
// line states its kind with its words and its operation, in one call (`publishProject`,
// `projectSessionState.ts`); the compiler refuses one without a kind. The kind is never read
// from a sentence's words.
import { PROGRESS_WORDS, STILL_OPEN_WAITING, noticeFromService, plain, type Said } from "./outcomeWords";

/**
 * - `progress`: the command is running.
 * - `done`: it was done; `notice` when it leaves something the person must act on (a stored run
 *   withheld at an open, a saved file whose durability is uncertain): said in the notice slot,
 *   beside any statement (`NoticeSource`).
 * - `not-done`: refused or failed (where a catch cannot tell the two apart, the screen has no use
 *   for the difference).
 * - `cancelled`: the person's own choice at a prompt or a chooser.
 * - `unconfirmed`: written or possibly written, its reply not verified or not this write's own.
 * - `notice`: something that is not the outcome of a command (the notice slot only).
 */
export type ProjectOutcomeKind = "progress" | "done" | "not-done" | "cancelled" | "unconfirmed" | "notice";

export type ProjectOutcome =
  | { kind: "progress"; message: string }
  | { kind: "cancelled"; message: string; said?: Said }
  | { kind: "not-done" | "unconfirmed"; message: string; said: Said }
  | { kind: "done"; message: string; notice?: true; said?: Said }
  | { kind: "notice"; message: string; said: Said };

/** `message` is the command's own sentence (the project line's, word for word); `said` is what the band shows of it,
 * built by the words module (`outcomeWords.ts`): required wherever the band shows it. */
export const progress = (message: string): ProjectOutcome => ({ kind: "progress", message });
/** A done; with `notice`, one that leaves something the person must act on, said in the notice region. */
export const done = (message: string, notice: Said | null = null): ProjectOutcome => (notice ? { kind: "done", message, notice: true, said: notice } : { kind: "done", message });
export const notDone = (message: string, said: Said): ProjectOutcome => ({ kind: "not-done", message, said });
/** `said`: kept for a command that composes its own statement from this one (a handoff after its save-first's cancel). */
export const cancelled = (message: string, said?: Said): ProjectOutcome => (said ? { kind: "cancelled", message, said } : { kind: "cancelled", message });
export const unconfirmed = (message: string, said: Said): ProjectOutcome => ({ kind: "unconfirmed", message, said });

/** The command a project operation belongs to: what the status beside the project's name speaks of. */
export type ProjectCommand = "open" | "import" | "save" | "create" | "export" | "list" | "quit" | "close";

/** Every project operation the session names (the strings the panels and records read). */
export const PROJECT_OPERATION_COMMAND = {
  not_started: "open",
  // Opens.
  opening: "open",
  saving: "save",
  creating: "create",
  open: "open",
  open_by_id: "open",
  open_failed: "open",
  open_missing: "open",
  open_superseded: "open",
  open_kept_edits: "open",
  open_model: "open",
  open_autosave: "open",
  open_model_failed: "open",
  open_model_cancelled: "open",
  open_model_refused: "open",
  open_model_superseded: "open",
  open_model_kept_edits: "open",
  // MBF import.
  import_mbf: "import",
  import_mbf_refused: "import",
  import_mbf_cancelled: "import",
  import_mbf_failed: "import",
  import_mbf_superseded: "import",
  import_mbf_kept_edits: "import",
  // Saves.
  save: "save",
  save_failed: "save",
  save_superseded: "save",
  save_kept_stored_project: "save",
  save_reply_unverified: "save",
  save_as_new_failed: "save",
  save_as_new_not_adopted: "save",
  save_model_document: "save",
  save_model_document_saving: "save",
  save_model_document_cancelled: "save",
  save_model_document_failed: "save",
  save_model_document_refused: "save",
  save_model_document_unconfirmed: "save",
  save_handoff: "save",
  save_handoff_saving: "save",
  save_handoff_cancelled: "save",
  save_handoff_failed: "save",
  save_handoff_refused: "save",
  save_handoff_unconfirmed: "save",
  save_handoff_superseded: "save",
  save_handoff_needs_project: "save",
  save_handoff_busy: "save",
  save_handoff_saving_project: "save",
  export_stored_document: "save",
  export_stored_document_saving: "save",
  export_stored_document_cancelled: "save",
  export_stored_document_failed: "save",
  export_stored_document_unconfirmed: "save",
  export_stored_document_refused: "save",
  export_mbf_refused: "export",
  export_mbf_cancelled: "export",
  export_mbf_failed: "export",
  export_mbf_finishing: "export",
  export_mbf_saved: "export",
  export_mbf_saved_after_close: "export",
  export_mbf_failed_after_close: "export",
  export_mbf_outcome_unknown_after_close: "export",
  export_mbf_outcome_unknown: "export",
  // Save as New Local Project and its copy: they run the create path, and the person chose a save, so the status
  // follows the name of the command the person chose (Agent 0).
  create: "save",
  create_failed: "save",
  create_superseded: "save",
  create_kept_stored_project: "save",
  create_reply_unverified: "save",
  create_as_new_failed: "save",
  create_as_new_not_adopted: "save",
  // New Blank: the create words are its alone.
  create_hand_over: "create",
  create_blank: "create",
  create_blank_failed: "create",
  create_blank_superseded: "create",
  create_blank_reply_unverified: "create",
  create_blank_kept_edits: "create",
  create_blank_cancelled: "create",
  // The listing.
  list: "list",
  list_failed: "list",
  // A quit or a close that did not go ahead.
  quit_dialog_open: "quit",
  quit_kept_waiting: "quit",
  quit_kept_edits: "quit",
  close_dialog_open: "close",
  close_kept_waiting: "close",
  close_kept_edits: "close"
} as const satisfies Record<string, ProjectCommand>;

export type ProjectOperation = keyof typeof PROJECT_OPERATION_COMMAND;

/** The last command's outcome, which the status beside the project's name says. */
export type StatusCommand = { operation: ProjectOperation; outcome: Exclude<ProjectOutcome, { kind: "notice" }> };

type SaidKind = "done" | "not-done" | "cancelled" | "unconfirmed";

/** The status's words by command and kind (Agent 0). Null: the command has no such outcome. */
const STATUS_WORDS: Record<ProjectCommand, Record<SaidKind, string | null>> = {
  open: { done: "Opened", "not-done": "Not opened", cancelled: "Not opened: cancelled", unconfirmed: "Save not confirmed" },
  // An import whose save-first was not confirmed says so of the save (Agent 0).
  import: { done: "Imported", "not-done": "Not imported", cancelled: "Not imported: cancelled", unconfirmed: "Save not confirmed" },
  save: { done: "Saved", "not-done": "Not saved", cancelled: "Not saved: cancelled", unconfirmed: "Save not confirmed" },
  create: { done: "Created", "not-done": "Not created", cancelled: "Not created: cancelled", unconfirmed: "Creation not confirmed" },
  // The export of a model batch file has its own words (Agent 0).
  export: { done: "Exported", "not-done": "Not exported", cancelled: "Not exported: cancelled", unconfirmed: "Export not confirmed" },
  // A listing that succeeds leaves the status as it was (it shows as the list).
  list: { done: null, "not-done": "Projects not listed", cancelled: null, unconfirmed: null },
  quit: { done: null, "not-done": "Not quit", cancelled: "Still open: cancelled", unconfirmed: "Save not confirmed" },
  close: { done: null, "not-done": "Window not closed", cancelled: "Still open: cancelled", unconfirmed: "Save not confirmed" }
};

/** The status's words for a command and kind, for a surface that tells an outcome without a project operation (History's
 * line, round two's findings 1 and 4). */
export const commandWords = (command: ProjectCommand, kind: SaidKind): string | null => STATUS_WORDS[command][kind];

/** What the status beside the project's name says of the last command: a short word while it runs (its own sentence as
 * the title, `projectStatusTitle`), else the words of its command and kind. A guarded command whose save-first was not
 * confirmed says so of the save. */
export function projectStatusWords(command: StatusCommand | null): string | null {
  if (!command) return null;
  const { operation, outcome } = command;
  if (outcome.kind === "progress") {
    const which = operation === "save_handoff_saving_project" ? "save-first" : PROJECT_OPERATION_COMMAND[operation];
    return (PROGRESS_WORDS as Partial<Record<string, string>>)[which] ?? plain(outcome.message);
  }
  if (outcome.kind === "cancelled" && (operation === "quit_kept_waiting" || operation === "close_kept_waiting")) return STILL_OPEN_WAITING;
  if (outcome.kind === "unconfirmed" && operation === "create_blank_kept_edits") return STATUS_WORDS.save.unconfirmed;
  return STATUS_WORDS[PROJECT_OPERATION_COMMAND[operation]][outcome.kind];
}

/** The status's title: a running command's own sentence and the kept waiting's (S1 to S4, S8, S10), else its words. */
export function projectStatusTitle(command: StatusCommand | null): string | null {
  const words = projectStatusWords(command);
  if (!command || !words) return words;
  const { operation, outcome } = command;
  if (outcome.kind === "progress" || (outcome.kind === "cancelled" && (operation === "quit_kept_waiting" || operation === "close_kept_waiting"))) return plain(outcome.message);
  return words;
}

/**
 * DEL-07-11 REQ-011 (Agent 0): an outcome that requires its full statement and a notice are two
 * different things, and neither replaces the other. The band's region holds the last project
 * command's full statement where one is required (not done, or not confirmed), and beneath it one
 * notice region: a notice that tells of a write is not replaced by a later notice, which is shown
 * beneath it in the same region (repair 5). Each closes by its own Close, which closes what is
 * shown. The next project command's start clears the statement and leaves a notice that is still
 * true.
 *
 * Where a notice comes from, which says when it stops being true:
 * - `withheld-run`: a stored run withheld at an open; true while that run is withheld.
 * - `durability`: a saved file whose durability is uncertain; the outcome of that command, true
 *   until the next project command starts.
 * - `not-taken-up`: a copy or a blank written but not taken up by this session; likewise.
 * - `retention`: the reference inspection's retention; true for the project session it was said in.
 * - `late-backup`: a backup outcome the person must be told, arriving after its line could not
 *   stand or its save no longer stands; its sentence names its project.
 * - `superseded-export`: an MBF export that finished after a newer command took the status; its
 *   sentence names its project.
 * - `after-open`: what failed after an open or an import was done (a hash); true for the project session it was said
 *   in, as the retention's is.
 * - `cannot-write`: this window can no longer write (DEL-07-07, Agent 0's decision: the first INGRESS-RAW-BODY-REQUIRED
 *   from any command, `windowCannotWrite` in `nativeIngress.ts`); true for the rest of the page, so no command's start
 *   and no project session's change ends it, only its Close. It is a notice of the write kind.
 * A notice about a write (`durability`, `not-taken-up`, `late-backup`, `superseded-export`, `cannot-write`) stays
 * true whatever project session follows, and is not ended by the session's change (Agent 0, round
 * three, reader E 4); one about a fact of its session (`withheld-run`, `retention`) ends with it.
 * Every notice ends by its Close, or when a later notice takes the slot.
 */
/** `after-open-edited`: the after-open notice that says the project shows as edited (the model's hash after a stored
 * project's open); it also ends when the project no longer shows as edited (Agent 0, the second reader's finding 6). */
/** `basis-kept`: a handoff's basis state saved before its package's chooser was cancelled (round three's S1): a write the
 * command made, told at once and gone at the next command. */
export type NoticeSource = "withheld-run" | "durability" | "not-taken-up" | "retention" | "late-backup" | "superseded-export" | "after-open" | "after-open-edited" | "basis-kept" | "cannot-write";

/** The notices that tell of a write (Agent 0, round three's E4 and repair 5): not ended by a project session's change, and
 * not replaced by a later notice while unclosed (a later one joins beneath them). */
export function noticeTellsOfAWrite(source: NoticeSource): boolean {
  return source === "durability" || source === "not-taken-up" || source === "late-backup" || source === "superseded-export" || source === "basis-kept" || source === "cannot-write";
}

/** Which notices end with the project session they were said in: those about a fact of that session, not about a write. */
export function noticeEndsWithSession(source: NoticeSource): boolean {
  return source === "withheld-run" || source === "retention" || source === "after-open" || source === "after-open-edited";
}

/** Which notices end when the next project command starts: those that are a command's own outcome. */
export function noticeEndsAtNextCommand(source: NoticeSource): boolean {
  return source === "durability" || source === "not-taken-up" || source === "basis-kept";
}

/** The notice a done raises, by the operation that published it. */
export function doneNoticeSource(operation: ProjectOperation): NoticeSource {
  switch (operation) {
    case "open": case "open_by_id": return "withheld-run";
    case "create_blank_superseded": case "create_as_new_not_adopted": case "save_as_new_not_adopted": return "not-taken-up";
    default: return "durability";
  }
}

/** The statement slot: an outcome not done or not confirmed, said in full, led by the status's words: `said` is what the
 * band shows (first line, code, Details); `message` the command's own sentence. */
export type ProjectStatement = { lead: string | null; message: string; said: Said; details: string | null; seq: number };
/** The notice slot. `generation` is the project session it was said in. */
/** One notice, and the notice region it leads: `beneath`, the later notices joined beneath an unclosed notice of a write
 * (`noticeTellsOfAWrite`), in order of arrival (Agent 0, repair 5). Absent or empty for a single notice. */
export type ProjectNotice = { message: string; said: Said; details: string | null; source: NoticeSource; generation: number; seq: number; beneath?: readonly ProjectNotice[] };

/** What a notice shows of an outcome: a done's notice words; otherwise (an older command's statement said elsewhere,
 * whose words follow a lead it no longer has) the service's sentence as a notice, which names what it is of (rule 6's
 * default; Agent 0: a notice about a write names its project). */
export function noticeWords(outcome: ProjectOutcome, details: string | null): Said {
  return (outcome.kind === "done" || outcome.kind === "notice") && outcome.said ? outcome.said : noticeFromService(outcome.message, details);
}

/** A statement is required for an outcome not done or not confirmed. */
export function statementOf(operation: ProjectOperation, outcome: ProjectOutcome, details: string | null, seq: number): ProjectStatement | null {
  if (outcome.kind !== "not-done" && outcome.kind !== "unconfirmed") return null;
  return { lead: projectStatusWords({ operation, outcome }), message: outcome.message, said: outcome.said, details, seq };
}

/** DEL-07-11 REQ-011 (Agent 0): a project command's ownership of the status: its request and the project session it
 * holds the status in (`beginCommand` in the session state). A command that adopts a project carries it into the new one. */
declare const issuedByBegin: unique symbol;
/** Issued only by the session state's `beginCommand` (the one cast is there), so that the compiler holds "a command that
 * did not begin cannot publish". */
export type StatusOwner = { readonly request: number; generation: number; readonly [issuedByBegin]: true };
/** Where a command that reports through its caller says its outcome (the recovery export): the caller decides, with
 * the command's ownership, whether it sets the status (the open's `publish`) or says it elsewhere (the history line). */
export type StatusReport = (owner: StatusOwner, operation: ProjectOperation, outcome: ProjectOutcome) => void;
