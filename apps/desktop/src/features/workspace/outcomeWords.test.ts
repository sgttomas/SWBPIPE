// DEL-07-11 REQ-011: the words module's own test. Every sentence a person reads about a project command's outcome is
// held here ONCE, as a literal (Agent 0's sentences word for word, and each form rule by an example); every other test
// asserts the kind and the code, and reaches the text through the module. The words are Agent 0's; the owner may reverse
// any of them.
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { formatAutosaveTime } from "../autosave/autosaveRecovery";
import {
  AFTER_DONE, AUTOSAVE_CANNOT_WRITE, BACKUP_LINE, DID_NOT, EDIT_CANNOT_WRITE, windowCannotWriteNotice, HANDOFF_NOT_WRITTEN, PROGRESS_WORDS, RAIL_WITHHELD_CAPTION, RAIL_WITHHELD_TITLE, STILL_OPEN_WAITING,
  afterDone, alsoBehind, asSaid, backupNotice, blankFailed, blankNotOpened, blankUnconfirmed, carrying, codeOf, copyNotSwitched, copyUnconfirmed,
  couldNot, exportUnconfirmed, failed, failureCode, fitted, fromDiagnostics, fromService, handoffAfterKept, handoffNotWritten, importFailed, join,
  keptStored, notAllConfirmed, noticeFromService, notSafelyOnDisk, ownRefusal, plain, projectNotFound, projectUnconfirmed,
  saveFailed, saveRefusedByCode, sentence, withDidNot, withheldRun, atTheMinute, withoutContained, checkSentence, basisUnconfirmed, basisNotSaved, SAVED_STATES_PLACE, packageRefusedBasisKept, basisKeptNotice, importRefusedByCode, packageMayBeThere, WINDOW_CANNOT_WRITE, RAW_BODY_AUTOSAVE, isRawBodyRefusal, writerUnconfirmed, DIAGNOSTICS_NOT_SHOWN
} from "./outcomeWords";
import { mbfFailureDiagnostic, mbfSaveOutcomeUnknown } from "../caepipe-mbf/mbfExport";
import { importFailureDiagnostic } from "../caepipe-mbf/mbfImport";

const SERVICE = "the service's own sentence";
/** An attempt sent at 12:40:11 local time on 2 December 2026: its check names "2026-12-02 12:40" (the listing's form). */
const AT = new Date(2026, 11, 2, 12, 40, 11).getTime();

describe("rule 8 and rule 2's cleaning, each in one place", () => {
  it("drops backticks and one leading <Name>Error: , and nothing else", () => {
    expect(plain("Error: project `project:p` is gone")).toBe("project project:p is gone");
    expect(plain("TypeError: x is undefined")).toBe("x is undefined");
    expect(plain("Error: Error: twice")).toBe("Error: twice");
    expect(plain("STORED-RUN-NOT-HELD: Not saved.")).toBe("STORED-RUN-NOT-HELD: Not saved.");
  });
  it("never joins an empty part, and never doubles a part's own closing period", () => {
    expect(join("one.", "", null, undefined, false, "  ", "two")).toBe("one. two.");
    expect(join("x is undefined..")).toBe("x is undefined.");
    expect(join("open it with File > Save Model Document…")).toBe("open it with File > Save Model Document….");
    expect(sentence("")).toBe("");
  });
  it("moves a leading code, and fits the first letter without touching a code, an acronym or a file name", () => {
    expect(codeOf("MBF-IMPORT-NATIVE-ONLY: Importing a model batch file needs the desktop app.")).toEqual({ code: "MBF-IMPORT-NATIVE-ONLY", rest: "Importing a model batch file needs the desktop app." });
    expect(codeOf("Nothing coded here")).toEqual({ code: null, rest: "Nothing coded here" });
    expect(fitted("Importing a file", true)).toBe("importing a file");
    expect(fitted("SWBPIPE could not", true)).toBe("SWBPIPE could not");
    expect(fitted("loop.mbf was refused", false)).toBe("loop.mbf was refused");
    expect(fitted("the document", false)).toBe("The document");
  });
});

describe("the form's builders", () => {
  it("rule 2: the service's message whole, its code moved; with nothing left, the lead and a period", () => {
    const said = fromService("MBF-IMPORT-NATIVE-ONLY: Importing a model batch file needs the desktop app.");
    expect(said.line).toBe("importing a model batch file needs the desktop app.");
    expect(said.code).toBe("MBF-IMPORT-NATIVE-ONLY");
    expect(said.details).toEqual(["MBF-IMPORT-NATIVE-ONLY: Importing a model batch file needs the desktop app."]);
    expect(fromService("Not saved.", ["Not saved"]).line).toBe("");
    // A service's sentence is carried whole, even where it ends "Nothing was saved." (Agent 0: not trimmed by hand).
    expect(fromService("STORED-PROPOSAL-KEEP-REFUSED: project `p` is not stored. Nothing was saved.").line).toBe("project p is not stored. Nothing was saved.");
  });
  it("rules 1 and 2 on the desktop's own refusal: its leading refusal words go, since the lead says them", () => {
    expect(ownRefusal("Not saved: a solve was running. Save the project when it has finished.").line).toBe("a solve was running. Save the project when it has finished.");
    expect(ownRefusal("Not created: the working model changed while the save was being prepared; nothing was written. Save again.").line)
      .toBe("the working model changed while the save was being prepared; nothing was written. Save again.");
    expect(ownRefusal("Import not adopted: another project operation is in progress.").line).toBe("another project operation is in progress.");
    expect(ownRefusal("MODEL-DOC-SAVE-HASH-PENDING: The session's model hash is not computed yet; try Export MBF… again once it is shown.").code).toBe("MODEL-DOC-SAVE-HASH-PENDING");
  });
  it("rule 3: one diagnostic's message; several, the count with every diagnostic behind Details and no code on the line", () => {
    const one = fromDiagnostics("pipe.json", [{ code: "MODEL-FILE-SHAPE", path: "/nodes/0", message: "The desktop could not index the document: x." }], SERVICE);
    expect(one.line).toBe("the desktop could not index the document: x.");
    expect(one.code).toBe("MODEL-FILE-SHAPE");
    expect(one.details).toEqual([SERVICE, "MODEL-FILE-SHAPE at /nodes/0: The desktop could not index the document: x."]);
    const several = fromDiagnostics("pipe.json", [{ code: "A-B", message: "one" }, { code: "C-D", path: "p", message: "two" }], SERVICE);
    expect(several.line).toBe("pipe.json was refused for 2 reasons.");
    expect(several.code).toBeNull();
    expect(several.details).toEqual([SERVICE, "A-B: one", "C-D at p: two"]);
    expect(fromDiagnostics(null, [{ code: "A-B", message: "one" }, { code: "C-D", message: "two" }]).line).toBe("the document was refused for 2 reasons.");
  });
  // Commit 10 (second reader's findings 7 and 8, first reader's nit 1; Agent 0: "A count said on the first line is the
  // service's total"; "A file's name is shown exactly as it is, everywhere").
  it("rule 3's count is the service's total, read from the bounded reply's own summary", () => {
    const named = Array.from({ length: 64 }, (_, index) => ({ code: "MODEL-DOC-INVALID", path: `/${index}`, message: "Invalid entry." }));
    const summary = { code: DIAGNOSTICS_NOT_SHOWN, path: "", message: "86 more of the 150 diagnostics were not shown; the first 64 are." };
    expect(fromDiagnostics("loop.json", [...named, summary], SERVICE).line).toBe("loop.json was refused for 150 reasons.");
  });
  it("a file's name is shown exactly: its case kept, and a backtick inside it kept on the line and behind Details", () => {
    const fileName = "Loop A`1.mbf";
    const message = `Open model document refused (${fileName}): ONE-A: first | TWO-B: x\`y`;
    const said = fromDiagnostics(fileName, [{ code: "ONE-A", message: "first" }, { code: "TWO-B", message: "second" }], message);
    expect(said.line).toBe("Loop A`1.mbf was refused for 2 reasons.");
    expect(said.details[0]).toBe(message);
    expect(fromDiagnostics("Pipe Loop.mbf", [{ code: "ONE-A", message: "first" }, { code: "TWO-B", message: "second" }]).line).toBe("Pipe Loop.mbf was refused for 2 reasons.");
    // On our first line a pair of backticks marking a token is markup, and is dropped (rule 2).
    expect(plain("project `project:p`'s stored run")).toBe("project project:p's stored run");
  });
  // R1 (Agent 0, decisions 15, item 1, withdrawing commit 12's stripping): behind Details, every paragraph word for word.
  // No wrapper is stripped, no backtick removed, nothing cut out, so a name is never altered (round two: Astra's shell12
  // probes, finding 10's paired backticks; Gemini's commit-12 probes).
  it("R1: behind Details every paragraph is word for word: no wrapper stripped, no backtick removed, nothing cut out", () => {
    for (const message of [
      "Save failed: CODE-X: the service's sentence.",
      "Save failed: Error: the producer's sentence.",
      "Import MBF refused (Loop): ID-WEST.mbf): MBF-IMPORT-REVIEW-STALE: The review is stale.",
      "Import MBF refused (Loop `A` 1.mbf): MBF-IMPORT-REVIEW-STALE: The review is stale.",
      "Save of the stored project `project:p` failed: Error: invented",
      "Save handoff refused: the working model changed while the dialog was open; nothing was saved."
    ]) {
      expect(fromService(message).details).toEqual([message]);
      expect(failed(message, couldNot("the file", "imported"), message).details).toEqual([message]);
    }
    // A service's sentence that begins with words like a wrapper keeps them, here and when carried again.
    const service = "Open failed: permission denied";
    expect(saveFailed(service, `Save failed: ${service}`).details).toEqual([`Save failed: ${service}`, service]);
    expect(alsoBehind(saveFailed(service, `Save failed: ${service}`), service).details).toEqual([`Save failed: ${service}`, service]);
    const failure = "STORED-RESULT-READ-FAILED: Not saved. Project `p`'s stored run was not opened.";
    // B1's own sentence carries the message; the service's, contained in it, is the message's own words.
    expect(saveFailed(failure, `Save failed: ${failure}`).details).toEqual([`Save failed: ${failure}`]);
  });
  it("one diagnostic: the first line names no file; behind Details the message names the file and the command chosen", () => {
    const message = "Import MBF refused (Loop A`1.mbf): MBF-IMPORT-REVIEW-STALE: The review is stale.";
    const said = fromDiagnostics("Loop A`1.mbf", [{ code: "MBF-IMPORT-REVIEW-STALE", message: "The review is stale." }], message);
    expect(said.line).toBe("the review is stale.");
    expect(said.details).toEqual([message, "MBF-IMPORT-REVIEW-STALE: The review is stale."]);
    expect(said.details.join(" ")).not.toMatch(/Open model document/);
    // The band shows the listed item once: it is contained in the message (13b).
    expect(withoutContained(said.details)).toEqual([message]);
  });
  it("rule 4: what could not be done, the failure behind Details; a failure with a code takes rule 2", () => {
    expect(failed("Error: invented failure", couldNot("the model document", "written"), SERVICE)).toMatchObject({ line: "the model document could not be written.", code: null, details: [SERVICE, "Error: invented failure"] });
    expect(failed("PROJECT-STORE-UNAVAILABLE: the store is closed", couldNot("the project", "written"))).toMatchObject({ line: "the store is closed.", code: "PROJECT-STORE-UNAVAILABLE" });
  });
  // Round two (Gemini's nit 1): a word with a capital after its first letter is a name, kept as it is.
  it("the first letter fitted leaves \"SQLite\" as it is (STORE-SQL-ERROR's sentence)", () => {
    const sql = "STORE-SQL-ERROR: SQLite DatabaseBusy (5): database is locked";
    expect(fromService(sql).line).toBe("SQLite DatabaseBusy (5): database is locked.");
    expect(noticeFromService(sql).line).toBe("SQLite DatabaseBusy (5): database is locked.");
    expect(fitted("Save failed", true)).toBe("save failed");
  });
  // R1 (round two's finding 6): an export whose outcome is unknown hands the service's own sentence over as its own
  // field; Details shows it beside the message, which gives it in the product's words.
  it("B42: the service's own sentence beside the message, behind Details", () => {
    const native = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_mbf_export`'s arguments as raw UTF-8 JSON bytes.";
    expect(exportUnconfirmed("INGRESS-RAW-BODY-REQUIRED", SERVICE, [native]).details).toEqual([SERVICE, native]);
  });
  it("rule 6's default: a notice in the service's words, its code moved", () => {
    expect(noticeFromService("The export of \"Loop\", closed before its result came back, finished.").line).toBe("The export of \"Loop\", closed before its result came back, finished.");
  });
  it("carries more behind Details without changing the line", () => {
    expect(alsoBehind(asSaid("line."), "more").details).toEqual(["more"]);
    expect(carrying(asSaid("line."), "A-B", ["first", "second"])).toMatchObject({ line: "line.", code: "A-B", details: ["first", "second"] });
  });
});

describe("rule 5: an unconfirmed write (Agent 0)", () => {
  const RAW = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes.";
  it("B9: the project", () => {
    expect(projectUnconfirmed({ message: SERVICE, failure: "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply names another project." })).toMatchObject({
      line: "SWBPIPE could not confirm the store's answer, so the project may or may not have been written. To check, open File > Open Local Project… and look at when the project was last saved.",
      code: "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY", details: [SERVICE, "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply names another project."]
    });
  });
  it("B14 and its command forms: what did not happen between the first sentence and the check", () => {
    expect(projectUnconfirmed({ message: SERVICE }, "quit").line).toBe("SWBPIPE could not confirm the store's answer, so the project may or may not have been written. SWBPIPE did not quit. To check, open File > Open Local Project… and look at when the project was last saved.");
    expect(DID_NOT).toEqual({
      quit: "SWBPIPE did not quit.",
      close: "The window was not closed.",
      "open-project": "The project was not opened.",
      "open-document": "The document was not opened.",
      "open-autosave": "The autosave was not opened.",
      import: "The file was not imported.",
      "new-blank": "The new project was not created.",
      handoff: "The handoff package was not saved.",
      "open-state": "The saved state was not opened."
    });
  });
  it("B12 and B15: a copy, checked by its name and the time of this attempt (Agent 0)", () => {
    expect(copyUnconfirmed("Loop B", { sentAt: AT, message: SERVICE }).line).toBe("SWBPIPE could not confirm the store's answer, so the copy \"Loop B\" may or may not have been saved. This window stayed on your model. To check, look in File > Open Local Project… for \"Loop B\" saved at about 2026-12-02 12:40. More than one project can match a name and a time.");
    expect(copyUnconfirmed("Loop B", { sentAt: AT, message: SERVICE }, "open-project").line).toBe("SWBPIPE could not confirm the store's answer, so the copy \"Loop B\" may or may not have been saved. The project was not opened. To check, look in File > Open Local Project… for \"Loop B\" saved at about 2026-12-02 12:40. More than one project can match a name and a time.");
  });
  // Agent 0, commit 13 (13c): no sentence ends on a label that ends in an ellipsis ("…." nowhere); each is turned.
  it("no sentence the module builds ends on a label that ends in an ellipsis", () => {
    const RAWF = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `x`'s arguments as raw UTF-8 JSON bytes.";
    const built: string[] = [
      ...["STORED-RESULT-READ-FAILED", "STORED-RESULT-RESTORE-REFUSED", "STORED-RUN-NOT-REPLACED", "STORED-RUN-NOT-HELD"].map((code) => saveRefusedByCode(code, SERVICE)!.line),
      ...(["model-document", "handoff", "stored-document", "mbf"] as const).map((what) => notSafelyOnDisk(what, "loop.json", SERVICE).line),
      ...(["entered", "changed"] as const).map((why) => copyNotSwitched("Loop B", why, SERVICE, "project:b").line),
      blankNotOpened("Untitled", true, "NEW-BLANK-SUPERSEDED", SERVICE, "project:u").line, blankNotOpened("Untitled", false, "NEW-BLANK-SUPERSEDED", SERVICE, "project:u").line,
      ...(["refused", "unread", "too-large"] as const).map((kind) => withheldRun(kind, "A-B", SERVICE, ["147 MB", "64 MB"]).line),
      ...[null, RAWF].flatMap((failure) => [projectUnconfirmed({ message: SERVICE, failure }).line, projectUnconfirmed({ message: SERVICE, failure }, "quit").line,
        copyUnconfirmed("Loop B", { message: SERVICE, failure, sentAt: AT }).line, copyUnconfirmed("Loop B", { message: SERVICE, failure, sentAt: AT }, "open-project").line,
        blankUnconfirmed("Untitled", { message: SERVICE, failure, sentAt: AT }).line]),
      ...(["model-document", "handoff", "stored-document"] as const).map((what) => writerUnconfirmed(what, RAWF).line),
      exportUnconfirmed("INGRESS-RAW-BODY-REQUIRED", SERVICE).line, notAllConfirmed("quit", SERVICE).line, keptStored("Loop", SERVICE).line,
      ...Object.values(AFTER_DONE), ...Object.values(HANDOFF_NOT_WRITTEN), checkSentence("Loop B", AT), RAW_BODY_AUTOSAVE, WINDOW_CANNOT_WRITE,
      ...(["not-written", "not-verified", "already-there", "unknown"] as const).map((kind) => backupNotice(kind, "Loop", "A-B", [SERVICE]).line),
      // Commit 14's new sentences hold to the rule too.
      basisUnconfirmed(RAWF).line, basisNotSaved("A-B: x", SERVICE).line, SAVED_STATES_PLACE, ...Object.values(DID_NOT),
      // Commit 16's.
      basisUnconfirmed(null, false).line, packageRefusedBasisKept("Basis", "A-B", [SERVICE]).line, basisKeptNotice("Basis", SERVICE).line,
      importRefusedByCode([{ code: "MBF-IMPORT-SOURCE-CHANGED", message: "x" }], SERVICE)!.line,
      packageMayBeThere("Basis", "A-B", [SERVICE]).line, packageMayBeThere(null, "A-B", [SERVICE]).line
    ];
    for (const line of built) expect(line, line).not.toContain("….");
  });
  // Round three's S4 (Agent 0, decisions 24): the import's own first line only for that code, alone.
  it("S4: the changed-source sentence only for MBF-IMPORT-SOURCE-CHANGED, alone", () => {
    const changed = { code: "MBF-IMPORT-SOURCE-CHANGED", message: "The chosen file or its identity file changed since it was chosen. Choose it again." };
    expect(importRefusedByCode([changed], SERVICE)).toMatchObject({ code: "MBF-IMPORT-SOURCE-CHANGED", details: [SERVICE, `${changed.code}: ${changed.message}`],
      line: "SWBPIPE could not confirm that the chosen file and its identity file are as they were when reviewed. Use File > Import MBF… to choose a file." });
    expect(importRefusedByCode([{ code: "MBF-IMPORT-REVIEW-STALE", message: "x" }], SERVICE)).toBeNull();
    expect(importRefusedByCode([changed, { code: "MBF-IMPORT-REVIEW-STALE", message: "x" }], SERVICE)).toBeNull();
  });
  it("the check's time is written as the project listing writes a time, to the minute, in the same zone", () => {
    expect(atTheMinute(AT)).toBe("2026-12-02 12:40");
    expect(atTheMinute(AT)).toBe(formatAutosaveTime(AT).slice(0, 16));
    expect(checkSentence("Loop B", AT)).toBe("To check, look in File > Open Local Project… for \"Loop B\" saved at about 2026-12-02 12:40. More than one project can match a name and a time.");
  });
  it("B32: a New Blank", () => {
    expect(blankUnconfirmed("Untitled", { sentAt: AT, message: SERVICE }).line).toBe("SWBPIPE could not confirm the store's answer, so the new project \"Untitled\" may or may not have been stored. This window stayed on your model. To check, look in File > Open Local Project… for \"Untitled\" saved at about 2026-12-02 12:40. More than one project can match a name and a time.");
  });
  // Commit 10 (both readers; Agent 0: "repair it where the unconfirmed statement is built, so that a third caller cannot
  // repeat it"): every unconfirmed statement's Details holds the service's sentence when there is one, and its code
  // element the service's code when there is one.
  it("every unconfirmed statement carries the service's sentence behind Details and the service's code", () => {
    for (const failure of [RAW, "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply names another project.", "INVALID_REQUEST: PROJECT-ID-EXISTS: project `p` is already stored."]) {
      const code = failureCode(failure);
      const write = { message: SERVICE, failure, sentAt: AT };
      for (const built of [projectUnconfirmed(write), projectUnconfirmed(write, "quit"), copyUnconfirmed("Loop B", write), copyUnconfirmed("Loop B", write, "open-project"), blankUnconfirmed("Untitled", write)]) {
        expect(built.details).toContain(failure);
        expect(built.details).toContain(SERVICE);
        expect(built.code).toBe(code);
      }
    }
    // A code given by the caller (a Save first's statement) is carried even where the failure names none.
    expect(copyUnconfirmed("Loop B", { sentAt: AT, message: SERVICE, failure: null, code: "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY", also: ["the save's own details"] })).toMatchObject({ code: "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY", details: [SERVICE, "the save's own details"] });
  });
  it("the raw-body refusal: the window can no longer save or export the model (Agent 0's middle)", () => {
    // Agent 0, decisions 10: the check goes behind Details, first, with the attempt's time.
    expect(copyUnconfirmed("Loop B", { sentAt: AT, message: RAW, failure: RAW }).details[0]).toBe("To check, look in File > Open Local Project… for \"Loop B\" saved at about 2026-12-02 12:40. More than one project can match a name and a time.");
    expect(blankUnconfirmed("Untitled", { sentAt: AT, message: RAW, failure: RAW }).details[0]).toBe("To check, look in File > Open Local Project… for \"Untitled\" saved at about 2026-12-02 12:40. More than one project can match a name and a time.");
    expect(projectUnconfirmed({ message: RAW, failure: RAW })).toMatchObject({
      line: "the project may or may not have been written. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then use File > Open Local Project… to see whether the project is listed and when it was last saved.",
      code: "INGRESS-RAW-BODY-REQUIRED",
      details: [RAW, "When the project is opened, an autosave written before this is offered if it was written at or after the project's last save and holds a different model. Recover autosave… in Appearance on the toolbar offers every autosave kept, newest first."]
    });
    expect(projectUnconfirmed({ message: RAW, failure: RAW }, "quit").line).toBe("the project may or may not have been written. SWBPIPE did not quit. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then use File > Open Local Project… to see whether the project is listed and when it was last saved.");
    expect(copyUnconfirmed("Loop B", { sentAt: AT, message: RAW, failure: RAW }).line).toBe("the copy \"Loop B\" may or may not have been saved. This window stayed on your model and can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then look for the copy.");
    expect(copyUnconfirmed("Loop B", { sentAt: AT, message: RAW, failure: RAW }, "open-project").line).toBe("the copy \"Loop B\" may or may not have been saved. The project was not opened. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then look for the copy.");
    expect(blankUnconfirmed("Untitled", { sentAt: AT, message: RAW, failure: RAW }).line).toBe("the new project \"Untitled\" may or may not have been stored. This window stayed on your model and can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then look for the new project.");
    expect(withDidNot(projectUnconfirmed({ message: RAW, failure: RAW }), "handoff").line).toBe("the project may or may not have been written. The handoff package was not saved. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then use File > Open Local Project… to see whether the project is listed and when it was last saved.");
    expect(WINDOW_CANNOT_WRITE).toBe("This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded.");
    expect(RAW_BODY_AUTOSAVE).toBe("When the project is opened, an autosave written before this is offered if it was written at or after the project's last save and holds a different model. Recover autosave… in Appearance on the toolbar offers every autosave kept, newest first.");
  });
  // Commit 10 (second reader's finding 1; Agent 0: "A code is read only where the service puts it, never searched for in
  // the whole text"): an identifier that contains a code changes nothing.
  it("a code is read only where the service puts it: an identifier holding INGRESS-RAW-BODY-REQUIRED changes nothing", () => {
    expect(failureCode(RAW)).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(failureCode(`Error: ${RAW}`)).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(isRawBodyRefusal(RAW)).toBe(true);
    const refused = "STORED-RESULT-RESTORE-REFUSED: Not saved. Project `project:INGRESS-RAW-BODY-REQUIRED`'s stored run was not opened.";
    expect(isRawBodyRefusal(refused)).toBe(false);
    expect(failureCode(refused)).toBe("STORED-RESULT-RESTORE-REFUSED");
    expect(isRawBodyRefusal("The save's reply could not be verified: project INGRESS-RAW-BODY-REQUIRED was renamed.")).toBe(false);
  });
  // R2 (Agent 0, decisions 15: "A code is read only from the refusal's code field, in every classifier"; round two's
  // finding 5 and finding 6, the readers' identifier probes as standing cases).
  it("R2: the MBF export's and import's classifiers read a code only where the refusal puts it, never inside a name", () => {
    const inName = new Error("MBF-EXPORT-FAILED: could not write 'Loop INGRESS-RAW-BODY-REQUIRED.mbf'.");
    expect(mbfFailureDiagnostic(inName).code).toBe("MBF-EXPORT-FAILED");
    expect(mbfSaveOutcomeUnknown([mbfFailureDiagnostic(inName)])).toBe(false);
    expect(mbfFailureDiagnostic(new Error(RAW)).code).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(mbfSaveOutcomeUnknown([mbfFailureDiagnostic(new Error(RAW))])).toBe(true);
    expect(importFailureDiagnostic(new Error("could not read 'Loop INGRESS-RAW-BODY-REQUIRED.mbf' (MBF-IMPORT-REVIEW-STALE)")).code).toBe("MBF-IMPORT-FAILED");
    expect(importFailureDiagnostic(new Error(RAW)).code).toBe("INGRESS-RAW-BODY-REQUIRED");
    expect(importFailureDiagnostic(new Error("MBF-IMPORT-REVIEW-STALE: the review is stale.")).code).toBe("MBF-IMPORT-REVIEW-STALE");
    expect(importFailureDiagnostic("MBF-IMPORT-WORKER-PROTOCOL").code).toBe("MBF-IMPORT-WORKER-PROTOCOL");
    // The message stays the product's text for the code (the boundary productDiagnostics keeps).
    expect(importFailureDiagnostic(new Error(RAW)).message).not.toContain("raw UTF-8");
  });
  it("Save Model Document, the handoff's package and the recovery export refused INGRESS-RAW-BODY-REQUIRED (Agent 0's words)", () => {
    expect(writerUnconfirmed("model-document", RAW)).toMatchObject({
      line: "SWBPIPE could not confirm whether the model document was written. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE; if you chose a place for the file, look for it there.",
      code: "INGRESS-RAW-BODY-REQUIRED", details: [RAW]
    });
    expect(writerUnconfirmed("handoff", RAW).line).toBe("SWBPIPE could not confirm whether the handoff package was written. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE; if you chose a folder for the package, look for it there.");
    expect(writerUnconfirmed("stored-document", RAW).line).toBe("SWBPIPE could not confirm whether the stored model's file was written. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE; if you chose a place for the file, look for it there.");
    expect(writerUnconfirmed("model-document", RAW, "loop.json").line).toBe("SWBPIPE could not confirm whether loop.json was written. This window can no longer save or export the model, or apply a change to it. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE; if you chose a place for the file, look for it there.");
  });
  it("the notice of a window that can no longer write (DEL-07-07): the module's middle, what to do, the code; the service's sentence behind Details", () => {
    const service = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `write_project_autosave`'s arguments as raw UTF-8 JSON bytes.";
    expect(windowCannotWriteNotice(service)).toMatchObject({
      line: `${WINDOW_CANNOT_WRITE} Reload the window or restart SWBPIPE, then open the project.`,
      code: "INGRESS-RAW-BODY-REQUIRED",
      details: [service]
    });
    // The short forms after it (Agent 0's words): an edit refused, and the autosave line.
    expect(EDIT_CANNOT_WRITE).toBe("This window can no longer check or apply a change to the model. The notice under the toolbar says what to do.");
    expect(AUTOSAVE_CANNOT_WRITE).toBe("Autosave not confirmed: this window can no longer save.");
  });
  it("B37s: a handoff after its save-first was not confirmed", () => {
    expect(withDidNot(projectUnconfirmed({ message: SERVICE }), "handoff").line).toBe("SWBPIPE could not confirm the store's answer, so the project may or may not have been written. The handoff package was not saved. To check, open File > Open Local Project… and look at when the project was last saved.");
  });
  it("B17: the write is its own, and its reply did not confirm all it carried", () => {
    expect(notAllConfirmed("quit", SERVICE).line).toBe("the project was written, but the save did not confirm everything it was to keep. SWBPIPE did not quit. Save again to try once more.");
  });
});

describe("Agent 0's sentences, by kind and code", () => {
  it("B1, B2 (both forms of STORED-RUN-NOT-REPLACED), B2c; another code by rule 2; none by rule 4", () => {
    expect(saveFailed("STORED-RESULT-READ-FAILED: Not saved. Project `p`'s stored run was not opened…", SERVICE)).toMatchObject({
      line: "this project's stored run was not opened, and saving now would replace it with no result. Run the model, then save; or use File > Save Model Document… to keep your edits.",
      code: "STORED-RESULT-READ-FAILED", details: [SERVICE]
    });
    expect(saveFailed("STORED-RESULT-RESTORE-REFUSED: Not saved. …", SERVICE).code).toBe("STORED-RESULT-RESTORE-REFUSED");
    expect(saveFailed("STORED-RUN-NOT-REPLACED: Not saved. Project `p` holds a stored run of this same model…", SERVICE)).toMatchObject({
      line: "this project holds a stored run, and this save has no complete run to put in its place. Run the model, then save; or keep this model as a new project with File > Save as New Local Project.",
      code: "STORED-RUN-NOT-REPLACED"
    });
    expect(saveFailed("STORED-RUN-NOT-HELD: Not saved. …", SERVICE)).toMatchObject({
      line: "this project holds a stored run that this window does not hold, and this save has no complete run to put in its place. Run the model, then save; or use File > Save Model Document… to keep your edits.",
      code: "STORED-RUN-NOT-HELD"
    });
    expect(saveFailed("PROJECT-BASE-MOVED: project `p` changed while this save was prepared; nothing was saved.", SERVICE)).toMatchObject({ line: "project p changed while this save was prepared; nothing was saved.", code: "PROJECT-BASE-MOVED" });
    expect(saveFailed(null, SERVICE)).toMatchObject({ line: "the project could not be written.", code: null });
  });
  it("B23, B28, B31, B42", () => {
    expect(projectNotFound(SERVICE, "project:p")).toMatchObject({ line: "the project was not found in the local store.", details: [SERVICE, "project:p"] });
    expect(importFailed("loop.mbf", "Error: invented", SERVICE).line).toBe("loop.mbf could not be imported.");
    expect(blankFailed("Error: invented", SERVICE).line).toBe("the new project could not be stored.");
    expect(blankFailed("PROJECT-ID-EXISTS: project `p` is already stored.", SERVICE)).toMatchObject({ line: "project p is already stored.", code: "PROJECT-ID-EXISTS" });
    expect(exportUnconfirmed("INGRESS-RAW-BODY-REQUIRED", SERVICE)).toMatchObject({
      line: "SWBPIPE could not confirm whether the export wrote its files. If you chose a folder for it, look there for the model batch file and its identity file. Reload the window or restart SWBPIPE to export again.",
      code: "INGRESS-RAW-BODY-REQUIRED"
    });
  });
  it("B36 and B37c: the handoff package", () => {
    expect(HANDOFF_NOT_WRITTEN).toEqual({
      "dialog-changed": "the working model changed while the dialog was open",
      "save-not-made": "the local project's save did not go ahead, so it has no basis state",
      "save-unconfirmed": "the local project's save could not be confirmed",
      "saved-changed": "the working model changed while the local project was saved",
      busy: "another project operation is in progress; try again when it finishes"
    });
    expect(handoffNotWritten("dialog-changed", SERVICE).line).toBe("the handoff package was not written: the working model changed while the dialog was open.");
    expect(handoffAfterKept(keptStored("Loop", SERVICE), SERVICE).line).toBe("the stored project \"Loop\" was kept, so the handoff package was not saved.");
  });
  it("N1 to N3: a stored run withheld at an open", () => {
    expect(withheldRun("refused", "STORED-RESULT-RESTORE-REFUSED", SERVICE).line).toBe("This project's stored run was not opened. The model is open for editing. To save the project, run the model first; the new run replaces the stored one.");
    expect(withheldRun("unread", "STORED-RESULT-READ-FAILED", SERVICE).line).toBe("This project's stored run could not be read. The model is open for editing. Open the project again to try once more; to save the project, run the model first, and the new run replaces the stored one.");
    expect(withheldRun("too-large", "STORED-RESULT-TOO-LARGE", SERVICE, ["147 MB", "64 MB"]).line).toBe("This project's stored run is too large to show (147 MB; the limit is 64 MB). The model is open for editing.");
  });
  it("N5 to N8: a file whose folder's update could not be confirmed", () => {
    expect(notSafelyOnDisk("model-document", "loop.json", SERVICE).line).toBe("SWBPIPE could not confirm that loop.json is safely on disk. The file could be lost if the computer stops suddenly. Save it again to check once more; if this notice returns, it is still not confirmed.");
    expect(notSafelyOnDisk("handoff", "loop-handoff", SERVICE).line).toBe("SWBPIPE could not confirm that the handoff package loop-handoff is safely on disk. The handoff package could be lost if the computer stops suddenly. Save it again to check once more; if this notice returns, it is still not confirmed.");
    expect(notSafelyOnDisk("stored-document", "p.json", SERVICE).line).toBe("SWBPIPE could not confirm that p.json is safely on disk. The file could be lost if the computer stops suddenly. The stored model was not opened: add project.units to the file, then use File > Open Model Document… to open it.");
    expect(notSafelyOnDisk("mbf", "loop.mbf", SERVICE).line).toBe("SWBPIPE could not confirm that loop.mbf and its identity file are safely on disk. Export again to check once more; if this notice returns, they are still not confirmed.");
  });
  it("N9 and N10: a copy or a blank stored and not taken up", () => {
    expect(copyNotSwitched("Loop B", "entered", SERVICE, "project:b")).toMatchObject({
      line: "This window did not switch to the copy \"Loop B\": work was entered while it was written. The working model and that work were kept here; File > Open Local Project… lists the copy.",
      details: [SERVICE, "project:b"]
    });
    expect(copyNotSwitched("Loop B", "changed", SERVICE, "project:b").line).toBe("This window did not switch to the copy \"Loop B\": the working model changed while it was written, and the copy holds the model as it was. The working model was kept here; File > Open Local Project… lists the copy.");
    expect(blankNotOpened("Untitled", true, "NEW-BLANK-SUPERSEDED", SERVICE, "project:u")).toMatchObject({
      line: "The new blank project \"Untitled\" was not opened, because work was entered while it was being created. This window keeps the working model and that work. Use File > Open Local Project… to open \"Untitled\".",
      code: "NEW-BLANK-SUPERSEDED", details: [SERVICE, "project:u"]
    });
    expect(blankNotOpened("Untitled", false, "NEW-BLANK-SUPERSEDED", SERVICE, "project:u").line).toBe("The new blank project \"Untitled\" was not opened, because the model changed while it was being created. This window keeps the changed model. Use File > Open Local Project… to open \"Untitled\".");
  });
  it("N11 and N12: a backup told as a notice", () => {
    expect(backupNotice("not-written", "Loop", "BACKUP-NO-SPACE", [SERVICE])).toMatchObject({ line: "The backup of \"Loop\" was not written. The project itself was saved.", code: "BACKUP-NO-SPACE" });
    expect(backupNotice("not-verified", "Loop", null, [SERVICE]).line).toBe("The backup of \"Loop\" was written but could not be verified. The project itself was saved.");
    expect(backupNotice("already-there", "Loop", null, [SERVICE]).line).toBe("A backup of \"Loop\" already existed and could not be verified. The project itself was saved.");
    expect(backupNotice("unknown", "Loop", null, [SERVICE]).line).toBe("Whether the backup of \"Loop\" was written is not known. The project itself was saved.");
  });
  it("what failed after an open or an import was done (the wording piece's fourth defect)", () => {
    expect(AFTER_DONE).toEqual({
      "project-model": "The model's hash could not be computed after the project was opened. SWBPIPE therefore shows the project as edited, although opening it changed nothing, and does not offer its autosaves. Open the project again to repeat the check. If you have edited nothing since, choose \"Open without saving\" when asked about unsaved edits.",
      "project-stored": "The stored project's hash could not be computed after the project was opened.",
      document: "The model's hash could not be computed after the document was opened.",
      autosave: "The model's hash could not be computed after the autosave was opened.",
      import: "The model's hash could not be computed after the file was imported."
    });
    expect(afterDone("document", "Error: invented")).toMatchObject({ code: null, details: ["Error: invented"] });
  });
  it("K1 to K7, R1 and R2, the S words", () => {
    expect(BACKUP_LINE).toEqual({
      written: "Saved. Backup written.",
      unchanged: "Saved. Backup unchanged.",
      "not-verified": "Saved. Backup not verified.",
      unknown: "Saved. Backup outcome not known.",
      "not-written": "Saved. Backup not written.",
      off: "Saved. Backups are off."
    });
    expect([RAIL_WITHHELD_CAPTION, RAIL_WITHHELD_TITLE]).toEqual(["Run not opened", "Results · Stored run not opened"]);
    expect(PROGRESS_WORDS).toEqual({ open: "Opening…", save: "Saving…", create: "Creating…", export: "Exporting…", "save-first": "Saving the project first…" });
    expect(STILL_OPEN_WAITING).toBe("Still open: waiting");
  });
});

describe("the invariants scan: no outcome sentence is written outside this module (Agent 0)", () => {
  const SRC = resolve(__dirname, "../..");
  const sources = (dir: string): string[] => readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = resolve(dir, entry.name);
    if (entry.isDirectory()) return entry.name === "test" || entry.name === "test-support" ? [] : sources(path);
    return /\.(ts|tsx)$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : [];
  });
  const files = sources(SRC).filter((path) => !path.endsWith("outcomeWords.ts")).map((path) => ({ path, text: readFileSync(path, "utf8") }));
  it("a Said is made only by the words module (its one cast)", () => {
    expect(files.filter((file) => /as (unknown as )?Said\b/.test(file.text)).map((file) => file.path)).toEqual([]);
  });
  it("no producer hands the words module a literal sentence", () => {
    // The producers: every file that takes words from the module. A builder called with a literal sentence would be a
    // sentence written outside it.
    const producers = files.filter((file) => /from "[./]*(workspace\/)?outcomeWords"/.test(file.text));
    expect(producers.length).toBeGreaterThan(5);
    const literal = /(?<![.\w])(asSaid|join|sentence|alsoBehind|carrying)\(\s*["'`][^"'`]*\s[^"'`]*["'`]/;
    expect(producers.filter((file) => literal.test(file.text)).map((file) => file.path)).toEqual([]);
  });
  it("the band shows only what the words module said: never a publication's own message", () => {
    const band = readFileSync(resolve(__dirname, "shell/ProjectOutcomeBand.tsx"), "utf8");
    expect(band).not.toMatch(/\.message\b/);
    expect(band).toMatch(/statement\.said\.line/);
  });
});
