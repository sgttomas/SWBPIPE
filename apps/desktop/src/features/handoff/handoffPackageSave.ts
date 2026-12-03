// File > Save Handoff… (W-6b;
// FR-HAND-001/002, PRD §16.1). The package is a directory `<name>.swbhandoff/`
// holding the W-6a canonical model document (`model/model.json`) and a
// `schemas/handoff_package.schema.json` manifest (`handoff_package.json`) that
// binds it by SHA-256. The native command builds the manifest from the bytes it
// admits and the local store, publishes the package atomically and never trusts
// this webview's evidence for content (`src-tauri/src/handoff_package.rs`).
//
// The webview's part:
// - the explicit local-private intent (the dialog's own control) and the
//   package label;
// - the basis state: a saved state of the project whose model hash is the
//   session's is the basis; otherwise the user confirms a new state, kind
//   `handoff_basis`, default name "Handoff <date>", saved through W-12 S1's
//   store (`saveModelState`) before the package is published;
// - W-6a's admission and screening of the model bytes, under the governed route
//   `DOTH-HANDOFF-PACKAGE-008` (local-private, lossless, exact payload).
//
// Nothing here transmits anything or records telemetry (F-PIP-1). A save never
// changes the session's model, hash or solve standing.
import { invokeWithIngress, nativeFailureText, refusalIsCertain } from "../../services/nativeIngress";
import { isTauriRuntime } from "../../services/nativeMenu";
import type { ModelStateSummary } from "../../services/modelStateService";
import type { ModelDocumentSaveArgs, ModelFileDiagnostic } from "../model-file/modelDocumentSave";
import { listedItems } from "../model-file/diagnosticList";
import { cancelled, done, notDone, unconfirmed, type ProjectOutcome } from "../workspace/projectOutcome";
import { alsoBehind, basisNotSaved, basisUnconfirmed, certainNotWritten, handoffCertainProjectSaved, packageCertainBasisKept, packageRefusedBasisKept, packageMayBeThere, DIAGNOSTICS_NOT_SHOWN, couldNot, failed, fromDiagnostics, isRawBodyRefusal, notSafelyOnDisk, plain, writerUnconfirmed } from "../workspace/outcomeWords";
import { plainFailureText } from "../../services/nativeReopen";

export const HANDOFF_PACKAGE_ROUTE_ID = "DOTH-HANDOFF-PACKAGE-008";
export const HANDOFF_SAVE_INTENT_LABEL =
  "Save my handoff package, including private project data, to a folder I choose";
export const HANDOFF_NEW_STATE_LABEL = "First save the current model as a new handoff-basis model state";
export const HANDOFF_SAVE_ROUTE = { routeId: HANDOFF_PACKAGE_ROUTE_ID, intentLabel: HANDOFF_SAVE_INTENT_LABEL } as const;

export const HANDOFF_SAVE_DESKTOP_ONLY = "HANDOFF-SAVE-DESKTOP-ONLY";
export const HANDOFF_SAVE_RECEIPT_INVALID = "HANDOFF-SAVE-RECEIPT-INVALID";
export const HANDOFF_STATE_NAME_REQUIRED = "HANDOFF-STATE-NAME-REQUIRED";
export const HANDOFF_LABEL_REQUIRED = "HANDOFF-LABEL-REQUIRED";

/** The native command's arguments (`save_handoff_package`). */
export type HandoffSaveArgs = ModelDocumentSaveArgs & { basisStateId: string; packageLabel: string };

export type HandoffSaveOutcome =
  | { outcome: "cancelled" }
  | {
      outcome: "saved";
      package_name: string;
      model_hash: string;
      export_hash: string;
      basis_state_id: string;
      replaced_existing: boolean;
      durability: string;
      warnings: ModelFileDiagnostic[];
    }
  | { outcome: "refused"; diagnostics: ModelFileDiagnostic[] };

/** The basis the dialog shows: a saved state of this model, or a new one to confirm. */
export type HandoffBasis =
  | { kind: "existing"; state: ModelStateSummary }
  | { kind: "new"; defaultName: string };

/** "Handoff <local date>", e.g. "Handoff 2026-10-24". */
export function defaultHandoffStateName(now: Date = new Date()): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `Handoff ${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/** The saved state of the project whose model hash is the session's: the basis.
 * A project holds at most one state per model hash (W-12 S1). */
export function findBasisState(states: ReadonlyArray<ModelStateSummary>, projectId: string, modelHash: string): ModelStateSummary | null {
  return states.find((state) => state.project_id === projectId && state.model_hash === modelHash) ?? null;
}

export function handoffBasis(states: ReadonlyArray<ModelStateSummary>, projectId: string, modelHash: string, now?: Date): HandoffBasis {
  const state = findBasisState(states, projectId, modelHash);
  return state ? { kind: "existing", state } : { kind: "new", defaultName: defaultHandoffStateName(now) };
}

type PlainObject = Record<string, unknown>;

function isPlainObject(value: unknown): value is PlainObject {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isDiagnostic(value: unknown): value is ModelFileDiagnostic {
  return isPlainObject(value) && typeof value.code === "string" && typeof value.path === "string" && typeof value.message === "string";
}

const SHA256 = /^sha256:[0-9a-f]{64}$/;

/** The native outcome, read strictly: anything else is a named refusal. */
export function readHandoffOutcome(value: unknown): HandoffSaveOutcome {
  if (isPlainObject(value)) {
    if (value.outcome === "cancelled") return { outcome: "cancelled" };
    if (value.outcome === "refused" && Array.isArray(value.diagnostics) && value.diagnostics.every(isDiagnostic)) {
      return { outcome: "refused", diagnostics: value.diagnostics };
    }
    if (value.outcome === "saved" && typeof value.package_name === "string" && typeof value.model_hash === "string" && SHA256.test(value.model_hash)
      && typeof value.export_hash === "string" && SHA256.test(value.export_hash) && typeof value.basis_state_id === "string"
      && typeof value.replaced_existing === "boolean" && typeof value.durability === "string"
      && Array.isArray(value.warnings) && value.warnings.every(isDiagnostic)) {
      return {
        outcome: "saved",
        package_name: value.package_name,
        model_hash: value.model_hash,
        export_hash: value.export_hash,
        basis_state_id: value.basis_state_id,
        replaced_existing: value.replaced_existing,
        durability: value.durability,
        warnings: value.warnings
      };
    }
  }
  return { outcome: "refused", diagnostics: [{ code: HANDOFF_SAVE_RECEIPT_INVALID, path: "", message: "The native save returned an unreadable outcome." }] };
}

/** The native save: admission, the chooser (documents folder) and the atomic publication. */
export async function saveHandoffPackage(args: HandoffSaveArgs): Promise<HandoffSaveOutcome> {
  if (!isTauriRuntime()) {
    return { outcome: "refused", diagnostics: [{ code: HANDOFF_SAVE_DESKTOP_ONLY, path: "", message: "Saving a handoff package needs the desktop app." }] };
  }
  const outcome = readHandoffOutcome(await invokeWithIngress<unknown>("save_handoff_package", args, { act: true }));
  if (outcome.outcome === "saved" && (outcome.model_hash !== args.claimedModelHash || outcome.basis_state_id !== args.basisStateId)) {
    return { outcome: "refused", diagnostics: [{ code: HANDOFF_SAVE_RECEIPT_INVALID, path: "", message: `The saved package ${outcome.package_name} does not name the session's model hash and basis state; do not rely on it.` }] };
  }
  return outcome;
}

function listed(diagnostics: ReadonlyArray<ModelFileDiagnostic>, limit: number, withMessage: boolean): string {
  return listedItems(diagnostics, limit, withMessage);
}

export function handoffSaveRefusalMessage(diagnostics: ReadonlyArray<ModelFileDiagnostic>): string {
  return `Save handoff refused: ${listed(diagnostics, 8, true)}`;
}

/** The person's Cancel of the Save Handoff… dialog: the chooser's cancelled sentence. */
export const HANDOFF_SAVE_CANCELLED = "Save handoff cancelled; nothing was written.";

/** The status line for a native outcome, with its kind (DEL-07-11 REQ-011): saved is done (raising a notice when its
 * durability is uncertain), refused is not done, cancelled is cancelled; `basisNote` names a state saved for this handoff.
 * The band's words: rule 3 for a refusal ("the handoff package"), Agent 0's N6 for an uncertain durability. */
export function handoffSaveMessage(outcome: HandoffSaveOutcome, basisNote = "", basisKept: string | null = null): ProjectOutcome {
  const note = basisNote ? ` ${basisNote}` : "";
  if (outcome.outcome === "cancelled") return cancelled(`${HANDOFF_SAVE_CANCELLED}${note}`);
  if (outcome.outcome === "refused") return handoffSaveRefused(outcome.diagnostics, note, basisKept);
  const uncertain = outcome.durability !== "durable";
  const durability = uncertain ? " The package was saved, but its folder sync did not complete; its durability is uncertain." : "";
  const warnings = outcome.warnings.length > 0 ? ` Warnings: ${listed(outcome.warnings, 4, false)}.` : "";
  const message = `Saved handoff package ${outcome.package_name} (model hash ${outcome.model_hash}; export hash ${outcome.export_hash}; basis state ${outcome.basis_state_id}).${durability}${warnings}${note}`;
  return done(message, uncertain ? notSafelyOnDisk("handoff", outcome.package_name, message) : null);
}

/** A refused handoff save (rule 3), in the project line's words and the band's. An invalid receipt is written without
 * its reply being confirmed (the wording piece's third defect, Agent 0): unconfirmed, its message the reason. */
export function handoffSaveRefused(diagnostics: ReadonlyArray<ModelFileDiagnostic>, note = "", basisKept: string | null = null): ProjectOutcome {
  const placed = handoffRefusalClass(diagnostics);
  // (iii): the basis state is gone; nothing is said of it staying, not even the note's "it stays saved".
  const message = `${handoffSaveRefusalMessage(diagnostics)}${placed === "basis-gone" ? "" : note}`;
  const said = fromDiagnostics("the handoff package", diagnostics, message);
  switch (placed) {
    // (ii) (Agent 0, decision 25): the package is, or may be, at the destination: never "not written".
    case "may-be-there": return unconfirmed(message, packageMayBeThere(basisKept, diagnostics.find((item) => classOf(item.code) === "may-be-there")?.code ?? said.code, said.details));
    // (iii): rule 2, the native sentence as the first line.
    case "basis-gone": return notDone(message, said);
    // (i): as round three's S1 left it.
    case "not-there": return notDone(message, basisKept !== null ? packageRefusedBasisKept(basisKept, said.code, said.details) : said);
  }
}

/** Commit 17 (Agent 0, decision 25, A): what each refusal of the package write establishes, by its code, from the native
 * source (wording/c17-handoff-refusal-table.md, which the reader checks). (i) nothing of the package is at the destination;
 * (ii) it is, or may be, or the code cannot be placed with certainty; (iii) the basis state is no longer there. */
const MAY_BE_THERE: ReadonlySet<string> = new Set([
  "HANDOFF-DESTINATION-CHANGED", "HANDOFF-ROLLBACK-WITHHELD", "HANDOFF-PUBLISH-UNVERIFIED", "HANDOFF-WORKER-FAILED",
  "STORE-READ-MEMORY-UNAVAILABLE", HANDOFF_SAVE_RECEIPT_INVALID
]);
const NOT_THERE: ReadonlySet<string> = new Set([
  "HANDOFF-DESTINATION-INVALID", "HANDOFF-DESTINATION-NOT-PACKAGE", "HANDOFF-PUBLISH-FAILED", "HANDOFF-REPLACE-UNSUPPORTED",
  "HANDOFF-NEW-NAME-UNSUPPORTED", "HANDOFF-DESTINATION-APPEARED", "HANDOFF-LABEL-INVALID", "HANDOFF-DISPOSITION-MALFORMED",
  "HANDOFF-STATE-STORE-UNAVAILABLE", "HANDOFF-BASIS-STATE-MISMATCH", "HANDOFF-UNIT-UNDERIVABLE", "HANDOFF-ID-UNMAPPABLE",
  "HANDOFF-RULE-PACK-STORE-UNAVAILABLE", "HANDOFF-PICKER-PATH-INVALID", HANDOFF_SAVE_DESKTOP_ONLY
]);
export const HANDOFF_BASIS_STATE_MISSING = "HANDOFF-BASIS-STATE-MISSING";
type RefusalClass = "not-there" | "may-be-there" | "basis-gone";
/** A code's class. Any code not beginning HANDOFF- is the preparation's (the publish stage builds only HANDOFF- codes), so
 * nothing was written; an unlisted HANDOFF- code is (ii). */
function classOf(code: string): RefusalClass {
  if (MAY_BE_THERE.has(code)) return "may-be-there";
  if (code === HANDOFF_BASIS_STATE_MISSING) return "basis-gone";
  return NOT_THERE.has(code) || !code.startsWith("HANDOFF-") ? "not-there" : "may-be-there";
}
/** A refusal's class: (ii) if any of its codes is; else (iii) if any is; else (i). The bounded list's count does not count. */
export function handoffRefusalClass(diagnostics: ReadonlyArray<ModelFileDiagnostic>): RefusalClass {
  const classes = diagnostics.filter((item) => item.code !== DIAGNOSTICS_NOT_SHOWN).map((item) => classOf(item.code));
  if (classes.length === 0 || classes.includes("may-be-there")) return "may-be-there";
  return classes.includes("basis-gone") ? "basis-gone" : "not-there";
}

/** The handoff's basis state refused or failed: told as itself, never as the package (round two's finding 3; Agent 0,
 * decisions 20, Q2). The package write was not sent. `projectSavedFirst`: this command saved the project first, that
 * save having returned confirmed (PR 689 round two's B1). */
export function handoffBasisFailed(error: unknown, projectSavedFirst = false): ProjectOutcome {
  const native = nativeFailureText(error);
  const own = plainFailureText(error) ?? native;
  // Round one, B3: the basis call begun after the window could no longer write wrote nothing; round two, B1: a project
  // this command saved first is said.
  if (isRawBodyRefusal(native) && refusalIsCertain(error)) return notDone(own, projectSavedFirst ? handoffCertainProjectSaved(null, own) : certainNotWritten(own));
  if (isRawBodyRefusal(native)) return unconfirmed(own, basisUnconfirmed(own));
  const message = handoffSaveFailureMessage(error);
  return notDone(message, basisNotSaved(native, message));
}

/** Round three's S3 (Agent 0, decisions 24): the basis state's reply came back and could not be read: it may have been
 * saved, and the package was not written. The window can still write, so no raw-body middle. */
export function handoffBasisUnreadable(error: unknown): ProjectOutcome {
  // The message is the failure's own text, as on the raw path (option B; no sentence of ours around it).
  const own = plainFailureText(error) ?? nativeFailureText(error);
  return unconfirmed(own, basisUnconfirmed(own, false));
}

export function handoffSaveFailureMessage(error: unknown): string {
  return `Save handoff failed: ${nativeFailureText(error)}`;
}

/** A failed handoff save (rule 4, or rule 2 where the failure carries a code; Agent 0's "the handoff package"). `what`:
 * the read before the dialog ("the project's saved states could not be read."). `basisKept`: the name of the basis state
 * this command saved, its call having returned. `projectSavedFirst`: this command saved the project first, that save
 * having returned confirmed (round two's B1). */
export function handoffSaveFailed(error: unknown, note = "", what: "write" | "read-states" = "write", basisKept: string | null = null, projectSavedFirst = false): ProjectOutcome {
  // The commit 10 repair (second reader's finding 4; Agent 0's words): the package write refused INGRESS-RAW-BODY-REQUIRED
  // may have been published by its first send; it is not confirmed, never "Not saved". A read of the saved states wrote
  // nothing and stays "could not be read".
  const native = nativeFailureText(error);
  if (what === "write" && isRawBodyRefusal(native)) {
    // Word for word (R1); and the basis state this handoff saved first stays readable in the statement (round two's
    // finding 12 and Gemini's should-fix 1): a later notice cannot make it unreachable.
    const own = plainFailureText(error) ?? native;
    const sentence = `${own}${note}`;
    // Round one, B3 (Agent 0's words): the package begun after the window could no longer write was not written; a basis
    // state this command saved before stays saved, by its name.
    // Round two's B1: the whole command, a project saved first included; B3: the basis note stays behind Details, as the
    // unconfirmed form keeps it.
    if (refusalIsCertain(error)) {
      const form = projectSavedFirst ? handoffCertainProjectSaved(basisKept, own)
        : basisKept !== null ? packageCertainBasisKept(basisKept, own) : certainNotWritten(own);
      return notDone(sentence, note.trim() ? alsoBehind(form, note.trim()) : form);
    }
    const written = writerUnconfirmed("handoff", own);
    return unconfirmed(sentence, note.trim() ? alsoBehind(written, note.trim()) : written);
  }
  const message = `${handoffSaveFailureMessage(error)}${note}`;
  return notDone(message, failed(nativeFailureText(error), what === "write" ? couldNot("the handoff package", "written") : couldNot("the project's saved states", "read"), message));
}
