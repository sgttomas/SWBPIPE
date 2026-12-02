// DEL-07-11 REQ-011: the outcome of a project command. Every publication of the project status
// line states its kind with its words and its operation, in one call (`publishProject`,
// `projectSessionState.ts`); the compiler refuses one without a kind. The kind is never read
// from a sentence's words.

/**
 * - `progress`: the command is running.
 * - `done`: it was done; `notice` when it leaves something the person must act on (a stored run
 *   withheld at an open, a saved file whose durability is uncertain).
 * - `not-done`: refused or failed (where a catch cannot tell the two apart, the screen has no use
 *   for the difference).
 * - `cancelled`: the person's own choice at a prompt or a chooser.
 * - `unconfirmed`: written or possibly written, its reply not verified or not this write's own.
 * - `notice`: something that is not the outcome of a command.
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
  import: { done: "Imported", "not-done": "Not imported", cancelled: "Not imported: cancelled", unconfirmed: null },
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

/** The band under the toolbar (DEL-07-11 REQ-011): an outcome not done or not confirmed, as an
 * alert led by the status's words; a notice, or a done that raises one, without them. None for
 * progress, done or cancelled. */
export type ProjectBand = { alert: boolean; lead: string | null; message: string; details: string | null; seq: number };

export function projectBand(status: { message: string; details: string | null; kind: ProjectOutcomeKind; notice: boolean; command: StatusCommand | null; seq: number }): ProjectBand | null {
  if (status.seq === 0) return null;
  const said = { message: status.message, details: status.details, seq: status.seq };
  if (status.kind === "not-done" || status.kind === "unconfirmed") return { alert: true, lead: projectStatusWords(status.command), ...said };
  if (status.kind === "notice" || (status.kind === "done" && status.notice)) return { alert: false, lead: null, ...said };
  return null;
}
