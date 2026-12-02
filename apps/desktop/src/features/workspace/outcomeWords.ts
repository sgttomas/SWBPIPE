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
// Details always holds the service's sentence word for word (backticks dropped), so nothing readable before is
// unreachable.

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

function said(line: string, code: string | null, details: readonly (string | null | undefined)[], unconfirmed?: { head: string; check: string }): Said {
  const kept = details.map((item) => (item ? plain(item) : "")).filter((item, index, all) => item !== "" && item !== line && all.indexOf(item) === index);
  return (unconfirmed ? { line, code, details: kept, unconfirmed } : { line, code, details: kept }) as unknown as Said;
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 8 and rule 2's cleaning: each done in one place.

/** A service's text as a person reads it: backticks dropped, and one leading "<Name>Error: " (a thrown object's class,
 * from `String(error)`) dropped. */
export function plain(text: string): string {
  return text.replace(/`/g, "").replace(/^\s*[A-Z]?[A-Za-z]*Error: /, "").trim();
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
 * "MBF") and a quoted or file name is left as it is. */
export function fitted(text: string, lower: boolean): string {
  const first = text.charAt(0);
  if (!/[A-Za-z]/.test(first)) return text;
  const word = /^[A-Za-z][A-Za-z0-9-]*/.exec(text)?.[0] ?? first;
  if (word.length > 1 && word === word.toUpperCase()) return text;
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

/** Rule 3. `subject`: the file's name, or a noun where there is none ("the document"). */
export function fromDiagnostics(subject: string | null, diagnostics: readonly Diagnostic[], service: string | null = null): Said {
  if (diagnostics.length === 0) return said("", null, [service]);
  if (diagnostics.length === 1) {
    const [only] = diagnostics;
    return said(join(fitted(plain(only.message), true)), only.code, [service, listed(only)]);
  }
  const named = subject && subject.trim() !== "" ? subject : "the document";
  return said(join(`${fitted(named, true)} was refused for ${diagnostics.length} reasons`), null, [service, ...diagnostics.map(listed)]);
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
  handoff: "The handoff package was not saved."
} as const;
export type GuardedCommand = keyof typeof DID_NOT;

const UNCONFIRMED = "SWBPIPE could not confirm the store's answer";
const CHECK_PROJECT = "To check, open File > Open Local Project… and look at when the project was last saved.";
const checkFor = (name: string) => `To check, look for "${name}" in File > Open Local Project….`;

/** The ingress's refusal of a raw-body command sent after the page's IPC fell back to postMessage (Tauri 2.11.1's
 * `ipc-protocol.js`): the first send may have committed, and the page can no longer send any raw-body command, so no
 * write to disk works in this window until it is reloaded (the wording piece's sixth commit; Agent 0's words). */
export const RAW_BODY_REQUIRED = "INGRESS-RAW-BODY-REQUIRED";
/** Whether a failure is that refusal (it arrives as "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: …"). */
export const isRawBodyRefusal = (failure: string | null | undefined) => Boolean(failure && failure.includes(RAW_BODY_REQUIRED));
/** A failure's code for the code element: the raw-body refusal wherever it is named, else a leading code. */
export const failureCode = (failure: string | null | undefined) => (isRawBodyRefusal(failure) ? RAW_BODY_REQUIRED : codeOf(plain(failure ?? "")).code);
/** Agent 0's middle for a window that can no longer write: once, here, because the next piece's notice reuses it. Undo,
 * Redo and an open of a model document still change the model in the page (the in-page check), so it says that nothing
 * can be written or applied, and that what is unsaved goes with a reload. */
const CANNOT_WRITE = "can no longer write to disk or apply a change to the model";
const UNSAVED_LOST = "Anything still unsaved in it will be lost when it is reloaded.";
export const WINDOW_CANNOT_WRITE = join(`This window ${CANNOT_WRITE}.`, UNSAVED_LOST);
/** A copy or a New Blank that the window did not take up (Agent 0's ruling (b)): the stay and the middle in one sentence. */
const STAYED_CANNOT_WRITE = join(`This window stayed on your model and ${CANNOT_WRITE}.`, UNSAVED_LOST);
const STAYED = "This window stayed on your model.";
const RELOAD_THEN_OPEN = "Reload the window or restart SWBPIPE, then open the project: File > Open Local Project… shows when it was last saved.";
const reloadThenLookFor = (name: string) => `Reload the window or restart SWBPIPE, then look for "${name}" in File > Open Local Project….`;
/** Behind Details with the raw-body forms: when the next open offers an autosave written before this (PROPOSED; the
 * condition the code has, `recordStanding` and `classifyRecords`, autosaveRecovery.ts). */
export const RAW_BODY_AUTOSAVE = "When the project is opened, an autosave written before this is offered if it is newer than the project's last save and holds a different model; otherwise File > Recover Autosave… lists it.";

/** B9 and its family (save, Save as New in place, a guarded command's Save first): the project may or may not have
 * been written. On the raw-body refusal, Agent 0's form for a window that can no longer write. */
export function projectUnconfirmed(code: string | null, service: string, didNot: GuardedCommand | null = null): Said {
  const head = `${UNCONFIRMED}, so the project may or may not have been written.`;
  if (code === RAW_BODY_REQUIRED) {
    const check = join(WINDOW_CANNOT_WRITE, RELOAD_THEN_OPEN);
    return said(join(head, didNot && DID_NOT[didNot], check), code, [service, RAW_BODY_AUTOSAVE], { head, check });
  }
  return said(join(head, didNot && DID_NOT[didNot], CHECK_PROJECT), code, [service], { head, check: CHECK_PROJECT });
}

/** B12 (`didNot` null: "This window stayed on your model.") and B15 (a guarded command's Save first): a copy. */
export function copyUnconfirmed(name: string, service: string, didNot: GuardedCommand | null = null, code: string | null = null): Said {
  const head = `${UNCONFIRMED}, so the copy "${name}" may or may not have been saved.`;
  if (code === RAW_BODY_REQUIRED) {
    const check = reloadThenLookFor(name);
    return said(join(head, didNot ? DID_NOT[didNot] : null, didNot ? WINDOW_CANNOT_WRITE : STAYED_CANNOT_WRITE, check), code, [service, RAW_BODY_AUTOSAVE], { head, check: join(WINDOW_CANNOT_WRITE, check) });
  }
  const check = checkFor(name);
  return said(join(head, didNot ? DID_NOT[didNot] : STAYED, check), null, [service], { head, check });
}

/** B32: a New Blank whose create was not confirmed (the raw-body form, Agent 0's, composed by the author). */
export function blankUnconfirmed(name: string, code: string | null, service: string): Said {
  if (code === RAW_BODY_REQUIRED) {
    return said(join(`${UNCONFIRMED}, so the new project "${name}" may or may not have been stored.`, STAYED_CANNOT_WRITE, reloadThenLookFor(name)), code, [service]);
  }
  return said(join(`${UNCONFIRMED}, so the new project "${name}" may or may not have been stored.`, STAYED, checkFor(name)), code, [service]);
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

const KEEP_EDITS = "keep your edits with File > Save Model Document…";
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

/** B42: an export whose outcome is not known. */
export const exportUnconfirmed = (code: string | null, service: string) => said(
  join("SWBPIPE could not confirm whether the export wrote its files", "If you chose a folder for it, look there for the model batch file and its identity file", "Reload the window or restart SWBPIPE to export again"),
  code, [service]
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

/** N5 to N8: a file written whose folder's update could not be confirmed. */
export function notSafelyOnDisk(what: "model-document" | "handoff" | "stored-document" | "mbf", name: string, service: string): Said {
  switch (what) {
    case "model-document":
      return said(join(`SWBPIPE could not confirm that ${name} is safely on disk: the folder's update did not complete`, "The file could be lost if the computer stops suddenly", "Save it again to repeat the check"), null, [service]);
    case "handoff":
      return said(join(`SWBPIPE could not confirm that the handoff package ${name} is safely on disk: the folder's update did not complete`, "The handoff package could be lost if the computer stops suddenly", "Save it again to repeat the check"), null, [service]);
    case "stored-document":
      return said(join(`SWBPIPE could not confirm that ${name} is safely on disk: the folder's update did not complete`, "The file could be lost if the computer stops suddenly", "The stored model was not opened: add project.units to the file, then open it with File > Open Model Document…"), null, [service]);
    case "mbf":
      return said(join(`SWBPIPE could not confirm that ${name} and its identity file are safely on disk: the folder's update may not be complete`, "Export again to repeat the check"), null, [service]);
  }
}

/** N9: a copy written and not taken up. */
export function copyNotSwitched(name: string, why: "entered" | "changed", service: string, id: string): Said {
  return said(why === "entered"
    ? join(`This window did not switch to the copy "${name}": work was entered while it was written`, "The working model and that work were kept here; the copy is in File > Open Local Project…")
    : join(`This window did not switch to the copy "${name}": the working model changed while it was written, and the copy holds the model as it was`, "The working model was kept here; the copy is in File > Open Local Project…"),
  null, [service, id]);
}

/** N10: a New Blank stored and not opened. */
export function blankNotOpened(name: string, workEntered: boolean, code: string, service: string, id: string): Said {
  return said(workEntered
    ? join(`The new blank project "${name}" was not opened, because work was entered while it was being created`, "This window keeps the working model and that work", `Open "${name}" from File > Open Local Project…`)
    : join(`The new blank project "${name}" was not opened, because the model changed while it was being created`, "This window keeps the changed model", `Open "${name}" from File > Open Local Project…`),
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
