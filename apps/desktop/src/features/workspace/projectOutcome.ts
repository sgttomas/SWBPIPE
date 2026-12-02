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
  // Saves.
  save: "save",
  save_failed: "save",
  save_superseded: "save",
  save_kept_stored_project: "save",
  save_reply_unverified: "save",
  save_as_new_failed: "save",
  save_as_new_not_adopted: "save",
  save_model_document: "save",
  save_model_document_cancelled: "save",
  save_model_document_failed: "save",
  save_model_document_refused: "save",
  save_handoff: "save",
  save_handoff_cancelled: "save",
  save_handoff_failed: "save",
  save_handoff_refused: "save",
  save_handoff_superseded: "save",
  save_handoff_needs_project: "save",
  save_handoff_busy: "save",
  save_handoff_saving_project: "save",
  export_stored_document: "save",
  export_stored_document_cancelled: "save",
  export_stored_document_failed: "save",
  export_stored_document_refused: "save",
  export_mbf_refused: "save",
  export_mbf_failed: "save",
  export_mbf_finishing: "save",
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
