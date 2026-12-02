// DEL-07-11 REQ-011 (Agent 0, choice (a)): a guarded command that did not go ahead because its save-first did not confirm
// says how to see whether the store holds the write after the words that the store may hold it, and never says those
// words twice. The save's `detail` already says them wherever the product produces an in-place or a copy ending today
// (`saveContinuation`: SAVE_UNCONFIRMED, and the copy's "…the store may hold this copy"), so no sentence the product can
// produce changes; the antecedent is added, by value, only to an ending without a detail. Each guarded command's every
// form is read whole, so that a doubled or a missing antecedent fails. All data are invented.
import { describe, expect, it } from "vitest";
import { guardRefusalOutcome, NO_UNAPPLIED_WORK, type SaveWritten } from "./unsavedChangesGuard";
import { SAVE_AGAIN, checkSentence, copyUnconfirmed, notAllConfirmed, ownRefusal, projectUnconfirmed, type GuardedCommand } from "../workspace/outcomeWords";
import { projectStatusWords, type ProjectOperation } from "../workspace/projectOutcome";

const KEPT = { edited: true, unapplied: NO_UNAPPLIED_WORK };
// The save's details, as `saveContinuation` gives them (workspaceSession.ts).
const IN_PLACE_DETAIL = "the save could not be confirmed, because its reply could not be verified; the store may hold this write, and the next save asks before anything is replaced";
const COPY_DETAIL = "a copy was sent to be saved as a new local project, \"Invented\" (project:invented:copy-1), and its reply could not be verified, so this window did not take it up; the store may hold this copy";
const VERIFIED_COPY_DETAIL = "the save wrote a copy as a new local project, \"Invented\" (project:invented:copy-1), and this window did not take it up: work was entered while it was written";
const CHECK = "To see whether it does, open File > Open Local Project… and read when this project was last saved.";
const LOOK = "To see whether it does, use File > Open Local Project… to look for it.";
const WHAT = "the working model and its unsaved edits were kept.";

/** Every guarded command, by the words its refusal begins with. */
const COMMANDS: readonly (readonly [string, string, GuardedCommand])[] = [
  ["Open Local Project", "Not opened", "open-project"],
  ["Open Model Document", "Not opened", "open-document"],
  ["Import MBF", "Not imported", "import"],
  ["New Blank", "Not created", "new-blank"],
  ["Quit", "Not quit", "quit"],
  ["Close", "Window not closed", "close"]
];
const COPY = { name: "Invented", id: "project:invented:copy-1", sentAt: new Date(2026, 11, 2, 12, 40, 11).getTime() };
/** The operation each guarded command's refusal is published under (workspaceSession.ts, `sayRefusal`). */
const REFUSAL_OPERATION: Record<GuardedCommand, ProjectOperation | null> = {
  "open-project": "open_kept_edits", "open-document": "open_model_kept_edits", "open-autosave": "open_model_kept_edits",
  import: "import_mbf_kept_edits", "new-blank": "create_blank_kept_edits", quit: "quit_kept_edits", close: "close_kept_edits", handoff: null, "open-state": null
};

describe.each(COMMANDS)("%s's save-first not confirmed, read whole", (_command, refused, command) => {
  const said = (written: SaveWritten | undefined, detail?: string) =>
    guardRefusalOutcome("not-confirmed", refused, KEPT, { ...(detail ? { detail } : {}), ...(written ? { written } : {}), ...(written?.startsWith("copy") ? { copy: COPY } : {}) }, command);
  // The band's words (Agent 0, rule 5 and B17), through the words module; the message is the guard's own sentence.
  const words = (outcome: ReturnType<typeof said>) => ("said" in outcome ? outcome.said : null);
  it("in place, as the product produces it: the detail says the store may hold this write; nothing is added before the ending", () => {
    const outcome = said("in-place-unverified", IN_PLACE_DETAIL);
    expect(words(outcome)).toEqual(projectUnconfirmed({ message: outcome.message }, command));
    expect(outcome).toMatchObject({
      kind: "unconfirmed",
      message: `${refused}: ${IN_PLACE_DETAIL}. Nothing was closed or replaced, and ${WHAT} ${CHECK}`
    });
  });
  it("in place without a detail: the antecedent is said once, before the ending", () => {
    expect(said("in-place-unverified")).toMatchObject({
      kind: "unconfirmed",
      message: `${refused}: the save's reply did not confirm everything it was to keep, so ${WHAT} The store may hold this save. ${CHECK}`
    });
  });
  it("a copy, as the product produces it: the detail says the store may hold this copy; nothing is added before the ending", () => {
    const outcome = said("copy-unverified", COPY_DETAIL);
    expect(words(outcome)).toEqual(copyUnconfirmed(COPY.name, { message: outcome.message, sentAt: COPY.sentAt }, command));
    expect(outcome).toMatchObject({
      kind: "unconfirmed",
      message: `${refused}: ${COPY_DETAIL}. Nothing was closed or replaced, and ${WHAT} ${checkSentence(COPY.name, COPY.sentAt)}`
    });
  });
  it("a copy without a detail: the antecedent is said once, before the ending", () => {
    expect(said("copy-unverified")).toMatchObject({
      kind: "unconfirmed",
      message: `${refused}: the save's reply did not confirm everything it was to keep, so ${WHAT} The store may hold this copy. ${checkSentence(COPY.name, COPY.sentAt)}`
    });
  });
  it("a copy whose reply verified is not done, with no ending; a reply that did not confirm everything names no write and has none", () => {
    const verified = said("copy-verified", VERIFIED_COPY_DETAIL);
    expect(words(verified)).toEqual(ownRefusal(verified.message));
    expect(verified).toMatchObject({
      kind: "not-done",
      message: `${refused}: ${VERIFIED_COPY_DETAIL}. Nothing was closed or replaced, and ${WHAT}`
    });
    const notAll = said(undefined);
    expect(words(notAll)).toEqual(notAllConfirmed(command, notAll.message));
    // B17 (Agent 0): led "Save not confirmed", never the command's own refusal, and it ends on what a person can do.
    expect(projectStatusWords({ operation: REFUSAL_OPERATION[command]!, outcome: notAll } as never)).toBe("Save not confirmed");
    expect(words(notAll)?.line.endsWith(` ${SAVE_AGAIN}`)).toBe(true);
    expect(notAll).toMatchObject({
      kind: "unconfirmed",
      message: `${refused}: the save's reply did not confirm everything it was to keep, so ${WHAT}`
    });
  });
  it("no form says the store may hold the write twice", () => {
    for (const [written, detail] of [["in-place-unverified", IN_PLACE_DETAIL], ["in-place-unverified", undefined], ["copy-unverified", COPY_DETAIL], ["copy-unverified", undefined]] as const) {
      expect(said(written, detail).message.match(/the store may hold this/gi)).toHaveLength(1);
    }
  });
});

// The wording piece's sixth commit: a Save first refused INGRESS-RAW-BODY-REQUIRED (told as unconfirmed) makes the guarded
// command say Agent 0's words for a window that can no longer write, with its own sentence after the first.
describe.each(COMMANDS)("%s's save-first refused INGRESS-RAW-BODY-REQUIRED", (_command, refused, command) => {
  // The ninth commit (Agent 0): the guard's sentence carries the native refusal's own sentence, never a next save or a
  // check in this window (the save-first's after-dispatch detail and the check sentence are dropped).
  it("its message carries the native sentence and says nothing of a next save or of checking in this window", () => {
    const native = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send `save_local_project`'s arguments as raw UTF-8 JSON bytes.";
    const saveFirst = { lead: "Save not confirmed", said: projectUnconfirmed({ message: native, failure: native }), message: native };
    const inPlace = guardRefusalOutcome("not-confirmed", refused, KEPT, { detail: IN_PLACE_DETAIL, written: "in-place-unverified" }, command, saveFirst);
    expect(inPlace.message).toBe(`${refused}: ${native} Nothing was closed or replaced, and ${WHAT}`);
    const copied = guardRefusalOutcome("not-confirmed", refused, KEPT, { detail: COPY_DETAIL, written: "copy-unverified", copy: COPY }, command, saveFirst);
    expect(copied.message).toBe(`${refused}: ${native.replace(/\.$/, "")}; a copy was sent to be saved as a new local project, "${COPY.name}" (${COPY.id}), and the store may hold it. Nothing was closed or replaced, and ${WHAT}`);
    for (const outcome of [inPlace, copied]) {
      expect(outcome.kind).toBe("unconfirmed");
      const shown = "said" in outcome && outcome.said ? [outcome.message, outcome.said.line, ...outcome.said.details] : [outcome.message];
      for (const text of shown) expect(text).not.toMatch(/next save|To see whether it does|To check, open File|look for it under/);
    }
  });
  it("says the window can no longer write, and what the command did not do", () => {
    const saveSaid = projectUnconfirmed({ message: "the save's own sentence", code: "INGRESS-RAW-BODY-REQUIRED" });
    const outcome = guardRefusalOutcome("not-confirmed", refused, KEPT, { detail: IN_PLACE_DETAIL, written: "in-place-unverified" }, command,
      { lead: "Save not confirmed", said: saveSaid, message: "the save's own sentence" });
    expect(outcome.kind).toBe("unconfirmed");
    expect("said" in outcome && outcome.said).toEqual(projectUnconfirmed({ message: outcome.message, failure: "the save's own sentence", code: "INGRESS-RAW-BODY-REQUIRED", also: saveSaid.details }, command));
  });
});

// Commit 10 (first reader's blocking 3; Agent 0: repaired where the statement is built): a guarded command whose Save
// first was not confirmed carries the save's own sentence behind Details and the save's code, whatever the code.
describe.each(COMMANDS)("%s's save-first not confirmed by PROJECT-PERSISTENCE-RESPONSE-INTEGRITY", (_command, refused, command) => {
  it("carries the save's sentence behind Details and its code in the code element, in place and as a copy", () => {
    const failure = "PROJECT-PERSISTENCE-RESPONSE-INTEGRITY: the reply names another project.";
    const message = `The save's reply could not be verified: ${failure}`;
    const saveFirst = { lead: "Save not confirmed", said: projectUnconfirmed({ message, failure }), message };
    for (const decision of [{ detail: IN_PLACE_DETAIL, written: "in-place-unverified" as const }, { detail: COPY_DETAIL, written: "copy-unverified" as const, copy: COPY }]) {
      const outcome = guardRefusalOutcome("not-confirmed", refused, KEPT, decision, command, saveFirst);
      expect(outcome.kind).toBe("unconfirmed");
      const shown = "said" in outcome ? outcome.said! : null;
      expect(shown?.code).toBe("PROJECT-PERSISTENCE-RESPONSE-INTEGRITY");
      expect(shown?.details).toContain(message);
      expect(shown?.details).toContain(failure);
    }
  });
});

describe("the other guard outcomes keep their kinds", () => {
  it("the person's Cancel is cancelled; a save not made, work entered, a hand-over or a busy session is not done", () => {
    expect(guardRefusalOutcome("cancelled", "Not imported", KEPT)).toMatchObject({ kind: "cancelled", message: `Not imported: ${WHAT}` });
    for (const outcome of ["not-saved", "entered-during-save", "entered-while-asked", "not-kept", "busy", "hand-over"] as const) {
      expect(guardRefusalOutcome(outcome, "Not imported", KEPT).kind).toBe("not-done");
    }
  });
});
