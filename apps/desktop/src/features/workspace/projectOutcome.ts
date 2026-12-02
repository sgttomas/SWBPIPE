// DEL-07-11 REQ-011: the outcome of a project command. Every publication of the project status
// line states its kind with its words and its operation, in one call (`publishProject`,
// `projectSessionState.ts`); the compiler refuses one without a kind. The kind is never read
// from a sentence's words.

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
  | { kind: "progress" | "not-done" | "cancelled" | "unconfirmed"; message: string }
  | { kind: "done"; message: string; notice?: true }
  | { kind: "notice"; message: string };

export const progress = (message: string): ProjectOutcome => ({ kind: "progress", message });
export const done = (message: string, notice = false): ProjectOutcome => (notice ? { kind: "done", message, notice: true } : { kind: "done", message });
export const notDone = (message: string): ProjectOutcome => ({ kind: "not-done", message });
export const cancelled = (message: string): ProjectOutcome => ({ kind: "cancelled", message });
export const unconfirmed = (message: string): ProjectOutcome => ({ kind: "unconfirmed", message });

/** The command a project operation belongs to: what the status beside the project's name speaks of. */
export type ProjectCommand = "open" | "import" | "save" | "create" | "list" | "quit" | "close";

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
  save_handoff: "save",
  save_handoff_saving: "save",
  save_handoff_cancelled: "save",
  save_handoff_failed: "save",
  save_handoff_refused: "save",
  save_handoff_superseded: "save",
  save_handoff_needs_project: "save",
  save_handoff_busy: "save",
  save_handoff_saving_project: "save",
  export_stored_document: "save",
  export_stored_document_saving: "save",
  export_stored_document_cancelled: "save",
  export_stored_document_failed: "save",
  export_stored_document_refused: "save",
  export_mbf_refused: "save",
  export_mbf_cancelled: "save",
  export_mbf_failed: "save",
  export_mbf_finishing: "save",
  export_mbf_saved: "save",
  export_mbf_saved_after_close: "save",
  export_mbf_failed_after_close: "save",
  export_mbf_outcome_unknown_after_close: "save",
  export_mbf_outcome_unknown: "save",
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
  // A listing that succeeds leaves the status as it was (it shows as the list).
  list: { done: null, "not-done": "Projects not listed", cancelled: null, unconfirmed: null },
  quit: { done: null, "not-done": "Not quit", cancelled: "Still open: cancelled", unconfirmed: "Save not confirmed" },
  close: { done: null, "not-done": "Window not closed", cancelled: "Still open: cancelled", unconfirmed: "Save not confirmed" }
};

/** The person chose Keep waiting at the question asked while a project operation ran. */
const KEPT_WAITING = "Still open: you chose to keep waiting";

/** What the status beside the project's name says of the last command: its progress sentence
 * while it runs, else the words of its command and kind. A guarded command whose save-first was
 * not confirmed says so of the save. */
export function projectStatusWords(command: StatusCommand | null): string | null {
  if (!command) return null;
  const { operation, outcome } = command;
  if (outcome.kind === "progress") return outcome.message;
  if (outcome.kind === "cancelled" && (operation === "quit_kept_waiting" || operation === "close_kept_waiting")) return KEPT_WAITING;
  if (outcome.kind === "unconfirmed" && operation === "create_blank_kept_edits") return STATUS_WORDS.save.unconfirmed;
  return STATUS_WORDS[PROJECT_OPERATION_COMMAND[operation]][outcome.kind];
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
 * A notice about a write (`durability`, `not-taken-up`, `late-backup`, `superseded-export`) stays
 * true whatever project session follows, and is not ended by the session's change (Agent 0, round
 * three, reader E 4); one about a fact of its session (`withheld-run`, `retention`) ends with it.
 * Every notice ends by its Close, or when a later notice takes the slot.
 */
export type NoticeSource = "withheld-run" | "durability" | "not-taken-up" | "retention" | "late-backup" | "superseded-export";

/** The notices that tell of a write (Agent 0, round three's E4 and repair 5): not ended by a project session's change, and
 * not replaced by a later notice while unclosed (a later one joins beneath them). */
export function noticeTellsOfAWrite(source: NoticeSource): boolean {
  return source === "durability" || source === "not-taken-up" || source === "late-backup" || source === "superseded-export";
}

/** Which notices end with the project session they were said in: those about a fact of that session, not about a write. */
export function noticeEndsWithSession(source: NoticeSource): boolean {
  return source === "withheld-run" || source === "retention";
}

/** Which notices end when the next project command starts: those that are a command's own outcome. */
export function noticeEndsAtNextCommand(source: NoticeSource): boolean {
  return source === "durability" || source === "not-taken-up";
}

/** The notice a done raises, by the operation that published it. */
export function doneNoticeSource(operation: ProjectOperation): NoticeSource {
  switch (operation) {
    case "open": case "open_by_id": return "withheld-run";
    case "create_blank_superseded": case "create_as_new_not_adopted": case "save_as_new_not_adopted": return "not-taken-up";
    default: return "durability";
  }
}

/** The statement slot: an outcome not done or not confirmed, said in full, led by the status's words. */
export type ProjectStatement = { lead: string | null; message: string; details: string | null; seq: number };
/** The notice slot. `generation` is the project session it was said in. */
/** One notice, and the notice region it leads: `beneath`, the later notices joined beneath an unclosed notice of a write
 * (`noticeTellsOfAWrite`), in order of arrival (Agent 0, repair 5). Absent or empty for a single notice. */
export type ProjectNotice = { message: string; details: string | null; source: NoticeSource; generation: number; seq: number; beneath?: readonly ProjectNotice[] };

/** A statement is required for an outcome not done or not confirmed. */
export function statementOf(operation: ProjectOperation, outcome: ProjectOutcome, details: string | null, seq: number): ProjectStatement | null {
  if (outcome.kind !== "not-done" && outcome.kind !== "unconfirmed") return null;
  return { lead: projectStatusWords({ operation, outcome }), message: outcome.message, details, seq };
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
