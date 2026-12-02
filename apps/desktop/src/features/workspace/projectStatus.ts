// DEL-07-11 REQ-011: the project status line and the band's two slots, as values: what each publication, a command's
// start and each Close make of the status as it stood. Pure: the session's state (`projectSessionState.ts`) holds it,
// and a test can build it without that state.
import type { Said } from "./outcomeWords";
import {
  PROJECT_OPERATION_COMMAND, doneNoticeSource, noticeWords, noticeEndsAtNextCommand, noticeEndsWithSession, noticeTellsOfAWrite, statementOf,
  type NoticeSource, type ProjectNotice, type ProjectOperation, type ProjectOutcome, type ProjectOutcomeKind, type ProjectStatement, type StatusCommand
} from "./projectOutcome";

/** The project status line (DEL-07-11 REQ-011): the last publication's words, kind and details;
 * the last operation, as the panels and records read it; and the last command's outcome, which
 * the status beside the project's name says (a notice, and a listing that succeeds, leave it
 * standing). `seq` is the publication (0 before any); `backupOf` the write whose backup line
 * belongs to the standing outcome. `statement` and `notice` are the band's two slots
 * (`projectOutcome.ts`): neither replaces the other. */
export type ProjectStatus = {
  message: string;
  details: string | null;
  kind: ProjectOutcomeKind;
  operation: ProjectOperation;
  /** The last command's outcome; null before any. */
  command: StatusCommand | null;
  seq: number;
  backupOf: number | null;
  /** The full statement of an outcome not done or not confirmed; null once closed or when the next command starts. */
  statement: ProjectStatement | null;
  /** One notice region (`noticeJoined`): a notice, and the later ones joined beneath an unclosed notice of a write; null
   * once closed. Whether each part is still true is the session's to read (`standingNotice`). */
  notice: ProjectNotice | null;
  /** The request of the latest command that began (0 before any): the only command whose publications set the status. */
  owner: number;
  /** The publication of a statement held by an open prompt (a quit or a close refused while it is open), kept apart from
   * the begins made inside that prompt (each Export MBF attempt); null when none is held. */
  held: number | null;
};

export const INITIAL_PROJECT_STATUS: ProjectStatus = {
  message: "Local project store not opened.", details: null, kind: "progress",
  operation: "not_started", command: null, seq: 0, backupOf: null, statement: null, notice: null, owner: 0, held: null
};

/** A publication of a command's outcome over the status as it stood. A statement is set only by an
 * outcome that requires one, and a notice only by a done that raises one: a cancel, a progress or a
 * plain done leaves both slots as they were (the command's start already cleared the statement). */
export function published(prev: ProjectStatus, operation: ProjectOperation, outcome: ProjectOutcome, details: string | null, seq: number, backupOf: number | null, generation: number): ProjectStatus {
  const fields = { message: outcome.message, kind: outcome.kind, details, operation, seq };
  const statement = statementOf(operation, outcome, details, seq) ?? prev.statement;
  const notice = outcome.kind === "done" && outcome.notice
    ? noticeJoined(prev.notice, { message: outcome.message, said: noticeWords(outcome, details), details, source: doneNoticeSource(operation), generation, seq })
    : prev.notice;
  // A listing that succeeds shows as the list: the status says what it said (Agent 0).
  if (outcome.kind === "notice" || (outcome.kind === "done" && PROJECT_OPERATION_COMMAND[operation] === "list")) return { ...prev, ...fields, statement, notice };
  return { ...fields, command: { operation, outcome }, backupOf, statement, notice, owner: prev.owner, held: prev.held };
}

/** A notice said (not a command's outcome): the notice slot, beside any statement, which it never removes. The project
 * line says it too, unless `strip` is false (the withheld run said again, which the line said at the open). */
export function noticeSaid(prev: ProjectStatus, message: string, said: Said, details: string | null, source: NoticeSource, seq: number, generation: number, strip = true): ProjectStatus {
  const notice = noticeJoined(prev.notice, { message, said, details, source, generation, seq });
  return strip ? { ...prev, message, details, kind: "notice", seq, notice } : { ...prev, notice };
}

/** DEL-07-07 (Agent 0's decision, "a window that can no longer write"): the notice at a refusal of the window's writes. The
 * first refusal says it at once, whatever sent the call. Once it has been closed, a refusal of the person's own act (an
 * Apply, a Validate, a save, an export, an open that needs the raw route) says it again; a refusal of a call the product
 * sent on its own (an autosave tick, a backup: `background`) does not bring a closed notice back, since its own line
 * says it. While it stands it is not said twice. Not on the project line: that is the command's own sentence. */
export function cannotWriteTold(prev: ProjectStatus, said: Said, details: string | null, first: boolean, background: boolean, seq: number, generation: number): ProjectStatus {
  if (noticeParts(prev.notice).some((part) => part.source === "cannot-write")) return prev;
  if (!first && background) return prev;
  return noticeSaid(prev, said.line, said, details, "cannot-write", seq, generation, false);
}

/** DEL-07-11 REQ-011 (Agent 0): a command begins, once, at its first act (a prompt's opening is its begin; each Export
 * MBF attempt is one), and takes the status: from now on only its publications set it. The statement is cleared, and a
 * notice that was the last command's own outcome with it (a notice of a standing fact stays while it is true). The
 * status shows the progress or the outcome of this command, and of no other: until it says anything, it says nothing,
 * so no earlier outcome stands beside it. A listing is the exception REQ-011 names: one that succeeds leaves the status
 * as it was (`keepsStatus`). `inside`: a begin made inside an open prompt (an Export MBF attempt in its dialog): a
 * refusal that prompt holds is kept apart from it and stays, to be shown when the prompt closes, however it closes
 * (Agent 0); any other statement, the attempt's own command's earlier one, is cleared as at every begin. */
export function begun(prev: ProjectStatus, request: number, keepsStatus = false, inside = false): ProjectStatus {
  const notice = regionOf(noticeParts(prev.notice).filter((part) => !noticeEndsAtNextCommand(part.source)));
  const keep = inside && prev.statement !== null && prev.statement.seq === prev.held;
  const statement = keep ? prev.statement : null;
  const held = keep ? prev.held : null;
  return keepsStatus ? { ...prev, statement, notice, owner: request, held } : { ...prev, statement, notice, owner: request, command: null, backupOf: null, held };
}

/** DEL-07-11 REQ-011 (Agent 0): the statement standing is a refusal held by an open prompt (a quit or a close refused
 * while it is open), kept apart from the begins inside that prompt (`begun`'s `inside`). */
export function statementHeld(prev: ProjectStatus): ProjectStatus {
  return prev.statement ? { ...prev, held: prev.statement.seq } : prev;
}

/** A publication by the command of `request`. The command that owns the status (the latest that began) sets it; an older
 * one changes neither the status nor the statement: its sentence becomes a notice (`elsewhere`, where the session
 * attributes it) or nothing, by its rule. A progress or a cancel of an older command is never a notice. */
export function publishedBy(prev: ProjectStatus, request: number, operation: ProjectOperation, outcome: ProjectOutcome, details: string | null, seq: number, backupOf: number | null, generation: number, elsewhere: NoticeSource | null = null): ProjectStatus {
  if (request === prev.owner) return published(prev, operation, outcome, details, seq, backupOf, generation);
  if (!elsewhere || outcome.kind === "progress" || outcome.kind === "cancelled") return prev;
  return noticeSaid(prev, outcome.message, noticeWords(outcome, details), details, elsewhere, seq, generation);
}

/** Issue 519 under DEL-07-11 REQ-011 (Agent 0, round three, reader E 1): a write's outcome that arrives after the
 * session moved on. While its command still OWNS the status it is published as that command's outcome (a statement
 * standing, such as a quit refused while it ran, stays; a notice never changes the owner); once a newer command has
 * begun, `addition` is added to the newer message, whose kind, details, status and statement stay. */
export function settledLate(prev: ProjectStatus, request: number, operation: ProjectOperation, outcome: ProjectOutcome, addition: string, seq: number, backupOf: number | null, generation: number): ProjectStatus {
  return request === prev.owner ? published(prev, operation, outcome, null, seq, backupOf, generation) : { ...prev, message: `${prev.message}${addition}` };
}

/** DEL-07-11 REQ-011 (Agent 0, round three, reader E 4): the notice shown in project session `generation`. A notice
 * about a write is shown whatever session followed it (its sentence names what it is of); one about a fact of its
 * session (`noticeEndsWithSession`) only in that session, and the withheld run's only while the run is withheld
 * (`runWithheld`, the session's to read). */
export function standingNotice(status: ProjectStatus, generation: number, runWithheld: boolean, edited = true): ProjectNotice | null {
  // The notice that says the project shows as edited stands only while it does (round two's should-fix: derived here, in
  // render, from the "Edited" mark, so no render shows the mark gone with the notice standing).
  return regionOf(noticeParts(status.notice).filter((part) =>
    !(noticeEndsWithSession(part.source) && part.generation !== generation) && (part.source !== "withheld-run" || runWithheld)
    && (part.source !== "after-open-edited" || edited)));
}

/** Each slot's own Close, by the publication it showed: a newer one is not closed by it. */
export function statementClosed(prev: ProjectStatus, seq: number): ProjectStatus {
  return prev.statement?.seq === seq ? { ...prev, statement: null, held: null } : prev;
}
/** The notice region's Close, by the last part it showed (`seq`): it closes every part at or below that one together,
 * whether or not that part is still there (a begin may have removed it before the Close ran: repair 6); a part joined
 * after the region was shown is not closed by it. */
export function noticeClosed(prev: ProjectStatus, seq: number): ProjectStatus {
  const parts = noticeParts(prev.notice);
  const kept = parts.filter((part) => part.seq > seq);
  return kept.length === parts.length ? prev : { ...prev, notice: regionOf(kept) };
}

/** The notices of one source ended, whatever their place in the region (the edited notice once the project no longer
 * shows as edited). */
export function noticeSourceEnded(prev: ProjectStatus, source: NoticeSource): ProjectStatus {
  const parts = noticeParts(prev.notice);
  const kept = parts.filter((part) => part.source !== source);
  return kept.length === parts.length ? prev : { ...prev, notice: regionOf(kept) };
}

/** DEL-07-11 REQ-011 (Agent 0, repair 5): "A notice that tells of a write (the four you do not filter by session) is not
 * replaced by a later notice while it has not been closed. The later notice joins it beneath, in order of arrival,
 * whatever its kind. Close closes them together." A notice that does not tell of a write (withheld run, retention) is
 * replaced by a later notice, as before; what it says is still said where it lives. */
export function noticeJoined(region: ProjectNotice | null, next: ProjectNotice): ProjectNotice {
  const parts = noticeParts(region);
  return parts.some((part) => noticeTellsOfAWrite(part.source)) ? regionOf([...parts, next])! : next;
}

/** The parts of a notice region, in order of arrival (the first leads). */
export function noticeParts(region: ProjectNotice | null): ProjectNotice[] {
  if (!region) return [];
  const { beneath = [], ...first } = region;
  return [first, ...beneath];
}

function regionOf(parts: readonly ProjectNotice[]): ProjectNotice | null {
  if (parts.length === 0) return null;
  const [first, ...beneath] = parts;
  const { beneath: _ignored, ...lead } = first;
  return beneath.length > 0 ? { ...lead, beneath } : lead;
}

/** DEL-02-05 REQ-035: whether the save that wrote `of` stands as the status, so that the toolbar's backup line says its
 * backup's outcome (otherwise a late outcome the person must be told is said as a notice). */
export function backupStands(status: ProjectStatus, of: number): boolean {
  return status.command?.outcome.kind === "done" && status.backupOf === of;
}

/** A backup outcome the person must be told (not verified, refused or unknown) of its own write `of`, whatever writes
 * followed: said by the toolbar's backup line where that line stood (`lineStood`: it took the toolbar) and that write's
 * save stands; otherwise as a notice in its own sentence, whether a later write or a settings change displaced it
 * (Agent 0). */
export function backupTold(prev: ProjectStatus, line: string, said: Said, of: number, seq: number, generation: number, lineStood = true): ProjectStatus {
  return lineStood && backupStands(prev, of) ? prev : noticeSaid(prev, line, said, null, "late-backup", seq, generation);
}
