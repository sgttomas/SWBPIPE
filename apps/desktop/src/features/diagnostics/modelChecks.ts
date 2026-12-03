// On-demand model checks: the
// model's existing checks, run when the user asks and by themselves whenever the
// model opens or changes without a completed run for it (workspaceSession), with their
// findings as the checks state them. No check is defined here; each comes from its owner:
// - the solve's own checks before stiffness formation (input validation, the
//   restraint pre-checks and the W-8 topology checks) and the solve's load
//   generation for every load case, which names each missing solve input
//   (core/product_physics/src/validation/model_checks.rs), through the native
//   `check_preview_model` command under the memory pool in the app, or the wasm
//   engine's bounded `model_checks_json` in the browser preview;
// - the W-13 model-data slot checks of the one document validator, run by the
//   same native command or wasm call, in the same bounded report;
// - the W-13 library-reference findings the store published for this model,
//   within what the report leaves of its bound.
// Running them never changes the model: each reads a copy of its JSON text or
// the model value as it stands.
import { invoke } from "@tauri-apps/api/core";
import type { Diagnostic, EntityRef, PreviewModel } from "../../types";
import { loadedWasmEngine, WASM_ENGINE_BUILD_COMMAND } from "../../services/wasmEngine/loadWasmEngine";
import { IngressRequestRetiredError, invokeWithIngress, nativeFailureText } from "../../services/nativeIngress";
import { ResourceUnavailableError } from "../../services/memoryPool";
import { isTauriRuntime } from "../../services/nativeMenu";
import { DOCUMENT_VALIDATOR_SOURCE } from "../model-data/documentDiagnostics";
import { resolveEntitySelection } from "../results/resultInterpretation";

export const SOLVE_CHECKS_SOURCE = "core/product_physics/src/validation/model_checks.rs";

export type ModelCheckGroupId = "solve" | "slots" | "library";

export const MODEL_CHECK_GROUP_LABELS: Record<ModelCheckGroupId, string> = {
  solve: "Solve input, restraint and topology checks",
  slots: "Model-data slot checks",
  library: "Library references"
};

export type ModelCheckFinding = Readonly<{
  key: string;
  group: ModelCheckGroupId;
  diagnostic: Diagnostic;
  /** The first affected reference that names a model entity; null when none does. */
  entity: EntityRef | null;
}>;

/** Whether the solve's checks ran: they need the wasm engine and a model the solve can read. */
export type SolveChecksOutcome =
  | Readonly<{ kind: "checked" }>
  | Readonly<{ kind: "refused"; refusal: string }>
  /** `started` where the checks started and failed before they finished; otherwise
   * they did not run. */
  | Readonly<{ kind: "unavailable"; reason: string; started?: boolean }>;

export type ModelCheckRun = Readonly<{
  /** The model value the checks read; a later model is a different value. */
  model: PreviewModel;
  solve: SolveChecksOutcome;
  findings: readonly ModelCheckFinding[];
  /** Findings past the report's bound in each group, counted but not listed. */
  notShown: Readonly<Record<ModelCheckGroupId, number>>;
  /** How many of the findings not listed, in all groups, are blocking or errors. */
  notShownBlocking: number;
  /** The same count for each group. */
  notShownBlockingByGroup: Readonly<Record<ModelCheckGroupId, number>>;
  /** Where the library-reference findings could not be collected, why; the library
   * group then lists nothing and its findings are unknown. */
  libraryNotCompleted?: string;
  /** Where a later run of the checks on this same model value did not complete, why.
   * The findings are this run's, the last that completed for the model value. */
  laterCheckNotCompleted?: string;
  /** The engine's serialized findings (solve and slots), counted against the
   * report's bound; the library group takes what is left. */
  engineBytes?: number;
  /** Whether showing this run moves keyboard focus to its outcome: a run the
   * person or a Solve request asked for does; one the session published by itself
   * (the automatic check, a refresh of the library-reference findings) does not,
   * so an editor keeps focus. Absent reads as true. */
  focusSummary?: boolean;
}>;

/** The browser engine's input bound, as the engine itself refuses above it
 * (`operation_applier::MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES`, 4 MiB), in UTF-8 bytes. */
export const MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES = 4 * 1024 * 1024;
export const MODEL_CHECKS_INPUT_TOO_LARGE = "MODEL-CHECKS-INPUT-TOO-LARGE";
/** The report's bound on serialized findings (`operation_applier::MODEL_CHECKS_MAX_RESPONSE_BYTES`). */
export const MODEL_CHECKS_MAX_RESPONSE_BYTES = 1024 * 1024;


type ModelChecksReport = {
  document_kind?: string;
  checked?: boolean;
  diagnostics?: Array<Diagnostic & { truncated?: boolean }>;
  diagnostics_not_shown?: number;
  /** How many of the solve findings not shown are blocking or errors. */
  diagnostics_not_shown_blocking?: number;
  /** The slot findings, already in the Diagnostics list's shape (id, code, severity, message, affected_refs, source, path). */
  slot_findings?: Array<Diagnostic & { path?: string; truncated?: boolean }>;
  slot_findings_not_shown?: number;
  slot_findings_not_shown_blocking?: number;
  refusal?: string;
  refusal_truncated?: boolean;
  refusal_code?: string;
  error?: { code: string; message: string };
};

type EngineChecks = {
  outcome: SolveChecksOutcome;
  solve: Diagnostic[];
  slots: Diagnostic[];
  notShown: { solve: number; slots: number };
  notShownBlocking: number;
  notShownBlockingByGroup: { solve: number; slots: number };
  /** The report's serialized findings, counted against the bound. */
  bytes: number;
};

/** The checks did not run: a refusal established before any start (the engine not
 * loaded, the input over the browser's bound, the engine's own refusal to check, a
 * retired request never sent, the native pool's refusal to admit). */
function unavailable(reason: string): EngineChecks {
  return { outcome: { kind: "unavailable", reason }, solve: [], slots: [], notShown: { solve: 0, slots: 0 }, notShownBlocking: 0, notShownBlockingByGroup: { solve: 0, slots: 0 }, bytes: 0 };
}

/** The checks did not complete: their execution failed, or whether they started is not known. */
function notCompleted(reason: string): EngineChecks {
  return { ...unavailable(reason), outcome: { kind: "unavailable", reason, started: true } };
}

/** The native pool's refusals to a worker already running; every other refusal is to admit. */
const RUNNING_WORKER_REFUSALS: ReadonlySet<string> = new Set(["worker_cap_exceeded", "worker_growth_refused", "worker_footprint_exceeded"]);

/** Whether a native failure of the checks is established as a refusal before their start:
 * a retired request was never sent, and an admission refusal stops the request before a
 * worker starts. Any other failure, a refusal to a running worker included, is one whose
 * start is not established. */
function refusedBeforeStart(error: unknown): boolean {
  if (error instanceof IngressRequestRetiredError) return true;
  return error instanceof ResourceUnavailableError && !RUNNING_WORKER_REFUSALS.has(error.refusal.kind);
}

/** The UTF-8 length of `text`, counted without encoding it; it stops counting
 * once the length passes `limit` (Codex review r2 of #1665: a UTF-16 count
 * undercounts non-ASCII text). */
export function utf8ByteLength(text: string, limit = Number.MAX_SAFE_INTEGER): number {
  let bytes = 0;
  for (let index = 0; index < text.length && bytes <= limit; index += 1) {
    const unit = text.charCodeAt(index);
    if (unit < 0x80) bytes += 1;
    else if (unit < 0x800) bytes += 2;
    else if (unit >= 0xd800 && unit <= 0xdbff && index + 1 < text.length) {
      const next = text.charCodeAt(index + 1);
      if (next >= 0xdc00 && next <= 0xdfff) {
        bytes += 4;
        index += 1;
      } else bytes += 3;
    } else bytes += 3;
  }
  return bytes;
}

/** Cancels the native check in progress (`cancel_model_checks`): the native
 * host kills its worker and releases the worker's grant, as for a cancelled
 * solve. The session calls it when the project session changes, which retires
 * the check's request; a newer check and a page load cancel it natively. Best
 * effort; never throws. */
export async function cancelNativeModelChecks(): Promise<void> {
  try {
    await invoke("cancel_model_checks");
  } catch {
    // Best effort: the next check or page load cancels it too.
  }
}

/** A native refusal of the checks, read for this command. A check does not
 * queue: when every worker slot stays occupied through its start wait it ends,
 * so the solve's "waits until one finishes" reading would be untrue here
 * (Codex review r4 of #1665). */
function checkFailureText(error: unknown): string {
  if (error instanceof ResourceUnavailableError && error.refusal.kind === "worker_limit_reached") {
    const { running, limit } = error.refusal;
    return `Refused by the native memory pool: Model checks could not start because all worker slots are occupied (${running} running, limit ${limit}). Run model checks again after a running worker finishes.`;
  }
  return nativeFailureText(error);
}

/** `stillCurrent`: a retired request is never sent. `act`: the person's own Validate or Solve, not the product's recheck
 * after a model change; only what a refusal of the window's writes says again depends on it (DEL-07-07). */
export type ModelChecksOptions = { stillCurrent?: () => boolean; act?: true };

/** The engine's checks for `model`: the solve's checks before stiffness
 * formation, its load generation's findings and the W-13 slot checks, in one bounded report. In the native app
 * they run in the native host (`check_preview_model`), admitted by its memory
 * pool and run in a capped worker as a solve is; in the browser preview, in the
 * wasm engine, for a model text of at most `MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES`
 * UTF-8 bytes, counted before the text is passed to the engine. A refusal leaves
 * both groups not run. */
export async function engineModelChecks(model: PreviewModel, options: ModelChecksOptions = {}): Promise<EngineChecks> {
  let report: ModelChecksReport;
  if (isTauriRuntime()) {
    try {
      // A request its caller has retired is never sent, nor resent after a headroom refusal.
      report = await invokeWithIngress<ModelChecksReport>("check_preview_model", { model }, { stillCurrent: options.stillCurrent, ...(options.act ? { act: true } : {}) });
    } catch (error) {
      return refusedBeforeStart(error) ? unavailable(checkFailureText(error)) : notCompleted(checkFailureText(error));
    }
  } else {
    const engine = loadedWasmEngine();
    if (!engine) return unavailable(`The model checks are in the wasm engine, which is not loaded; build it with \`${WASM_ENGINE_BUILD_COMMAND}\`.`);
    const text = JSON.stringify(model);
    const bytes = utf8ByteLength(text, MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES);
    if (bytes > MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES) {
      return unavailable(`${MODEL_CHECKS_INPUT_TOO_LARGE}: the browser preview checks a model text of at most ${MODEL_CHECKS_MAX_BROWSER_INPUT_BYTES} bytes; this one is longer. The desktop app checks larger models under its memory pool.`);
    }
    try {
      report = JSON.parse(engine.modelChecksJson(text)) as ModelChecksReport;
    } catch (error) {
      return notCompleted(`The model checks did not return a report: ${String(error)}`);
    }
  }
  if (report.error) return notCompleted(`${report.error.code}: ${report.error.message}`);
  if (report.checked === false && report.refusal_code) return unavailable(report.refusal ?? report.refusal_code);
  if (typeof report.checked !== "boolean" || !Array.isArray(report.diagnostics) || !Array.isArray(report.slot_findings)) {
    return notCompleted("The model checks returned a report the desktop cannot read.");
  }
  const slots = report.slot_findings.map((item) => ({ ...item, source: item.source ?? DOCUMENT_VALIDATOR_SOURCE }));
  const solve = report.diagnostics.map((item) => ({ ...item, source: item.source ?? SOLVE_CHECKS_SOURCE }));
  const bytes = [...report.diagnostics, ...report.slot_findings].reduce((total, item) => total + utf8ByteLength(JSON.stringify(item)) + 1, 0);
  const notShown = {
    solve: typeof report.diagnostics_not_shown === "number" ? report.diagnostics_not_shown : 0,
    slots: typeof report.slot_findings_not_shown === "number" ? report.slot_findings_not_shown : 0
  };
  const count = (value: unknown) => (typeof value === "number" ? value : 0);
  const notShownBlockingByGroup = { solve: count(report.diagnostics_not_shown_blocking), slots: count(report.slot_findings_not_shown_blocking) };
  const notShownBlocking = notShownBlockingByGroup.solve + notShownBlockingByGroup.slots;
  const outcome: SolveChecksOutcome = report.checked
    ? { kind: "checked" }
    : { kind: "refused", refusal: report.refusal ?? "the solve could not read the model" };
  return { outcome, solve, slots, notShown, notShownBlocking, notShownBlockingByGroup, bytes };
}

/** A run whose checks started and could not complete (the check itself failed):
 * read as the checks unavailable, with the failure's text. */
export function modelChecksNotCompleted(model: PreviewModel, error: unknown): ModelCheckRun {
  return {
    model,
    solve: { kind: "unavailable", reason: error instanceof Error ? error.message : String(error), started: true },
    findings: [],
    notShown: { solve: 0, slots: 0, library: 0 },
    notShownBlocking: 0,
    notShownBlockingByGroup: { solve: 0, slots: 0, library: 0 }
  };
}

/** The model entity a finding's affected reference names, as the session selects
 * it: an element, a support, a component or a load case, and also a material or
 * a section record, which the model tree lists and selects (DEL-07-04 REQ-014). */
export function resolveModelCheckEntity(model: PreviewModel, ref: string): EntityRef | null {
  const entity = resolveEntitySelection(model, ref);
  if (entity) return entity;
  if ((model.materials ?? []).some((item) => item.id === ref)) return { type: "material", id: ref };
  if ((model.sections ?? []).some((item) => item.id === ref)) return { type: "section", id: ref };
  return null;
}

function entityFor(model: PreviewModel, diagnostic: Diagnostic): EntityRef | null {
  for (const ref of diagnostic.affected_refs ?? []) {
    const entity = resolveModelCheckEntity(model, ref);
    if (entity) return entity;
  }
  return null;
}

type LibraryCollection = {
  listed: Diagnostic[];
  notShown: number;
  notShownBlocking: number;
  notCompleted?: string;
};

/** The library-reference findings within `remaining` bytes of the report's
 * bound, in the store's order: once one does not fit, it and every later one are
 * counted, not listed. A collection that fails lists nothing and says why; the
 * engine's findings stand. */
function collectLibraryFindings(libraryReferenceDiagnostics: () => readonly Diagnostic[], remaining: number): LibraryCollection {
  const collection: LibraryCollection = { listed: [], notShown: 0, notShownBlocking: 0 };
  let collected: readonly Diagnostic[] = [];
  try { collected = libraryReferenceDiagnostics(); }
  catch (error) { collection.notCompleted = error instanceof Error ? error.message : String(error); }
  for (const diagnostic of collected) {
    const length = utf8ByteLength(JSON.stringify(diagnostic)) + 1;
    if (collection.notShown > 0 || length > remaining) {
      collection.notShown += 1;
      if (diagnostic.severity === "blocking" || diagnostic.severity === "error") collection.notShownBlocking += 1;
      continue;
    }
    remaining -= length;
    collection.listed.push(diagnostic);
  }
  return collection;
}

function groupFindings(model: PreviewModel, group: ModelCheckGroupId, diagnostics: readonly Diagnostic[]): ModelCheckFinding[] {
  return diagnostics.map((diagnostic, index): ModelCheckFinding => ({
    key: `${group}:${index}:${diagnostic.id ?? diagnostic.code}`,
    group,
    diagnostic,
    entity: entityFor(model, diagnostic)
  }));
}

/** Runs every check on `model` and lists the findings by group, in each check's
 * own order, within the report's bound: the library-reference findings take
 * what the engine's report leaves of it, and are read only when the engine's
 * checks were admitted. */
export async function runModelChecks(
  model: PreviewModel,
  libraryReferenceDiagnostics: () => readonly Diagnostic[] = () => [],
  options: ModelChecksOptions = {}
): Promise<ModelCheckRun> {
  const engine = await engineModelChecks(model, options);
  const library: LibraryCollection = engine.outcome.kind !== "unavailable"
    ? collectLibraryFindings(libraryReferenceDiagnostics, MODEL_CHECKS_MAX_RESPONSE_BYTES - engine.bytes)
    : { listed: [], notShown: 0, notShownBlocking: 0 };
  const findings = [
    ...groupFindings(model, "solve", engine.solve),
    ...groupFindings(model, "slots", engine.slots),
    ...groupFindings(model, "library", library.listed)
  ];
  return {
    model,
    solve: engine.outcome,
    findings,
    notShown: { solve: engine.notShown.solve, slots: engine.notShown.slots, library: library.notShown },
    notShownBlocking: engine.notShownBlocking + library.notShownBlocking,
    notShownBlockingByGroup: { solve: engine.notShownBlockingByGroup.solve, slots: engine.notShownBlockingByGroup.slots, library: library.notShownBlocking },
    engineBytes: engine.bytes,
    ...(library.notCompleted === undefined ? {} : { libraryNotCompleted: library.notCompleted })
  };
}

/** `run` with its library-reference group read again (the store published a
 * change for the model, after the run): the engine's outcome, findings and
 * counts stand as they are, the library group is collected anew within what the
 * engine's findings leave of the report's bound, and showing it does not move
 * focus. A run whose engine checks were not admitted reads no library findings,
 * as `runModelChecks` reads none, and is returned unchanged. */
export function withLibraryRefFindings(run: ModelCheckRun, libraryReferenceDiagnostics: () => readonly Diagnostic[]): ModelCheckRun {
  if (run.solve.kind === "unavailable") return run;
  const library = collectLibraryFindings(libraryReferenceDiagnostics, MODEL_CHECKS_MAX_RESPONSE_BYTES - (run.engineBytes ?? 0));
  const { libraryNotCompleted: _earlier, ...standing } = run;
  return {
    ...standing,
    findings: [...run.findings.filter((finding) => finding.group !== "library"), ...groupFindings(run.model, "library", library.listed)],
    notShown: { ...run.notShown, library: library.notShown },
    notShownBlocking: run.notShownBlockingByGroup.solve + run.notShownBlockingByGroup.slots + library.notShownBlocking,
    notShownBlockingByGroup: { ...run.notShownBlockingByGroup, library: library.notShownBlocking },
    focusSummary: false,
    ...(library.notCompleted === undefined ? {} : { libraryNotCompleted: library.notCompleted })
  };
}
