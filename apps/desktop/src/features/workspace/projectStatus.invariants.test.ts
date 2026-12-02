// DEL-07-11 REQ-011 (Agent 0): the rules the piece promises, as invariants over the status module (`projectStatus.ts`),
// tested over generated sequences of the events the product has, and over each reader's sequence as a named case.
//
// The five rules, in Agent 0's words:
//  1. the status shows the progress or the outcome of the latest command that began, and of no other;
//  2. a statement that must be shown, published by the latest command, stays until its Close or the next begin (a
//     refusal held by an open prompt stays through the begins inside that prompt), and through any notice, any prompt's
//     Cancel and any prompt's confirmation;
//  3. a publication by a command that no longer owns the status changes neither the status nor the statement: it becomes
//     a notice or nothing, by its rule;
//  4. a refusal published while a prompt is open is shown when that prompt closes, however it closes;
//  5. a backup outcome that must be told is told, whatever writes, backup settings changes or project sessions followed.
// REQ-011's one exception to rule 1 is kept: a listing that succeeds leaves the status as it was.
//
// The model the module is checked against is written here, from the rules alone; it never reads the module's output. The
// events: begin (each command; a prompt's opening is its command's begin), publish (each kind, by the owner or by an older
// owner, with or without a place elsewhere), each slot's Close, a notice said, a prompt closing by Cancel or by
// confirmation (a publication of that prompt's command: cancelled, or its progress), a begun write that ends with nothing
// said (its cancel), and a backup returning each way for any earlier write. Round three (reader F) adds three: a begin
// INSIDE an open prompt (an Export MBF attempt: the model holds the prompt across it, and the prompt's closing then
// speaks through it), a quit or close refused while a prompt is open (a refusal the prompt holds), and a backup settings
// change with no write (it displaces every pending backup's line). Agent 0's ruling for them: "a refusal held by an open
// prompt is kept apart from the begins inside that prompt and is shown when the prompt closes, however it closes" (rule
// 4 over rule 2's "next begin", for a begin inside that prompt), and "a backup outcome that must be told is told as a
// notice whenever its line did not stand, whether a later write or a settings change displaced it" (rule 5). Reader E 1
// adds a write's late settle (Issue 519: its outcome arriving after a selection moved the session on), published while
// its command owns the status whatever notices or own refusals came while it ran (rules 1 and 2). Reader E 4 adds an
// adopting command opening a new project session (its ownership carried): a notice about a write is still shown, one about
// a fact of the earlier session is not (Agent 0: "a notice about a WRITE is not filtered by generation"). A seeded
// generator (mulberry32, no dependency) makes SEQUENCES sequences of up to LENGTH events from SEED; a failure prints its
// sequence in full.
//
// What the module cannot hold: where the session calls it (whether a prompt's opening and each Export MBF attempt begin,
// whether acquiring an operation clears nothing, whether a backup outcome reaches it at all). Those are held by session
// tests (`projectOwnership.shell.test.tsx`, `App.mbfExportDialog.test.tsx`), which name the readers' sequences there.
import { describe, expect, it } from "vitest";
import { INITIAL_PROJECT_STATUS, backupTold, begun, noticeClosed, noticeSaid, publishedBy, settledLate, standingNotice, statementClosed, statementHeld, type ProjectStatus } from "./projectStatus";
import { cancelled, done, notDone, progress, unconfirmed, type NoticeSource, type ProjectOperation, type ProjectOutcome } from "./projectOutcome";

export const SEED = 0x685;
export const SEQUENCES = 3000;
export const LENGTH = 40;

/** mulberry32: a small seeded generator. */
function generator(seed: number) {
  let state = seed >>> 0;
  const next = () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  return { next, pick: <T>(items: readonly T[]): T => items[Math.floor(next() * items.length)], int: (n: number) => Math.floor(next() * n) };
}

type Kind = "progress" | "done" | "done-notice" | "not-done" | "cancelled" | "unconfirmed";
/** The events. `by`: the command that publishes, counted back from the latest that began (0: the latest, the owner). */
export type Event =
  | { e: "begin"; listing?: boolean; prompt?: boolean; inside?: boolean }
  | { e: "refusal" }
  | { e: "settings" }
  | { e: "settle"; by: number }
  | { e: "advance" }
  | { e: "publish"; by: number; kind: Kind; elsewhere?: boolean; write?: boolean }
  | { e: "close-statement" }
  | { e: "close-notice" }
  | { e: "notice"; source: NoticeSource }
  | { e: "prompt-cancel" }
  | { e: "prompt-confirm" }
  | { e: "unwritten" }
  | { e: "backup"; write: number; told: boolean };

/** What the rules say should be shown. Written from the rules; it never reads the module. */
type Expected = {
  commands: Array<{ listing: boolean }>;
  status: { operation: ProjectOperation; kind: string; message: string; write: number | null } | null;
  statement: { message: string; by: number; held: boolean } | null;
  notice: { message: string; source: NoticeSource; session: number } | null;
  prompt: number | null;
  writes: number;
  /** Each write's backup line displaced before it returned: by a later write, or by a settings change. */
  displaced: Set<number>;
};

const OPERATION: Record<Kind, ProjectOperation> = {
  progress: "saving", done: "save", "done-notice": "save_model_document", "not-done": "save_failed", cancelled: "save_kept_stored_project", unconfirmed: "save_reply_unverified"
};
const LIST_OPERATION: Partial<Record<Kind, ProjectOperation>> = { done: "list", "not-done": "list_failed" };
function outcomeOf(kind: Kind, message: string): ProjectOutcome {
  switch (kind) {
    case "progress": return progress(message);
    case "done": return done(message);
    case "done-notice": return done(message, true);
    case "not-done": return notDone(message);
    case "cancelled": return cancelled(message);
    case "unconfirmed": return unconfirmed(message);
  }
}

/** Runs a sequence over the module and over the model, checking the rules after every event; returns the first broken
 * rule with where it broke, or null. */
export function check(events: readonly Event[], module: {
  begun: typeof begun; publishedBy: typeof publishedBy; statementClosed: typeof statementClosed; noticeClosed: typeof noticeClosed;
  noticeSaid: typeof noticeSaid; backupTold: typeof backupTold; statementHeld?: typeof statementHeld; settledLate?: typeof settledLate;
  standingNotice?: typeof standingNotice;
} = { begun, publishedBy, statementClosed, noticeClosed, noticeSaid, backupTold, statementHeld, settledLate, standingNotice }): string | null {
  let status: ProjectStatus = INITIAL_PROJECT_STATUS;
  const expected: Expected = { commands: [], status: null, statement: null, notice: null, prompt: null, writes: 0, displaced: new Set() };
  let seq = 0;
  // The project session (the session's generation); an adopting command opens the next, carrying its ownership.
  let session = 0;
  // The notices about a write, by Agent 0's ruling (reader E 4); the others are of a fact of their session.
  const aboutAWrite = (source: NoticeSource) => source === "durability" || source === "not-taken-up" || source === "late-backup" || source === "superseded-export";
  // The status module's request of each command (1-based, as the session's), by its place in `expected.commands`.
  const requestOf = (index: number) => index + 1;
  const latest = () => expected.commands.length - 1;
  const endsAtNextCommand = (source: NoticeSource) => source === "durability" || source === "not-taken-up";

  const publishAs = (index: number, kind: Kind, elsewhere: boolean, write: boolean) => {
    seq += 1;
    const listing = expected.commands[index]?.listing ?? false;
    const operation = listing ? LIST_OPERATION[kind] ?? OPERATION[kind] : OPERATION[kind];
    const message = `${operation} by command ${index} (#${seq})`;
    const outcome = outcomeOf(kind, message);
    const writeNumber = write && kind === "done" && !listing ? ++expected.writes : null;
    // A later write's backup begins: every earlier write's pending line is displaced.
    if (writeNumber !== null) for (let w = 1; w < writeNumber; w += 1) expected.displaced.add(w);
    status = module.publishedBy(status, index < 0 ? -1 : requestOf(index), operation, outcome, null, seq, writeNumber, session, elsewhere ? "superseded-export" : null);
    if (index === latest() && index >= 0) {
      // Rule 1: the owner's publication is the status (a listing that succeeds leaves it as it was).
      if (!(listing && kind === "done")) expected.status = { operation, kind: outcome.kind, message, write: writeNumber };
      // Rule 2: a statement is set by an outcome that requires one, and by nothing else.
      if (kind === "not-done" || kind === "unconfirmed") expected.statement = { message, by: index, held: false };
      if (kind === "done-notice") expected.notice = { message, source: operation === "save_model_document" ? "durability" : "withheld-run", session };
    } else if (elsewhere && kind !== "progress" && kind !== "cancelled") {
      // Rule 3: an older command's sentence becomes a notice where it has a place elsewhere, and changes nothing else.
      expected.notice = { message, source: "superseded-export", session };
    }
  };

  for (let at = 0; at < events.length; at += 1) {
    const event = events[at];
    switch (event.e) {
      case "begin": {
        // A begin inside a prompt is made only while one is open (an Export MBF attempt in its dialog).
        if (event.inside && expected.prompt === null) break;
        expected.commands.push({ listing: event.listing ?? false });
        status = module.begun(status, requestOf(latest()), event.listing ?? false, event.inside ?? false);
        if (!event.listing) expected.status = null;
        // Rule 4 (Agent 0, round three): a refusal the open prompt holds is kept apart from a begin inside it; any other
        // statement ends at the begin (rule 2).
        if (!(event.inside && expected.statement?.held)) expected.statement = null;
        if (expected.notice && endsAtNextCommand(expected.notice.source)) expected.notice = null;
        // The prompt stays open across a begin inside it, and its closing speaks through that newer command.
        expected.prompt = event.inside || event.prompt ? latest() : null;
        break;
      }
      case "refusal": {
        // A quit or a close refused while a prompt is open: published under the latest command's ownership (the prompt's,
        // or the latest begin inside it), and held by the prompt.
        if (expected.prompt === null) break;
        seq += 1;
        const message = `quit refused by command ${latest()} (#${seq})`;
        status = module.publishedBy(status, requestOf(latest()), "quit_dialog_open", notDone(message), null, seq, null, session);
        if (module.statementHeld) status = module.statementHeld(status);
        expected.status = { operation: "quit_dialog_open", kind: "not-done", message, write: null };
        expected.statement = { message, by: latest(), held: true };
        break;
      }
      case "settle": {
        // A write's outcome arriving late (Issue 519), by the command `by` back: its done, with its write. The module
        // without the rule (before round three's E1) cannot be asked.
        if (expected.commands.length === 0 || !module.settledLate) break;
        const index = latest() - event.by;
        // A listing writes nothing, so it never settles a write.
        if (index < 0 || expected.commands[index].listing) break;
        seq += 1;
        const message = `save settled late by command ${index} (#${seq})`;
        const writeNumber = ++expected.writes;
        for (let w = 1; w < writeNumber; w += 1) expected.displaced.add(w);
        status = module.settledLate(status, requestOf(index), "save", done(message), " (added)", seq, writeNumber, session);
        // Rules 1 and 2: the owner's outcome is the status, whatever notices or own refusals came while it ran; the
        // statement and the notice stand. An older command's is added to the newer line, which is not the status.
        if (index === latest()) expected.status = { operation: "save", kind: "done", message, write: writeNumber };
        break;
      }
      case "advance":
        // An adopting command (New Blank's Create after its units dialog, an open after its guard) opens a new project
        // session; its ownership is carried, so nothing else changes.
        session += 1;
        break;
      case "settings":
        // A backup settings change, with no write: every pending backup's line is displaced (the session's input).
        for (let w = 1; w <= expected.writes; w += 1) expected.displaced.add(w);
        break;
      case "publish": {
        if (expected.commands.length === 0) break;
        const index = Math.max(-1, latest() - event.by);
        publishAs(index, event.kind, event.elsewhere ?? false, event.write ?? false);
        break;
      }
      case "close-statement":
        if (status.statement) status = module.statementClosed(status, status.statement.seq);
        expected.statement = null;
        break;
      case "close-notice":
        if (status.notice) status = module.noticeClosed(status, status.notice.seq);
        expected.notice = null;
        break;
      case "notice": {
        seq += 1;
        const message = `notice ${event.source} (#${seq})`;
        status = module.noticeSaid(status, message, null, event.source, seq, session);
        expected.notice = { message, source: event.source, session };
        break;
      }
      case "prompt-cancel":
      case "prompt-confirm": {
        // A prompt closes: its command publishes its cancel, or goes on (its progress). Rule 4 is checked below.
        if (expected.prompt === null) break;
        const prompt = expected.prompt;
        const before = expected.statement;
        publishAs(prompt, event.e === "prompt-cancel" ? "cancelled" : "progress", false, false);
        expected.prompt = null;
        // Rule 4: a refusal held while the prompt was open is shown now, however it closed.
        if (before && !(status.statement && status.statement.message === before.message)) return `rule 4 broken at event ${at}: the held refusal "${before.message}" is gone after the prompt's ${event.e}`;
        break;
      }
      case "unwritten":
        // A begun write that ended with nothing written is said as its cancel, by its own command.
        if (expected.commands.length > 0) publishAs(latest(), "cancelled", false, false);
        break;
      case "backup": {
        if (event.write < 1 || event.write > expected.writes) break;
        seq += 1;
        const line = `backup of write ${event.write} not written (#${seq})`;
        if (!event.told) break;
        const lineStood = !expected.displaced.has(event.write);
        status = module.backupTold(status, line, event.write, seq, session, lineStood);
        // Rule 5: told, by its own write: by the toolbar's line where that line stood and that write's save stands, else
        // as a notice (Agent 0, round three: "whenever its line did not stand").
        const stands = lineStood && expected.status?.kind === "done" && expected.status.write === event.write;
        if (!stands) expected.notice = { message: line, source: "late-backup", session };
        break;
      }
    }
    // Rules 1 and 3: the status is the latest command's, and nothing else's.
    const shown = status.command ? { operation: status.command.operation, kind: status.command.outcome.kind, message: status.command.outcome.message } : null;
    const wanted = expected.status ? { operation: expected.status.operation, kind: expected.status.kind, message: expected.status.message } : null;
    if (JSON.stringify(shown) !== JSON.stringify(wanted)) return `rule 1 or 3 broken at event ${at}: the status is ${JSON.stringify(shown)}, the rules say ${JSON.stringify(wanted)}`;
    // Rules 2 and 3: the statement.
    if ((status.statement?.message ?? null) !== (expected.statement?.message ?? null)) return `rule 2 or 3 broken at event ${at}: the statement is ${JSON.stringify(status.statement?.message ?? null)}, the rules say ${JSON.stringify(expected.statement?.message ?? null)}`;
    // Rules 3 and 5: the notice.
    const notice = status.notice ? { message: status.notice.message, source: status.notice.source } : null;
    const wantedNotice = expected.notice ? { message: expected.notice.message, source: expected.notice.source } : null;
    if (JSON.stringify(notice) !== JSON.stringify(wantedNotice)) return `rule 3 or 5 broken at event ${at}: the notice is ${JSON.stringify(notice)}, the rules say ${JSON.stringify(expected.notice)}`;
    // Rule 5 and reader E 4: what the band shows in this session. A notice about a write whatever session followed it;
    // one about a fact of its session only in that session (the withheld run taken as still withheld here).
    if (module.standingNotice) {
      const shownNotice = module.standingNotice(status, session, true)?.message ?? null;
      const wantedShown = expected.notice && (aboutAWrite(expected.notice.source) || expected.notice.session === session) ? expected.notice.message : null;
      if (shownNotice !== wantedShown) return `rule 5 (a write's notice) broken at event ${at}: the band shows ${JSON.stringify(shownNotice)}, the rules say ${JSON.stringify(wantedShown)}`;
    }
  }
  return null;
}

/** A random sequence of up to LENGTH events. */
export function sequence(random: ReturnType<typeof generator>): Event[] {
  const kinds: Kind[] = ["progress", "done", "done-notice", "not-done", "cancelled", "unconfirmed"];
  const sources: NoticeSource[] = ["withheld-run", "retention", "late-backup", "durability"];
  const events: Event[] = [];
  let writes = 0;
  const length = 1 + random.int(LENGTH);
  for (let i = 0; i < length; i += 1) {
    const roll = random.next();
    if (roll < 0.18) events.push({ e: "begin", listing: random.next() < 0.15, prompt: random.next() < 0.35 });
    else if (roll < 0.25) events.push({ e: "begin", inside: true });
    else if (roll < 0.31) events.push({ e: "refusal" });
    else if (roll < 0.33) events.push({ e: "settings" });
    else if (roll < 0.36) events.push({ e: "settle", by: random.next() < 0.75 ? 0 : 1 + random.int(2) });
    else if (roll < 0.39) events.push({ e: "advance" });
    else if (roll < 0.55) {
      const kind = random.pick(kinds);
      const write = kind === "done" && random.next() < 0.6;
      if (write) writes += 1;
      events.push({ e: "publish", by: random.next() < 0.7 ? 0 : 1 + random.int(3), kind, elsewhere: random.next() < 0.4, write });
    } else if (roll < 0.63) events.push({ e: "close-statement" });
    else if (roll < 0.69) events.push({ e: "close-notice" });
    else if (roll < 0.75) events.push({ e: "notice", source: random.pick(sources) });
    else if (roll < 0.81) events.push({ e: "prompt-cancel" });
    else if (roll < 0.86) events.push({ e: "prompt-confirm" });
    else if (roll < 0.9) events.push({ e: "unwritten" });
    else events.push({ e: "backup", write: 1 + random.int(Math.max(1, writes)), told: random.next() < 0.8 });
  }
  return events;
}

/** The readers' sequences that the status module can express, by name. */
export const NAMED: Record<string, Event[]> = {
  // Round one, reader B 6: a refusal, then the withheld run said again (a notice): both stand.
  "round 1, B6: a notice never removes a refusal": [
    { e: "begin" }, { e: "publish", by: 0, kind: "not-done" }, { e: "notice", source: "withheld-run" }
  ],
  // Round one, reader B 6: a Quit refusal published under the Save Model Document prompt (the prompt's command owns the
  // status), then the prompt's Cancel: the refusal is shown when it closes.
  "round 1, B6: a prompt's Cancel never removes the refusal it held": [
    { e: "begin", prompt: true }, { e: "publish", by: 0, kind: "not-done" }, { e: "prompt-cancel" }
  ],
  // Round one, reader B 3: an earlier command's export finishes after a newer command began: a notice; the newer stands.
  "round 1, B3: a late export of an earlier command is a notice": [
    { e: "begin" }, { e: "begin" }, { e: "publish", by: 0, kind: "done" }, { e: "publish", by: 1, kind: "done", elsewhere: true }
  ],
  // Round one, reader B 4 and A 1: a save, then a write that wrote nothing: nothing of the earlier "Saved" stands.
  "round 1, B4: a command that wrote nothing leaves no earlier save standing": [
    { e: "begin" }, { e: "publish", by: 0, kind: "done", write: true }, { e: "begin", prompt: true }, { e: "prompt-cancel" }
  ],
  // Round one, reader B 7: a verified save whose backup is pending; a later refused save; the backup is refused.
  "round 1, B7: a late backup refusal after a refused save is told": [
    { e: "begin" }, { e: "publish", by: 0, kind: "done", write: true }, { e: "begin" }, { e: "publish", by: 0, kind: "not-done" },
    { e: "backup", write: 1, told: true }
  ],
  // Round two, reader D 1: an export closed while finishing; Save Model Document's prompt opens (a begin); the export
  // fails: a notice, never the statement; the prompt's Cancel is the status, with no statement of the export's.
  "round 2, D1: an older export's refusal after a prompt began": [
    { e: "begin" }, { e: "publish", by: 0, kind: "progress" }, { e: "begin", prompt: true },
    { e: "publish", by: 1, kind: "not-done", elsewhere: true }, { e: "prompt-cancel" }
  ],
  // Round two, reader D 2 and reader C 1: an MBF attempt refused, then a retry (a begin) that saves, or is cancelled.
  "round 2, D2 / C1: a retry after a refused attempt, saved": [
    { e: "begin", prompt: true }, { e: "begin" }, { e: "publish", by: 0, kind: "not-done" }, { e: "begin" }, { e: "publish", by: 0, kind: "done" }
  ],
  "round 2, D2 / C1: a retry after a refused attempt, cancelled": [
    { e: "begin", prompt: true }, { e: "begin" }, { e: "publish", by: 0, kind: "not-done" }, { e: "begin" }, { e: "unwritten" }
  ],
  // Round two, reader D 3: a Quit refusal held by Save Model Document's prompt, then the prompt's confirmation.
  "round 2, D3: a prompt's confirmation never removes the refusal it held": [
    { e: "begin", prompt: true }, { e: "publish", by: 0, kind: "not-done" }, { e: "prompt-confirm" }, { e: "publish", by: 0, kind: "done-notice" }
  ],
  // Round two, reader D 4: a verified save whose backup is pending; a later save whose reply is not confirmed; the backup
  // is refused: told.
  "round 2, D4: a backup refusal after a later unconfirmed save is told": [
    { e: "begin" }, { e: "publish", by: 0, kind: "done", write: true }, { e: "begin" }, { e: "publish", by: 0, kind: "unconfirmed" },
    { e: "backup", write: 1, told: true }
  ],
  // Round two, reader C 2: a save stands; an export attempt begins and is closed before its commit (nothing written).
  "round 2, C2: an attempt closed before its commit leaves no earlier save standing": [
    { e: "begin" }, { e: "publish", by: 0, kind: "done", write: true }, { e: "begin", prompt: true }, { e: "begin" }, { e: "unwritten" }
  ],
  // Round two, reader C 4: a Quit refusal held under a save's Replace prompt stays through the save's done, or its cancel.
  "round 2, C4: a held Quit refusal stays through the save's done": [
    { e: "begin" }, { e: "publish", by: 0, kind: "progress" }, { e: "publish", by: 0, kind: "not-done" }, { e: "publish", by: 0, kind: "done", write: true }
  ],
  "round 2, C4: a held Quit refusal stays through the save's cancel": [
    { e: "begin" }, { e: "publish", by: 0, kind: "progress" }, { e: "publish", by: 0, kind: "not-done" }, { e: "publish", by: 0, kind: "cancelled" }
  ],
  // Round three, reader F 1: Export MBF open (its begin); Quit refused (held by the dialog); Choose file and save (an
  // attempt, a begin inside the dialog); the chooser cancelled (the attempt's cancel); the dialog cancelled.
  "round 3, F1: a Quit refusal held by Export MBF's dialog survives an attempt's begin": [
    { e: "begin", prompt: true }, { e: "refusal" }, { e: "begin", inside: true }, { e: "unwritten" }, { e: "prompt-cancel" }
  ],
  // The same, with the attempt refused and a retry: the retry clears the attempt's own refusal (round two's D2), which
  // had replaced the Quit refusal in the one statement slot.
  "round 3, F1: an attempt's own refusal is still cleared by the next attempt": [
    { e: "begin", prompt: true }, { e: "refusal" }, { e: "begin", inside: true }, { e: "publish", by: 0, kind: "not-done" },
    { e: "begin", inside: true }, { e: "unwritten" }, { e: "prompt-cancel" }
  ],
  // Round three, reader F 2: a verified save whose backup is pending; the backup folder chooser opened and cancelled (a
  // settings change, no write); the backup is refused: told as a notice, though the save still stands.
  "round 3, F2: a backup refusal whose line a settings change displaced is told": [
    { e: "begin" }, { e: "publish", by: 0, kind: "done", write: true }, { e: "settings" }, { e: "backup", write: 1, told: true }
  ],
  // Round three, reader E 1 (SEQ-1a, 1b, 1c): a save says it is in progress; while it runs a closed export settles (a
  // notice) and a quit is refused under the save's ownership; a selection moves the session on; the save settles late.
  "round 3, E1: a late settle after a notice and a refused quit is the save's outcome": [
    { e: "begin" }, { e: "publish", by: 0, kind: "progress" }, { e: "notice", source: "retention" },
    { e: "publish", by: 0, kind: "not-done" }, { e: "settle", by: 0 }
  ],
  // Round three, reader E 4 (SEQ-4a): a save stands; New Blank's units dialog opens (a begin); its backup is refused (a
  // notice); Create opens the new project (a new session). The backup's notice is shown.
  "round 3, E4: a backup's notice across a replacing command's prompt is shown": [
    { e: "begin" }, { e: "publish", by: 0, kind: "done", write: true }, { e: "begin", prompt: true },
    { e: "backup", write: 1, told: true }, { e: "prompt-confirm" }, { e: "advance" }, { e: "publish", by: 0, kind: "done" }
  ],
  // SEQ-4b: a closed export's late outcome (an older command's, a notice) while the units dialog is open; Create.
  "round 3, E4: a closed export's notice across a replacing command's prompt is shown": [
    { e: "begin", prompt: true }, { e: "begin", inside: true }, { e: "publish", by: 0, kind: "progress" }, { e: "prompt-cancel" },
    { e: "begin", prompt: true }, { e: "publish", by: 1, kind: "unconfirmed", elsewhere: true }, { e: "prompt-confirm" },
    { e: "advance" }, { e: "publish", by: 0, kind: "done" }
  ],
  // And its converse: the reference inspection's retention ends with its session.
  "round 3, E4: a notice of a fact of the earlier session is not shown in the next": [
    { e: "begin" }, { e: "notice", source: "retention" }, { e: "begin", prompt: true }, { e: "prompt-confirm" }, { e: "advance" }
  ]
};

describe("the status module's invariants (DEL-07-11 REQ-011, Agent 0)", () => {
  it.each(Object.entries(NAMED))("%s", (_name, events) => {
    expect(check(events)).toBeNull();
  });

  it(`hold over ${SEQUENCES} generated sequences of up to ${LENGTH} events (seed ${SEED})`, () => {
    const random = generator(SEED);
    for (let n = 0; n < SEQUENCES; n += 1) {
      const events = sequence(random);
      const broken = check(events);
      if (broken) throw new Error(`sequence ${n} of seed ${SEED}: ${broken}\n${JSON.stringify(events)}`);
    }
  });
});
