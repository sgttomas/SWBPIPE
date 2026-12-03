// DEL-07-11 REQ-011: the words a person reads about a project command's outcome, in the band under the toolbar, beside
// the project's name, on the toolbar's backup line and on the Results item. The words are Agent 0's (the wording piece,
// decisions 1 to 3); the owner may reverse any of them. Nothing else in the desktop writes these sentences: producers
// keep their own sentence as the project line's message (option B), and hand the band a `Said` built here, by kind and
// code. The compiler holds that: a `Said` is made only by this module (`issued`), and a statement or notice requires one.
//
// The form (Agent 0):
//  1. A statement is LEAD, colon, reason; what to do; CODE; Details. The lead is the status's words beside the name
//     (`projectOutcome.ts`). The desktop's own words never say the outcome again and never name a command the person
//     did not choose. A service's sentence is carried whole.
//  2. The default reason is the service's own message, its code moved to the code element, backticks and a leading
//     "<Name>Error: " dropped, its first letter fitted. No reason: the lead and a period.
//  3. A refusal with one diagnostic takes its message as the reason; with several, "<file> was refused for N reasons."
//     (no file: "the document"), no code on the first line, every diagnostic behind Details.
//  4. A failure with no code: "<what> could not be <read / written / stored / imported>."; the failure behind Details.
//  5. An unconfirmed write: "SWBPIPE could not confirm the store's answer, so <what> may or may not have been <done>.",
//     then, for a guarded command, what did not happen, then "To check, …", naming what to look for.
//  6. A notice takes the same form without a lead, and does not say the status again.
//  7. Menu paths as the product writes them ("File > Name…"); the solve verb is the toolbar's ("Run").
//  8. No empty part is joined, and a part's own closing period is not doubled.
// Details holds the session's message word for word, exactly as the Project page shows it, and the service's own
// sentence where the message does not carry it: nothing is stripped, cleaned or cut out of a Details paragraph, so a name
// is never altered and nothing readable before is unreachable (Agent 0, decisions 15, item 1, withdrawing commit 12's
// wrapper stripping). The first line is ours and clean; the no-backticks rule is for our words only.

import { CLEAR_CONTROLS, reasonsOf, type ApplyFinding, type ApplyOutcome } from "./applyOutcome";

declare const issued: unique symbol;

/** What the band shows of one publication: the first line after the lead (a notice's whole first line), the code
 * element at its end, and the paragraphs behind Details. `unconfirmed` keeps an unconfirmed write's first sentence and
 * its check apart, so that a command that ran the write first can say what it did not do between them (rule 5). */
export type Said = Readonly<{
  line: string;
  code: string | null;
  details: readonly string[];
  unconfirmed?: Readonly<{ head: string; check: string }>;
}> & { readonly [issued]: true };

/** An Apply's findings behind Details (round one's second reader, SF2): every occurrence, as many as the first line
 * counts, a repeat included; only an empty item is left out. */
function saidEvery(line: string, code: string | null, details: readonly (string | null | undefined)[]): Said {
  return { line, code, details: details.filter((item): item is string => typeof item === "string" && item.trim() !== "") } as unknown as Said;
}

function said(line: string, code: string | null, details: readonly (string | null | undefined)[], unconfirmed?: { head: string; check: string }): Said {
  // Word for word: an empty item and an exact repeat (of the first line or of an earlier item) are the only ones left out.
  const kept = details.filter((item, index, all): item is string => typeof item === "string" && item.trim() !== "" && item !== line && all.indexOf(item) === index);
  return (unconfirmed ? { line, code, details: kept, unconfirmed } : { line, code, details: kept }) as unknown as Said;
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 8 and rule 2's cleaning: each done in one place.

/** A service's text as a person reads it: backticks dropped where they mark a token (a pair around it, between a space
 * or an opening mark and a space or a closing mark), never a backtick inside a name or a value (Agent 0: a name is shown
 * exactly as it is); and one leading "<Name>Error: " (a thrown object's class, from `String(error)`) dropped. */
export function plain(text: string): string {
  return text.replace(/(^|[\s([{"'])`([^`\n]+)`(?=$|[\s.,;:!?)\]}"'…])/g, "$1$2").replace(/^\s*[A-Z]?[A-Za-z]*Error: /, "").trim();
}

/** One sentence of a join: trimmed, its own closing periods dropped, and one period put back. */
export function sentence(text: string): string {
  const trimmed = text.trim().replace(/\.+$/, "").trimEnd();
  if (trimmed === "") return "";
  return /[?!]$/.test(trimmed) ? trimmed : `${trimmed}.`;
}

/** Sentences joined with a space; an empty part is left out with its punctuation (rule 8). */
export function join(...parts: readonly (string | null | undefined | false)[]): string {
  return parts.filter((part): part is string => typeof part === "string" && part.trim() !== "").map(sentence).filter(Boolean).join(" ");
}

/** A leading code ("STORED-RUN-NOT-HELD: …"), and the text after it. */
export function codeOf(text: string): { code: string | null; rest: string } {
  const match = /^([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)+)(?: \([^)]*\))?:\s*/.exec(text);
  return match ? { code: match[1], rest: text.slice(match[0].length) } : { code: null, rest: text };
}

/** The first letter fitted: lower after a lead's colon, upper at a notice's start. A word in capitals (a code, "SWBPIPE",
 * "MBF"), a word with a capital after its first letter ("SQLite") and a quoted or file name are left as they are. */
export function fitted(text: string, lower: boolean): string {
  const first = text.charAt(0);
  if (!/[A-Za-z]/.test(first)) return text;
  const word = /^[A-Za-z][A-Za-z0-9-]*/.exec(text)?.[0] ?? first;
  if (word.length > 1 && word === word.toUpperCase()) return text;
  // A word with a capital after its first letter ("SQLite", "IDs") is a name: left as it is (round two, Gemini's nit).
  if (/^[A-Za-z][a-z0-9-]*[A-Z]/.test(word)) return text;
  if (/\.[A-Za-z0-9]+$/.test(/^\S+/.exec(text)?.[0] ?? "")) return text;
  return (lower ? first.toLowerCase() : first.toUpperCase()) + text.slice(1);
}

// ---------------------------------------------------------------------------------------------------------------------
// The form's builders.

/** Rule 2: the service's own message, carried whole as the reason (its code moved, `strip`: the refusal's own leading
 * words, which the lead already says). With nothing left, the lead and a period. */
export function fromService(message: string, strip: readonly string[] = []): Said {
  let text = plain(message);
  for (const words of strip) {
    if (text === words || text === `${words}.`) { text = ""; break; }
    if (text.startsWith(`${words}: `)) { text = text.slice(words.length + 2); break; }
  }
  const { code, rest } = codeOf(text);
  return said(rest ? join(fitted(rest, true)) : "", code, [message]);
}

/** The leads a refusal in the desktop's own words starts with: rule 1 drops them, since the lead says them ("Not created"
 * under Save as New's "Not saved" too: (d), "create" is not said to a person who chose Save). */
const OWN_REFUSAL_WORDS = ["Not saved as a new project", "Not saved", "Not created as a new project", "Not created", "Not opened", "Not imported", "Not quit", "Window not closed", "Import not adopted"];

/** Rules 1 and 2 for the desktop's own refusal sentence: its leading refusal words dropped, its code moved. */
export const ownRefusal = (message: string) => fromService(message, OWN_REFUSAL_WORDS);

/** Details as the band assembles it (commit 13, the launched N1): a paragraph wholly contained, word for word, in another
 * paragraph of the same Details is not shown again; the longer one stays, so every word stays reachable. Of two equal
 * paragraphs the first stays. */
export function withoutContained(paragraphs: readonly string[]): string[] {
  return paragraphs.filter((paragraph, index) => !paragraphs.some((other, at) =>
    at !== index && (other === paragraph ? at < index : other.length > paragraph.length && other.includes(paragraph))));
}

/** More behind Details (the whole of an open's line, where its notice says only the withheld run). */
export function alsoBehind(base: Said, ...details: readonly string[]): Said {
  return said(base.line, base.code, [...base.details, ...details], base.unconfirmed);
}

/** Rule 6's default: a notice in the service's own words (its code moved), first letter up. */
export function noticeFromService(message: string, details: string | null = null): Said {
  const { code, rest } = codeOf(plain(message));
  return said(join(fitted(rest, false)), code, [message, details]);
}

/** A diagnostic as Details lists it. */
export type Diagnostic = Readonly<{ code: string; path?: string; message: string }>;
const listed = (item: Diagnostic) => `${item.code}${item.path ? ` at ${item.path}` : ""}: ${item.message}`;

/** The bounded reply's own count of the diagnostics it did not name (`SAVE-DIAGNOSTICS-NOT-SHOWN`, "86 more of the 150
 * diagnostics were not shown; the first 64 are."): the service's total, read where the service puts it. */
export const DIAGNOSTICS_NOT_SHOWN = "SAVE-DIAGNOSTICS-NOT-SHOWN";
function serviceTotal(diagnostics: readonly Diagnostic[]): number {
  const summary = diagnostics.find((item) => item.code === DIAGNOSTICS_NOT_SHOWN);
  const total = summary ? /^\d+ more of the (\d+) diagnostics\b/.exec(summary.message)?.[1] : undefined;
  return total ? Number(total) : diagnostics.length;
}

/** Rule 3. `subject`: the file's name, shown exactly as it is (never fitted), or a noun where there is none ("the
 * document"). The count is the service's total (Agent 0), not the number of items the bounded reply named. */
export function fromDiagnostics(subject: string | null, diagnostics: readonly Diagnostic[], service: string | null = null): Said {
  if (diagnostics.length === 0) return said("", null, [service]);
  if (diagnostics.length === 1) {
    const [only] = diagnostics;
    return said(join(fitted(plain(only.message), true)), only.code, [service, listed(only)]);
  }
  const named = subject && subject.trim() !== "" ? subject : "the document";
  return said(join(`${named} was refused for ${serviceTotal(diagnostics)} reasons`), null, [service, ...diagnostics.map(listed)]);
}

/** Rule 4, or rule 2 where the failure carries a code: `line` is the hand-given sentence for a failure with none
 * (Agent 0: B31's line "is used only for a failure with no code; a coded refusal takes rule 2"). */
export function failed(failure: string | null, line: string, service: string | null = null): Said {
  const text = failure ? plain(failure) : "";
  const { code, rest } = codeOf(text);
  if (code) return said(rest ? join(fitted(rest, true)) : "", code, [service, failure]);
  return said(join(line), null, [service, failure]);
}

/** Rule 4's sentence. */
export const couldNot = (what: string, verb: "read" | "written" | "stored" | "imported" | "written to a file") => `${what} could not be ${verb}`;

/** A first line that carries another refusal's code and words behind Details (B13: the Save first's refusal). */
export function carrying(base: Said, code: string | null, details: readonly string[]): Said {
  return said(base.line, code ?? base.code, [...details, ...base.details]);
}

/** As the service said it, untouched (the reference inspection's retention, already in this form). */
export function asSaid(line: string, details: string | null = null): Said {
  return said(line, null, [details]);
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 5: an unconfirmed write.

/** What a guarded command did not do when its Save first was not confirmed (Agent 0; the autosave's and the handoff's
 * accepted from the table). */
export const DID_NOT = {
  quit: "SWBPIPE did not quit.",
  close: "The window was not closed.",
  "open-project": "The project was not opened.",
  "open-document": "The document was not opened.",
  "open-autosave": "The autosave was not opened.",
  import: "The file was not imported.",
  "new-blank": "The new project was not created.",
  handoff: "The handoff package was not saved.",
  /** History's Open State (Agent 0, decisions 21, in the panel's own word). */
  "open-state": "The saved state was not opened."
} as const;
export type GuardedCommand = keyof typeof DID_NOT;

const UNCONFIRMED = "SWBPIPE could not confirm the store's answer";
const CHECK_PROJECT = "To check, open File > Open Local Project… and look at when the project was last saved.";

/** The ingress's refusal of a raw-body command sent after the page's IPC fell back to postMessage (Tauri 2.11.1's
 * `ipc-protocol.js`): the first send may have committed, and the page can no longer send any raw-body command, so no
 * write to disk works in this window until it is reloaded (the wording piece's sixth commit; Agent 0's words). */
export const RAW_BODY_REQUIRED = "INGRESS-RAW-BODY-REQUIRED";
/** A failure's text with what the transport puts before the service's code dropped: a thrown object's class
 * ("Error: ") and the ingress's error kind ("INVALID_REQUEST: "). */
const atCode = (failure: string) => plain(failure).replace(/^INVALID_REQUEST: /, "");
/** A failure's code, read only where the service puts it: at the start of its text, after the transport's own prefix
 * (Agent 0: never searched for in the whole text, so an identifier that contains a code changes nothing). */
export const failureCode = (failure: string | null | undefined) => (failure ? codeOf(atCode(failure)).code : null);
/** Whether a failure is that refusal (it arrives as "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: …"). */
export const isRawBodyRefusal = (failure: string | null | undefined) => failureCode(failure) === RAW_BODY_REQUIRED;
/** Agent 0's middle for a window that can no longer write: once, here, because the next piece's notice reuses it. Every
 * writer of the model takes the raw route and is refused (project save and Save as New, model document, recovery export,
 * handoff, autosave, backup, model states, MBF export); an ordinary JSON command (a stored library's deletion) still
 * changes the store, and Undo, Redo and an open of a model document still change the model in the page. */
const CANNOT_WRITE = "can no longer save or export the model, or apply a change to it";
const UNSAVED_LOST = "Anything still unsaved in it will be lost when it is reloaded.";
export const WINDOW_CANNOT_WRITE = join(`This window ${CANNOT_WRITE}.`, UNSAVED_LOST);
/** The band's notice when the window can no longer write (DEL-07-07, Agent 0's decision and words): the window's state
 * and the one thing that is always right, whatever raised it (a model never stored has no project to open). CODE;
 * Details: the service's sentence. Said at once, the first time any command meets the refusal. The code is the refusal's
 * own: INGRESS-RAW-BODY-REQUIRED, or PREVIEW-SOLVE-RAW-BODY-REQUIRED where a solve's start met it first. */
const RELOAD = "Reload the window or restart SWBPIPE.";
export const windowCannotWriteNotice = (service: string): Said => said(join(WINDOW_CANNOT_WRITE, RELOAD), failureCode(service) ?? RAW_BODY_REQUIRED, [service]);
/** After that refusal, an edit refused (Validate or Apply, from the operation panel, a draft or an editor) and the
 * autosave line take a short form (Agent 0's words). The edit's says what to do itself (round one's B5: the notice it
 * once pointed to can be closed) and is one constant with a read-only quantity cell's; the edit's own native sentence is
 * the line's title and accessible description, as the autosave line's is. The autosave's is "not confirmed": the
 * autosave call that itself met the fault may have been written before its reply was lost. */
export const EDIT_CANNOT_WRITE = join("This window can no longer check or apply a change to the model.", RELOAD);
export const AUTOSAVE_CANNOT_WRITE = "Autosave not confirmed: this window can no longer save.";
/** A table's footer when its quantity sort could not be made because the window can no longer write (Agent 0's words, for
 * INGRESS-RAW-BODY-REQUIRED only; any other conversion failure keeps the table's own sentence). A read-only quantity
 * cell's title is the edit's short form, `EDIT_CANNOT_WRITE`. */
export const SORT_CANNOT_WRITE = join("Quantity sort unavailable in this window; showing input order.", RELOAD);
const STAYED = "This window stayed on your model.";
/** On the raw-body refusal the notice stands (DEL-07-07), so the command's statement says only its own outcome and its
 * own check, after the reload the notice asks for (Agent 0's five forms). The window's state is the notice's alone. One
 * form for every save of the project, a first save included: true on every path, with no test of whether the model was
 * ever stored (Agent 0, finding 13); PR 687's "shows when the project was last saved" is folded into it. */
const AFTER_RELOAD_LISTED = "After reloading, use File > Open Local Project… to see whether the project is listed and when it was last saved.";
const AFTER_RELOAD_COPY = "After reloading, look for the copy.";
const AFTER_RELOAD_BLANK = "After reloading, look for the new project.";
const AFTER_RELOAD_PLACE = "After reloading, look for it where you chose to save it, if you chose a place.";
/** A time as the project listing writes it (`formatAutosaveTime`, ProjectPage.tsx), to the minute, in the same local
 * zone: the listing shows each project's store stamp so, and the attempt's send time is shown so here. */
export function atTheMinute(unixMillis: number): string {
  const at = new Date(unixMillis);
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())} ${pad(at.getHours())}:${pad(at.getMinutes())}`;
}
/** The check for a copy and for a new blank (Agent 0, decisions 10): the listing's own word and the attempt's time, since
 * a name alone is inconclusive (a copy shares its source's name; a new blank's default name repeats). `sentAt`: when
 * the attempt was sent; the store stamps its write moments later, so "about". */
export const checkSentence = (name: string, sentAt: number) => `To check, look in File > Open Local Project… for "${name}" saved at about ${atTheMinute(sentAt)}. More than one project can match a name and a time.`;
/** The recover control as the product renders it: its label, and where it is by the name a person sees or a screen
 * reader announces (`AutosaveSettingsControl.tsx`, in the toolbar's Appearance control, `ShellToolbar.tsx`). The
 * module's control test looks both up in the rendered shell. */
export const RECOVER_CONTROL = { label: "Recover autosave…", place: "Appearance on the toolbar" } as const;
/** Behind Details with the raw-body forms (Agent 0's words, decisions 15 and 16, the same as LIM-055's: offered at the open
 * when written at or after the last save's second and holding a different model, `recordStanding` and `classifyRecords`,
 * autosaveRecovery.ts; "Recover autosave…" passes no stored hash, so it offers every record listed, newest first,
 * `recoverAutosave`, useAutosave.ts). */
export const RAW_BODY_AUTOSAVE = join(
  // Round two's B4 (Agent 0's words): the Recover sentence first, with the native listing's newest 1,024
  // (`MAX_LISTED_AUTOSAVES`); then the offer an open makes, from those listed, each in turn.
  `${RECOVER_CONTROL.label} in ${RECOVER_CONTROL.place} offers the autosaves kept, newest first, up to the newest 1,024`,
  "When the project is opened, each of those written at or after the project's last save that holds a different model is offered, newest first"
);

/** What an unconfirmed write's statement is built from (Agent 0: repaired where the statement is built, so that no caller
 * can drop the service's words): `message`, the desktop's own sentence for the outcome (the project line's); `failure`,
 * the service's own sentence where there is one; `code`, the service's code (read from `failure` where it puts it,
 * unless given); `also`, more of the service's words (a Save first's Details). Details holds them all, word for word. */
export type UnconfirmedWrite = Readonly<{ message: string; failure?: string | null; code?: string | null; also?: readonly string[] }>;
/** A copy's or a new blank's write: also when it was sent, for its check. */
export type UnconfirmedNamedWrite = UnconfirmedWrite & Readonly<{ sentAt: number }>;
const codeOfWrite = (write: UnconfirmedWrite) => (write.code !== undefined && write.code !== null ? write.code : failureCode(write.failure));
const detailsOf = (write: UnconfirmedWrite, ...after: readonly (string | null)[]) => [write.message, write.failure, ...(write.also ?? []), ...after];

/** B9 and its family (save, Save as New in place, a guarded command's Save first): the project may or may not have
 * been written. On the raw-body refusal, the lead and the code say why, and the notice says the window's state
 * (DEL-07-07): the statement is the outcome and its own check after the reload. */
export function projectUnconfirmed(write: UnconfirmedWrite, didNot: GuardedCommand | null = null): Said {
  const code = codeOfWrite(write);
  if (code === RAW_BODY_REQUIRED) {
    const head = "the project may or may not have been written.";
    const check = AFTER_RELOAD_LISTED;
    return said(join(head, didNot && DID_NOT[didNot], check), code, detailsOf(write, RAW_BODY_AUTOSAVE), { head, check });
  }
  const head = `${UNCONFIRMED}, so the project may or may not have been written.`;
  return said(join(head, didNot && DID_NOT[didNot], CHECK_PROJECT), code, detailsOf(write), { head, check: CHECK_PROJECT });
}

/** B12 (`didNot` null: "This window stayed on your model.") and B15 (a guarded command's Save first): a copy. */
export function copyUnconfirmed(name: string, write: UnconfirmedNamedWrite, didNot: GuardedCommand | null = null): Said {
  const code = codeOfWrite(write);
  if (code === RAW_BODY_REQUIRED) {
    const head = `the copy "${name}" may or may not have been saved.`;
    return said(join(head, didNot ? DID_NOT[didNot] : STAYED, AFTER_RELOAD_COPY), code,
      [checkSentence(name, write.sentAt), ...detailsOf(write, RAW_BODY_AUTOSAVE)], { head, check: AFTER_RELOAD_COPY });
  }
  const head = `${UNCONFIRMED}, so the copy "${name}" may or may not have been saved.`;
  const check = checkSentence(name, write.sentAt);
  return said(join(head, didNot ? DID_NOT[didNot] : STAYED, check), code, detailsOf(write), { head, check });
}

/** B32: a New Blank whose create was not confirmed (the raw-body form shortened, Agent 0, decisions 10). */
export function blankUnconfirmed(name: string, write: UnconfirmedNamedWrite): Said {
  const code = codeOfWrite(write);
  if (code === RAW_BODY_REQUIRED) {
    return said(join(`the new project "${name}" may or may not have been stored.`, STAYED, AFTER_RELOAD_BLANK), code, [checkSentence(name, write.sentAt), ...detailsOf(write)]);
  }
  return said(join(`${UNCONFIRMED}, so the new project "${name}" may or may not have been stored.`, STAYED, checkSentence(name, write.sentAt)), code, detailsOf(write));
}

/** Save Model Document, the handoff's package write and the recovery export refused INGRESS-RAW-BODY-REQUIRED (Agent 0's
 * words, lead "Save not confirmed"): the file may have been written by the first send. Each chooses its place in the
 * native command, so the desktop does not know the file's name when the refusal comes; the noun stands for it. */
const WRITER = {
  "model-document": { noun: "the model document" },
  handoff: { noun: "the handoff package" },
  "stored-document": { noun: "the stored model's file" }
} as const;
export function writerUnconfirmed(what: keyof typeof WRITER, failure: string, name: string | null = null): Said {
  const { noun } = WRITER[what];
  return said(join(`SWBPIPE could not confirm whether ${name ?? noun} was written`, AFTER_RELOAD_PLACE), failureCode(failure), [failure]);
}

/** Where a saved state is found (Agent 0, decisions 20 and 21: the panel's rendered title, `HistoryPanel.tsx`, on the
 * page File > Open Local Project… shows, headed "Project"; the controls test looks both up). */
export const SAVED_STATES_PLACE = "After you open the project with File > Open Local Project…, its saved states are listed under Model History on the Project page.";
/** DEL-07-07 (Agent 0, the sixth form): the check of the basis write refused INGRESS-RAW-BODY-REQUIRED below, its first
 * line's last sentence, after the reload the notice asks for. */
export const SAVED_STATES_AFTER_RELOAD = "After reloading, open the project to see its saved states under Model History.";
/** The handoff's basis write, told as itself (Agent 0, decisions 20, Q2; round two's finding 3): (a) refused
 * INGRESS-RAW-BODY-REQUIRED, the basis state may have been saved by the first send and the package was not written.
 * `raw` false: its reply came back and could not be read (Agent 0, decisions 24, S3): the window can still write, so the
 * first sentence alone. */
export function basisUnconfirmed(failure: string | null, raw = true): Said {
  const head = "the handoff's basis state may or may not have been saved, and its package was not written";
  // DEL-07-07 (Agent 0, the sixth form): on the raw-body refusal, the outcome and its own check; the notice holds the
  // window's state.
  return raw ? said(join(head, SAVED_STATES_AFTER_RELOAD), failureCode(failure), [failure]) : said(join(head), failureCode(failure), [failure, SAVED_STATES_PLACE]);
}
/** S1 (Agent 0, decisions 24): the package refused after the basis state was saved for it; the native sentence behind
 * Details (`details`, word for word). */
export function packageRefusedBasisKept(basisName: string, code: string | null, details: readonly string[]): Said {
  return said(join(`the handoff package was not written; the basis state "${basisName}" saved for it stays saved`), code, details);
}
/** Commit 17, class (ii) (Agent 0, decision 25): a package refusal whose native sentence says the package is, or may be,
 * at the destination, or one that cannot be placed with certainty: "Save not confirmed". */
export function packageMayBeThere(basisName: string | null, code: string | null, details: readonly string[]): Said {
  // Commit 18 (Agent 0, decision 26): true before and after the chooser, the export's own conditional.
  return said(join("the handoff package may have been written", "If you chose a place for it, check there before saving it again", basisName !== null ? basisStaysSaved(basisName) : null), code, details);
}
/** S1, the native folder chooser cancelled after the basis state was saved: a notice of the write the command made (the
 * status stays "Not saved: cancelled", which takes no statement, AC-010). */
export function basisKeptNotice(basisName: string, service: string): Said {
  return said(join("The handoff package was not saved", basisStaysSaved(basisName)), null, [service]);
}
/** The basis state a handoff saved, named, staying saved (one sentence for every form that says it). */
const basisStaysSaved = (basisName: string) => `The basis state "${basisName}" saved for it stays saved`;
/** Round one, B3 (Agent 0's words): a write begun after the window could no longer write reached nothing in the store
 * (`nativeIngress.ts`, `refusalIsCertain`). The lead is the writer's own not-done status word ("Not saved", or New
 * Blank's "Not created"); the code last; the service's sentence behind Details. Every writer with a raw-body form takes
 * it: Save, Save as New, New Blank, the model document, the stored model's file and the handoff. */
const CANNOT_SAVE_OR_EXPORT = "this window can no longer save or export the model";
export function certainNotWritten(service: string): Said {
  return said(join(`${CANNOT_SAVE_OR_EXPORT}, so this attempt wrote nothing`), failureCode(service), [service]);
}
/** The handoff whose basis state this command saved, its call having returned before the fault, and whose package was
 * then refused for certain (Agent 0): the basis state is named, and stays saved. */
export function packageCertainBasisKept(basisName: string, service: string): Said {
  return said(join(`${CANNOT_SAVE_OR_EXPORT}, so the handoff package was not written`, basisStaysSaved(basisName)), failureCode(service), [service]);
}
/** Round two's B1 (Agent 0's words): the handoff tells the whole command. Its project saved first, that save having
 * returned confirmed, and then its basis or package refused for certain: the project only, or the project and the basis
 * state this command saved for it. */
export function handoffCertainProjectSaved(basisName: string | null, service: string): Said {
  return said(join(`${CANNOT_SAVE_OR_EXPORT}, so the handoff package was not written`,
    basisName === null ? "The project was saved first" : `The project was saved first, and the basis state "${basisName}" saved for it stays saved`),
  failureCode(service), [service]);
}
/** PR 689's final repair, item 1 (Agent 0's words): New Blank whose guard saved the project first, that save having
 * returned confirmed, and whose create was then refused for certain. */
export function blankCertainProjectSaved(service: string): Said {
  return said(join(`${CANNOT_SAVE_OR_EXPORT}, so the new project was not created`, "The project was saved first"), failureCode(service), [service]);
}
/** S4 (Agent 0, decisions 24): an import whose chosen file or identity file changed or went between review and Adopt;
 * the first line ours, the native sentence behind Details. Null for any other refusal. */
export const IMPORT_SOURCE_CHANGED = "MBF-IMPORT-SOURCE-CHANGED";
export function importRefusedByCode(diagnostics: readonly Diagnostic[], service: string): Said | null {
  if (diagnostics.length !== 1 || diagnostics[0].code !== IMPORT_SOURCE_CHANGED) return null;
  // Commit 17 (Agent 0, decision 25, B): one sentence true of every cause (changed, removed, or not looked up).
  return said(join("SWBPIPE could not confirm that the chosen file and its identity file are as they were when reviewed", "Use File > Import MBF… to choose a file"), IMPORT_SOURCE_CHANGED, [service, listed(diagnostics[0])]);
}
/** (b) The basis write failed otherwise: nothing of the handoff was saved. */
export function basisNotSaved(failure: string | null, service: string): Said {
  return said(join("the handoff's basis state was not saved, so its package was not written"), failureCode(failure), [service, failure]);
}

/** An unconfirmed write's statement with what a command that ran it first did not do (rule 5). */
export function withDidNot(write: Said, didNot: GuardedCommand): Said {
  if (!write.unconfirmed) return write;
  return said(join(write.unconfirmed.head, DID_NOT[didNot], write.unconfirmed.check), write.code, write.details, write.unconfirmed);
}

/** B17 and its command forms (Agent 0): the write is this write's own, and its reply did not confirm all it carried. Only a
 * new save, which writes and confirms again, clears it; the sentence promises nothing about its result. */
export const SAVE_AGAIN = "Save again to try once more.";
export function notAllConfirmed(didNot: GuardedCommand, service: string): Said {
  return said(join("the project was written, but the save did not confirm everything it was to keep", DID_NOT[didNot], SAVE_AGAIN), null, [service]);
}

// ---------------------------------------------------------------------------------------------------------------------
// Agent 0's sentences, by kind and code.

/** Agent 0, commit 13 (13c): no sentence ends on a label that ends in an ellipsis; it is turned, the label first or in
 * the middle. */
const KEEP_EDITS = "use File > Save Model Document… to keep your edits";
const SAVE_AS_NEW = "keep this model as a new project with File > Save as New Local Project";

/** A save refused by its code (B1, B2, B2c); null: no sentence of its own (rule 2 then). */
export function saveRefusedByCode(code: string | null, service: string): Said | null {
  switch (code) {
    case "STORED-RESULT-READ-FAILED":
    case "STORED-RESULT-RESTORE-REFUSED":
      return said(join("this project's stored run was not opened, and saving now would replace it with no result", `Run the model, then save; or ${KEEP_EDITS}`), code, [service]);
    case "STORED-RUN-NOT-REPLACED":
      return said(join("this project holds a stored run, and this save has no complete run to put in its place", `Run the model, then save; or ${SAVE_AS_NEW}`), code, [service]);
    case "STORED-RUN-NOT-HELD":
      return said(join("this project holds a stored run that this window does not hold, and this save has no complete run to put in its place", `Run the model, then save; or ${KEEP_EDITS}`), code, [service]);
    default:
      return null;
  }
}

/** A save's failure (B1, B2, B2c by code; rule 2 for another code; rule 4 without one). */
export function saveFailed(failure: string | null, service: string, what = "the project"): Said {
  const { code } = codeOf(failure ? plain(failure) : "");
  return saveRefusedByCode(code, service) ?? failed(failure, couldNot(what, "written"), service);
}

/** B23. */
export const projectNotFound = (service: string, projectId: string | null) => said(join("the project was not found in the local store"), null, [service, projectId]);

/** B28: an MBF import that failed (a coded failure takes rule 2). */
export const importFailed = (fileName: string | null, failure: string | null, service: string) =>
  failed(failure, couldNot(fileName && fileName.trim() !== "" ? fileName : "the file", "imported"), service);

/** B31: a New Blank whose create failed (a coded failure takes rule 2). */
export const blankFailed = (failure: string | null, service: string) => failed(failure, couldNot("the new project", "stored"), service);

/** B42: an export whose outcome is not known. `native`: the service's own sentences, which the message gives in the
 * product's words instead (round two's finding 6): handed over as their own field, shown beside the message. */
export const exportUnconfirmed = (code: string | null, service: string, native: readonly string[] = []) => said(
  join("SWBPIPE could not confirm whether the export wrote its files", "If you chose a folder for it, look there for the model batch file and its identity file", "Reload the window or restart SWBPIPE to export again"),
  code, [service, ...native]
);

/** B36 (accepted as drafted): why the handoff package was not written, after its own refusal or its save-first's. */
export const HANDOFF_NOT_WRITTEN = {
  "dialog-changed": "the working model changed while the dialog was open",
  "save-not-made": "the local project's save did not go ahead, so it has no basis state",
  "save-unconfirmed": "the local project's save could not be confirmed",
  "saved-changed": "the working model changed while the local project was saved",
  busy: "another project operation is in progress; try again when it finishes"
} as const;
/** `why`: one of B36's reasons, or a copy's own sentence (`copyNotTakenUpSentence`, which names the copy). */
export function handoffNotWritten(why: keyof typeof HANDOFF_NOT_WRITTEN | { copy: string }, service: string, code: string | null = null, extra: readonly string[] = []): Said {
  const reason = typeof why === "string" ? HANDOFF_NOT_WRITTEN[why] : why.copy;
  return said(join(`the handoff package was not written: ${reason}`), code, [service, ...extra]);
}

/** A save's Replace cancelled at its conflict: the stored project kept (not shown in the band; a command that ran the
 * save first says it, B37c). */
export const keptStored = (name: string, service: string) => said(join(`the stored project "${name}" was kept`), null, [service]);

/** B37c: the save-first's Replace cancelled (the stored project kept), so the handoff package was not saved. */
export const handoffAfterKept = (kept: Said, service: string) => said(join(`${sentence(kept.line).replace(/\.$/, "")}, so the handoff package was not saved`), null, [...kept.details, service]);

/** N1 to N3: a stored run withheld at an open (the notice). */
export function withheldRun(kind: "refused" | "unread" | "too-large", code: string | null, service: string, sizes: readonly [string, string] | null = null): Said {
  const open = "The model is open for editing.";
  const runThenSave = "To save the project, run the model first; the new run replaces the stored one.";
  switch (kind) {
    case "refused":
      return said(join("This project's stored run was not opened", open, runThenSave), code, [service]);
    case "unread":
      return said(join("This project's stored run could not be read", open, "Open the project again to try once more; to save the project, run the model first, and the new run replaces the stored one"), code, [service]);
    case "too-large":
      return said(join(`This project's stored run is too large to show${sizes ? ` (${sizes[0]}; the limit is ${sizes[1]})` : ""}`, open), code, [service]);
  }
}

/** N5 to N8: a file written whose folder's update could not be confirmed (Agent 0's words after the second reader: a
 * sync that timed out may still finish, and while it runs the next save's sync is suppressed and reports the same
 * uncertain durability, so the notice returns; `atomic_report_package_save.rs` `WorkerAlreadyActive`). */
export function notSafelyOnDisk(what: "model-document" | "handoff" | "stored-document" | "mbf", name: string, service: string): Said {
  const checkAgain = "Save it again to check once more; if this notice returns, it is still not confirmed";
  switch (what) {
    case "model-document":
      return said(join(`SWBPIPE could not confirm that ${name} is safely on disk`, "The file could be lost if the computer stops suddenly", checkAgain), null, [service]);
    case "handoff":
      return said(join(`SWBPIPE could not confirm that the handoff package ${name} is safely on disk`, "The handoff package could be lost if the computer stops suddenly", checkAgain), null, [service]);
    case "stored-document":
      return said(join(`SWBPIPE could not confirm that ${name} is safely on disk`, "The file could be lost if the computer stops suddenly", "The stored model was not opened: add project.units to the file, then use File > Open Model Document… to open it"), null, [service]);
    case "mbf":
      return said(join(`SWBPIPE could not confirm that ${name} and its identity file are safely on disk`, "Export again to check once more; if this notice returns, they are still not confirmed"), null, [service]);
  }
}

/** N9: a copy written and not taken up. */
export function copyNotSwitched(name: string, why: "entered" | "changed", service: string, id: string): Said {
  return said(why === "entered"
    ? join(`This window did not switch to the copy "${name}": work was entered while it was written`, "The working model and that work were kept here; File > Open Local Project… lists the copy")
    : join(`This window did not switch to the copy "${name}": the working model changed while it was written, and the copy holds the model as it was`, "The working model was kept here; File > Open Local Project… lists the copy"),
  null, [service, id]);
}

/** N10: a New Blank stored and not opened. */
export function blankNotOpened(name: string, workEntered: boolean, code: string, service: string, id: string): Said {
  return said(workEntered
    ? join(`The new blank project "${name}" was not opened, because work was entered while it was being created`, "This window keeps the working model and that work", `Use File > Open Local Project… to open "${name}"`)
    : join(`The new blank project "${name}" was not opened, because the model changed while it was being created`, "This window keeps the changed model", `Use File > Open Local Project… to open "${name}"`),
  code, [service, id]);
}

/** N11 and N12: a backup outcome told as a notice. */
export type BackupTold = "not-written" | "not-verified" | "already-there" | "unknown";
export function backupNotice(kind: BackupTold, projectName: string, code: string | null, details: readonly string[]): Said {
  const saved = "The project itself was saved.";
  switch (kind) {
    case "not-written": return said(join(`The backup of "${projectName}" was not written`, saved), code, details);
    case "not-verified": return said(join(`The backup of "${projectName}" was written but could not be verified`, saved), code, details);
    case "already-there": return said(join(`A backup of "${projectName}" already existed and could not be verified`, saved), code, details);
    case "unknown": return said(join(`Whether the backup of "${projectName}" was written is not known`, saved), code, details);
  }
}

/** K1 to K7: the toolbar's backup line (its file and diagnostics go in its title and accessible description). */
export const BACKUP_LINE = {
  written: "Saved. Backup written.",
  unchanged: "Saved. Backup unchanged.",
  "not-verified": "Saved. Backup not verified.",
  unknown: "Saved. Backup outcome not known.",
  "not-written": "Saved. Backup not written.",
  off: "Saved. Backups are off."
} as const;

/** What failed after an open or an import was done (the wording piece's fourth defect, Agent 0's words): told as a
 * notice, the status staying "Opened" or "Imported", the failure behind Details. */
export const AFTER_DONE = {
  "project-model": "The model's hash could not be computed after the project was opened. SWBPIPE therefore shows the project as edited, although opening it changed nothing, and does not offer its autosaves. Open the project again to repeat the check. If you have edited nothing since, choose \"Open without saving\" when asked about unsaved edits.",
  "project-stored": "The stored project's hash could not be computed after the project was opened.",
  document: "The model's hash could not be computed after the document was opened.",
  autosave: "The model's hash could not be computed after the autosave was opened.",
  import: "The model's hash could not be computed after the file was imported."
} as const;
export function afterDone(what: keyof typeof AFTER_DONE, failure: string | null): Said {
  return said(AFTER_DONE[what], codeOf(failure ? plain(failure) : "").code, [failure]);
}

/** R1 and R2: the Results item while the stored run is withheld. */
export const RAIL_WITHHELD_CAPTION = "Run not opened";
export const RAIL_WITHHELD_TITLE = "Results · Stored run not opened";

/** The status beside the name while a command runs (S1 to S4, S10); its title is the command's own sentence. A command
 * with no words here (none publishes a progress) shows its own sentence. */
export const PROGRESS_WORDS: Readonly<Partial<Record<"open" | "save" | "create" | "export" | "save-first", string>>> = {
  open: "Opening…",
  save: "Saving…",
  create: "Creating…",
  export: "Exporting…",
  "save-first": "Saving the project first…"
};

/** S8: the person chose to keep waiting at the question asked while a project operation ran. */
export const STILL_OPEN_WAITING = "Still open: waiting";

// ---------------------------------------------------------------------------------------------------------------------
// The outcome of a person's Apply, said at the control that was pressed (the silent Apply; Agent 0's decisions and words,
// P1 to P6; the owner may reverse any of them). The form is the band's: the first line in a person's words with the code
// as its last text, the engine's findings word for word behind Details. The first line is BUILT from the field's label
// as the place shows it and the engine's own remediation; the engine's message is never rewritten or searched (it stays
// whole behind Details, its path included).

/** Where the Apply was pressed. `label`: the field's label as that place shows it. `what`: the thing, by the identifier
 * the place shows. */
export type ApplyPlace =
  // `moved`: the Property shown changed since the press (round two, A2), so the words name the property it was for.
  | Readonly<{ at: "change"; label: string; moved?: boolean }>
  | Readonly<{ at: "batch" }>
  | Readonly<{ at: "add"; what: string }>
  | Readonly<{ at: "viewport"; what: string }>;

/** P1's second sentence, only where the session held solve results before the apply (the toolbar's verb, rule 7). */
const RESULTS_CLEARED = "The solve results were cleared; run the model again.";
/** A finding behind Details: the engine's own words, whole. */
const findingText = (item: ApplyFinding) => `${item.code} (${item.severity}): ${item.message}${item.remediation ? ` ${item.remediation}` : ""}${item.affected_refs.length ? ` Affected: ${item.affected_refs.join(", ")}.` : ""}`;
const remediationOf = (item: ApplyFinding | undefined) => (item?.remediation ? plain(item.remediation) : null);

/** R9 (Agent 0's second form): a preview-gated change sent from a queued row's Apply to batch review, by its panel's name
 * as shown (`BATCH_REVIEW_PANEL`, BatchReviewPanel.tsx's heading). */
export const BATCH_REVIEW_PANEL = "Batch review";
export function routedToBatchReview(changeKind: string, queued: boolean): string {
  const route = changeKind === "reconnect_pipe_run" ? "Reconnect is applied through batch review" : `${changeKind} is applied through batch review after a preview`;
  return queued ? `${route}; it has been queued there.` : `${route}; it was not queued there, and ${BATCH_REVIEW_PANEL} says why.`;
}

/** Round two, A2 (Agent 0's words): at the Inspector, where the Property shown changed since the press, each outcome
 * names the property it was for, and what was entered for it is no longer in its field (choosing a property clears it). */
export const MOVED_AGAIN = (label: string) => `Choose ${label} and enter the value again to apply it.`;
export const movedApplied = (label: string, warnings: number) =>
  warnings > 0 ? `Applied: the change to ${label}, with ${warnings === 1 ? "1 warning" : `${warnings} warnings`} from the engine.` : `Applied: the change to ${label}.`;
export const movedFailed = (label: string) => `Not applied: SWBPIPE could not run the change to ${label}, and the model is unchanged. ${MOVED_AGAIN(label)}`;
export const movedOvertaken = (label: string) => `Not applied: the model changed while the change to ${label} was being checked. ${MOVED_AGAIN(label)}`;
export const movedCleared = (cleared: string, label: string) => `Not applied: ${cleared} were cleared while the change to ${label} was being applied. ${MOVED_AGAIN(label)}`;
/** Round two, should-fix 6 (Agent 0's words): the viewport's Clear is counted from its review, made at Add, so a Clear
 * before or during Apply is said as after the review. */
export const viewportCleared = (cleared: string) => `Not applied: ${cleared} were cleared after this draft was reviewed. Add again.`;

/** Busy, at every place (Agent 0's second ruling, 3): the table cell's own sentence (EngineeringTable.tsx). */
export const ANOTHER_RUNNING = "Another operation is running. Apply again when it finishes.";
/** Busy at the viewport's Add (Agent 0, round one, should-fix 4). */
export const ANOTHER_RUNNING_ADD = "Another operation is running. Add again when it finishes.";
/** The table cell's own sentence for a cell whose value changed under its edit; the cell chooses it over P5 by its own
 * check (Agent 0's second ruling, 4). */
export const CELL_CHANGED = "This cell or project changed after editing began. Cancel and edit the current value.";

/** P6's short form (Agent 0): the ruled one, `EDIT_CANNOT_WRITE` (it says what to do itself, as PR 689 merged it), no
 * code element (the band's notice carries the code). Behind Details, the edit's own native sentence word for word and
 * nothing else, in the band's form, so a keyboard reaches it (Agent 0's ruling on commit 17: no title and no description
 * attribute carries it). */
const windowSaid = (sentence: string) => said(EDIT_CANNOT_WRITE, null, [sentence]);

/** The region's words for one outcome at one place; null where the place says nothing (the viewport's overtaken, which
 * keeps its own V7 and V8, and V2 at Add for a Clear; a precondition, said on the batch's entry as today; a batch's
 * retired entry, whose notice is the statement, and its cleared one). */
export function applyOutcomeSaid(outcome: ApplyOutcome, place: ApplyPlace): Said | null {
  const adding = place.at === "add";
  switch (outcome.kind) {
    case "applied": {
      const results = outcome.resultsCleared ? RESULTS_CLEARED : null;
      const count = outcome.warnings.length;
      // Behind Details: the warnings first, then the info findings, each group in the engine's order and each finding as
      // the engine gave it; the count is the warnings, so the first lines are the ones it counts (Agent 0, round one B2).
      const behind = [...outcome.warnings.map(findingText), ...(outcome.info ?? []).map(findingText), outcome.notice];
      if (place.at === "change" && place.moved) return saidEvery(join(movedApplied(place.label, count), results), null, behind);
      if (count > 0) return saidEvery(join(`Applied, with ${count === 1 ? "1 warning" : `${count} warnings`} from the engine`, results), null, behind);
      return saidEvery(join(place.at === "viewport" ? `Applied: ${place.what}` : "Applied", results), null, behind);
    }
    case "refused": {
      const reasons = reasonsOf(outcome.findings);
      // Each finding keeps its own step; one whose step is not known has no prefix (round one, should-fix 3).
      const details = outcome.findings.map((item) => (item.step ? `Step ${item.step}: ${findingText(item)}` : findingText(item)));
      const one = reasons.length === 1 ? reasons[0] : undefined;
      if (place.at === "batch") {
        const step = outcome.step;
        // Refused as a whole, before any step (Agent 0's second ruling, 1).
        if (!step) {
          if (reasons.length > 1) return saidEvery(`Not applied: the engine refused the batch for ${reasons.length} reasons, and none of it was applied.`, null, details);
          return saidEvery(join("Not applied: the engine refused the batch, and none of it was applied", remediationOf(one)), one?.code ?? null, details);
        }
        if (reasons.length > 1) return saidEvery(`Not applied: the engine refused step ${step.number} for ${reasons.length} reasons, and none of the batch was applied.`, null, details);
        return saidEvery(join(`Not applied: the engine refused step ${step.number}, ${step.label}, and none of the batch was applied`, remediationOf(one)), one?.code ?? null, details);
      }
      if (adding) {
        if (reasons.length > 1) return saidEvery(`Not added: the engine refused the draft for ${reasons.length} reasons.`, null, details);
        return saidEvery(join(`Not added: the engine refused ${place.what}`, remediationOf(one)), one?.code ?? null, details);
      }
      const label = place.at === "change" ? place.label : place.what;
      if (reasons.length > 1) return saidEvery(`Not applied: the engine refused the change to ${label} for ${reasons.length} reasons.`, null, details);
      return saidEvery(join(`Not applied: the engine refused the change to ${label}`, remediationOf(one)), one?.code ?? null, details);
    }
    case "failed": {
      const code = failureCode(outcome.failure);
      if (place.at === "change" && place.moved) return said(movedFailed(place.label), code, [outcome.failure]);
      const line = adding ? "Not added: SWBPIPE could not check this draft. Add again."
        : place.at === "batch" ? "Not applied: SWBPIPE could not run this batch, and the model is unchanged. Apply it again."
          : "Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.";
      return said(line, code, [outcome.failure]);
    }
    case "overtaken":
      // The viewport's Apply overtaken by a Clear (Agent 0's third ruling): the control that ran, by its label's own
      // words after its verb. At Add, V2 stays (the viewport's own); a change of the model or the selection keeps V7, V8.
      // An Inspector's or a cell's Apply overtaken by a Clear (Agent 0's fourth ruling): the same words, and Apply again,
      // since what was entered is still there. (A queued row the Clear removed adds nothing; the row says it.)
      if (outcome.by === "cleared" && (place.at === "viewport" || place.at === "change")) {
        const cleared = CLEAR_CONTROLS[outcome.control].replace(/^Clear /, "");
        if (place.at === "viewport") return said(viewportCleared(cleared), null, []);
        if (place.moved) return said(movedCleared(cleared, place.label), null, []);
        return said(`Not applied: ${cleared} were cleared while this was being applied. Apply again.`, null, []);
      }
      if (place.at === "add" || place.at === "viewport") return null;
      // A batch (Agent 0's second ruling, 2): a retired entry's own notice is the statement, and a cleared one is gone.
      if (place.at === "batch") return outcome.by === "renamed" ? said("Not applied: the project changed while this batch was being applied. Apply it again.", null, []) : null;
      if (place.at === "change" && place.moved) return said(movedOvertaken(place.label), null, []);
      return said("Not applied: the model changed while this change was being checked. Apply again.", null, []);
    case "busy":
      return said(adding ? ANOTHER_RUNNING_ADD : ANOTHER_RUNNING, null, []);
    case "window":
      return windowSaid(outcome.sentence);
    case "routed":
      return said(routedToBatchReview(outcome.changeKind, outcome.queued), null, []);
    case "precondition":
      // Said on the batch's entry as today ("Last apply refused: …", DEL-07-11 AC-002), not again here.
      return null;
  }
}
