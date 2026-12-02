// DEL-07-11 REQ-011: the words module's own test. Every sentence a person reads about a project command's outcome is
// held here ONCE, as a literal (Agent 0's sentences word for word, and each form rule by an example); every other test
// asserts the kind and the code, and reaches the text through the module. The words are Agent 0's; the owner may reverse
// any of them.
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
  AFTER_DONE, BACKUP_LINE, DID_NOT, HANDOFF_NOT_WRITTEN, PROGRESS_WORDS, RAIL_WITHHELD_CAPTION, RAIL_WITHHELD_TITLE, STILL_OPEN_WAITING,
  afterDone, alsoBehind, asSaid, backupNotice, blankFailed, blankNotOpened, blankUnconfirmed, carrying, codeOf, copyNotSwitched, copyUnconfirmed,
  couldNot, exportUnconfirmed, failed, failureCode, fitted, fromDiagnostics, fromService, handoffAfterKept, handoffNotWritten, importFailed, join,
  keptStored, notAllConfirmed, noticeFromService, notSafelyOnDisk, ownRefusal, plain, projectNotFound, projectUnconfirmed,
  saveFailed, sentence, withDidNot, withheldRun
} from "./outcomeWords";

const SERVICE = "the service's own sentence";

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
  it("rule 4: what could not be done, the failure behind Details; a failure with a code takes rule 2", () => {
    expect(failed("Error: invented failure", couldNot("the model document", "written"), SERVICE)).toMatchObject({ line: "the model document could not be written.", code: null, details: [SERVICE, "invented failure"] });
    expect(failed("PROJECT-STORE-UNAVAILABLE: the store is closed", couldNot("the project", "written"))).toMatchObject({ line: "the store is closed.", code: "PROJECT-STORE-UNAVAILABLE" });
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
  it("B9: the project", () => {
    expect(projectUnconfirmed("PROJECT-PERSISTENCE-RESPONSE-INTEGRITY", SERVICE)).toMatchObject({
      line: "SWBPIPE could not confirm the store's answer, so the project may or may not have been written. To check, open File > Open Local Project… and look at when the project was last saved.",
      code: "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY", details: [SERVICE]
    });
  });
  it("B14 and its command forms: what did not happen between the first sentence and the check", () => {
    expect(projectUnconfirmed(null, SERVICE, "quit").line).toBe("SWBPIPE could not confirm the store's answer, so the project may or may not have been written. SWBPIPE did not quit. To check, open File > Open Local Project… and look at when the project was last saved.");
    expect(DID_NOT).toEqual({
      quit: "SWBPIPE did not quit.",
      close: "The window was not closed.",
      "open-project": "The project was not opened.",
      "open-document": "The document was not opened.",
      "open-autosave": "The autosave was not opened.",
      import: "The file was not imported.",
      "new-blank": "The new project was not created.",
      handoff: "The handoff package was not saved."
    });
  });
  it("B12 and B15: a copy", () => {
    expect(copyUnconfirmed("Loop B", SERVICE).line).toBe("SWBPIPE could not confirm the store's answer, so the copy \"Loop B\" may or may not have been saved. This window stayed on your model. To check, look for \"Loop B\" in File > Open Local Project….");
    expect(copyUnconfirmed("Loop B", SERVICE, "open-project").line).toBe("SWBPIPE could not confirm the store's answer, so the copy \"Loop B\" may or may not have been saved. The project was not opened. To check, look for \"Loop B\" in File > Open Local Project….");
  });
  it("B32: a New Blank", () => {
    expect(blankUnconfirmed("Untitled", null, SERVICE).line).toBe("SWBPIPE could not confirm the store's answer, so the new project \"Untitled\" may or may not have been stored. This window stayed on your model. To check, look for \"Untitled\" in File > Open Local Project….");
  });
  it("the raw-body refusal (the sixth commit): the window can no longer write to disk", () => {
    expect(projectUnconfirmed("INGRESS-RAW-BODY-REQUIRED", SERVICE)).toMatchObject({
      line: "SWBPIPE could not confirm the store's answer, so the project may or may not have been written. This window can no longer write to disk or apply a change to the model. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then open the project: File > Open Local Project… shows when it was last saved.",
      code: "INGRESS-RAW-BODY-REQUIRED",
      details: [SERVICE, "When the project is opened, an autosave written before this is offered if it is newer than the project's last save and holds a different model; otherwise File > Recover Autosave… lists it."]
    });
    expect(projectUnconfirmed("INGRESS-RAW-BODY-REQUIRED", SERVICE, "quit").line).toBe("SWBPIPE could not confirm the store's answer, so the project may or may not have been written. SWBPIPE did not quit. This window can no longer write to disk or apply a change to the model. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then open the project: File > Open Local Project… shows when it was last saved.");
    expect(copyUnconfirmed("Loop B", SERVICE, null, "INGRESS-RAW-BODY-REQUIRED").line).toBe("SWBPIPE could not confirm the store's answer, so the copy \"Loop B\" may or may not have been saved. This window stayed on your model and can no longer write to disk or apply a change to the model. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then look for \"Loop B\" in File > Open Local Project….");
    expect(copyUnconfirmed("Loop B", SERVICE, "open-project", "INGRESS-RAW-BODY-REQUIRED").line).toBe("SWBPIPE could not confirm the store's answer, so the copy \"Loop B\" may or may not have been saved. The project was not opened. This window can no longer write to disk or apply a change to the model. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then look for \"Loop B\" in File > Open Local Project….");
    expect(blankUnconfirmed("Untitled", "INGRESS-RAW-BODY-REQUIRED", SERVICE).line).toBe("SWBPIPE could not confirm the store's answer, so the new project \"Untitled\" may or may not have been stored. This window stayed on your model and can no longer write to disk or apply a change to the model. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then look for \"Untitled\" in File > Open Local Project….");
    expect(withDidNot(projectUnconfirmed("INGRESS-RAW-BODY-REQUIRED", SERVICE), "handoff").line).toBe("SWBPIPE could not confirm the store's answer, so the project may or may not have been written. The handoff package was not saved. This window can no longer write to disk or apply a change to the model. Anything still unsaved in it will be lost when it is reloaded. Reload the window or restart SWBPIPE, then open the project: File > Open Local Project… shows when it was last saved.");
    expect(failureCode("INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes.")).toBe("INGRESS-RAW-BODY-REQUIRED");
  });
  it("B37s: a handoff after its save-first was not confirmed", () => {
    expect(withDidNot(projectUnconfirmed(null, SERVICE), "handoff").line).toBe("SWBPIPE could not confirm the store's answer, so the project may or may not have been written. The handoff package was not saved. To check, open File > Open Local Project… and look at when the project was last saved.");
  });
  it("B17: the write is its own, and its reply did not confirm all it carried", () => {
    expect(notAllConfirmed("quit", SERVICE).line).toBe("the project was written, but the save did not confirm everything it was to keep. SWBPIPE did not quit. Save again to try once more.");
  });
});

describe("Agent 0's sentences, by kind and code", () => {
  it("B1, B2 (both forms of STORED-RUN-NOT-REPLACED), B2c; another code by rule 2; none by rule 4", () => {
    expect(saveFailed("STORED-RESULT-READ-FAILED: Not saved. Project `p`'s stored run was not opened…", SERVICE)).toMatchObject({
      line: "this project's stored run was not opened, and saving now would replace it with no result. Run the model, then save; or keep your edits with File > Save Model Document….",
      code: "STORED-RESULT-READ-FAILED", details: [SERVICE]
    });
    expect(saveFailed("STORED-RESULT-RESTORE-REFUSED: Not saved. …", SERVICE).code).toBe("STORED-RESULT-RESTORE-REFUSED");
    expect(saveFailed("STORED-RUN-NOT-REPLACED: Not saved. Project `p` holds a stored run of this same model…", SERVICE)).toMatchObject({
      line: "this project holds a stored run, and this save has no complete run to put in its place. Run the model, then save; or keep this model as a new project with File > Save as New Local Project.",
      code: "STORED-RUN-NOT-REPLACED"
    });
    expect(saveFailed("STORED-RUN-NOT-HELD: Not saved. …", SERVICE)).toMatchObject({
      line: "this project holds a stored run that this window does not hold, and this save has no complete run to put in its place. Run the model, then save; or keep your edits with File > Save Model Document….",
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
    expect(notSafelyOnDisk("model-document", "loop.json", SERVICE).line).toBe("SWBPIPE could not confirm that loop.json is safely on disk: the folder's update did not complete. The file could be lost if the computer stops suddenly. Save it again to repeat the check.");
    expect(notSafelyOnDisk("handoff", "loop-handoff", SERVICE).line).toBe("SWBPIPE could not confirm that the handoff package loop-handoff is safely on disk: the folder's update did not complete. The handoff package could be lost if the computer stops suddenly. Save it again to repeat the check.");
    expect(notSafelyOnDisk("stored-document", "p.json", SERVICE).line).toBe("SWBPIPE could not confirm that p.json is safely on disk: the folder's update did not complete. The file could be lost if the computer stops suddenly. The stored model was not opened: add project.units to the file, then open it with File > Open Model Document….");
    expect(notSafelyOnDisk("mbf", "loop.mbf", SERVICE).line).toBe("SWBPIPE could not confirm that loop.mbf and its identity file are safely on disk: the folder's update may not be complete. Export again to repeat the check.");
  });
  it("N9 and N10: a copy or a blank stored and not taken up", () => {
    expect(copyNotSwitched("Loop B", "entered", SERVICE, "project:b")).toMatchObject({
      line: "This window did not switch to the copy \"Loop B\": work was entered while it was written. The working model and that work were kept here; the copy is in File > Open Local Project….",
      details: [SERVICE, "project:b"]
    });
    expect(copyNotSwitched("Loop B", "changed", SERVICE, "project:b").line).toBe("This window did not switch to the copy \"Loop B\": the working model changed while it was written, and the copy holds the model as it was. The working model was kept here; the copy is in File > Open Local Project….");
    expect(blankNotOpened("Untitled", true, "NEW-BLANK-SUPERSEDED", SERVICE, "project:u")).toMatchObject({
      line: "The new blank project \"Untitled\" was not opened, because work was entered while it was being created. This window keeps the working model and that work. Open \"Untitled\" from File > Open Local Project….",
      code: "NEW-BLANK-SUPERSEDED", details: [SERVICE, "project:u"]
    });
    expect(blankNotOpened("Untitled", false, "NEW-BLANK-SUPERSEDED", SERVICE, "project:u").line).toBe("The new blank project \"Untitled\" was not opened, because the model changed while it was being created. This window keeps the changed model. Open \"Untitled\" from File > Open Local Project….");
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
    expect(afterDone("document", "Error: invented")).toMatchObject({ code: null, details: ["invented"] });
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
