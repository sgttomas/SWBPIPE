// DEL-07-11 REQ-002 (the silent Apply, Agent 0's decisions): the outcome of a person's Apply, returned to the control
// that was pressed, as the editor commit's `EditorRefusal` and the Details tab's requeue refusal are. One typed value
// from each of the three apply handlers (`handleApplyIntent`, `handleApplyDraftReview`, `handleRunOperationBatch`) and
// from the viewport's Add (`handleAddDraftReview`); the place builds its region's words from it (`applyOutcomeSaid`,
// outcomeWords.ts) and nothing is said only on another page or tab.
import type { OperationOutcomeDiagnostic } from "../../types";

/** The two controls that clear pending changes (both run the session's `handleClearReviewQueue`), by their labels as
 * shown: Batch review's, and the operation ledger's. */
export const CLEAR_CONTROLS = {
  "changes-and-batches": "Clear pending changes and batches",
  operations: "Clear pending operations"
} as const;
export type ClearControl = keyof typeof CLEAR_CONTROLS;

/** One engine finding as the engine gave it (its words are shown word for word, never rewritten or searched). */
export type ApplyFinding = Readonly<{
  code: string;
  severity: string;
  message: string;
  remediation: string;
  affected_refs: readonly string[];
  /** For a batch: the step (from 1) the engine's step outcomes give this finding, where they name it; absent where its
   * step is not known (round one, should-fix 3). */
  step?: number;
}>;

/** A refused batch's step, as Batch review shows it: its number from 1 and the operation's own field label. */
export type RefusedStep = Readonly<{ number: number; label: string }>;

export type ApplyOutcome =
  /** The model holds the change. `warnings`: the engine's warnings that rode on it. `resultsCleared`: the session held
   * solve results before the apply, and they were cleared. `notice`: a failure after publication (the change stands).
   * `receipt`: the applied-operation receipt the session recorded, where the place keeps the warnings on it (the review
   * panel's ledger entry; Agent 0's item 5). `info`: the engine's info findings that rode on it, kept behind Details
   * after the warnings and never counted (Agent 0's word on round one's B2). */
  | Readonly<{ kind: "applied"; warnings: readonly ApplyFinding[]; info?: readonly ApplyFinding[]; resultsCleared: boolean; notice: string | null; receipt?: string | null }>
  /** The engine refused it; the model is unchanged. `findings`: everything the engine returned. `step`: for a batch, the
   * step the engine stopped at (null for a refusal of the batch as a whole). `ranStep`: for a batch, whether a step was
   * simulated on temporary state before the refusal. */
  | Readonly<{ kind: "refused"; findings: readonly ApplyFinding[]; step: RefusedStep | null; ranStep: boolean }>
  /** It failed to run (thrown, a hash not computed, a result that does not match what was sent); the model is unchanged. */
  | Readonly<{ kind: "failed"; failure: string }>
  /** Overtaken. `model`: the model changed while it was checked. For a batch (Agent 0's second ruling): `retired`, a
   * model publication retired its entry, whose own notice is the statement; `cleared`, Clear pending changes removed it;
   * `renamed`, Save as New's rename moved the project while it was applied, and the entry stays live. */
  | Readonly<{ kind: "overtaken"; by: "model" | "retired" | "renamed" }>
  /** Cleared by the control `control` while it ran (Agent 0's third ruling: the viewport names the control that ran). */
  | Readonly<{ kind: "overtaken"; by: "cleared"; control: ClearControl }>
  /** Another operation was running when it was pressed (a race: the controls are disabled while one runs). */
  | Readonly<{ kind: "busy" }>
  /** The window can no longer check or apply a change (INGRESS-RAW-BODY-REQUIRED): the ruled short form, which
   * says what to do itself; the band's notice carries the code. `sentence`: the edit's own native sentence, made as
   * PR 689's panel line makes it (`plainFailureText`, else `nativeFailureText`), which the region keeps behind Details
   * word for word (Agent 0's ruling on commit 17). */
  | Readonly<{ kind: "window"; failure: string; sentence: string }>
  /** R9: a preview-gated change sent from a queued row's Apply to batch review; `queued` false when batch review refused it. */
  | Readonly<{ kind: "routed"; changeKind: string; queued: boolean }>
  /** DEL-07-11 AC-002: the host's own precondition refused a batch (said on its entry, as today). */
  | Readonly<{ kind: "precondition"; reason: string }>;

export const finding = (item: OperationOutcomeDiagnostic): ApplyFinding => ({
  code: item.code,
  severity: item.severity,
  message: item.message,
  remediation: item.remediation,
  affected_refs: [...(item.affected_refs ?? [])]
});

/** Round one, should-fix 3, and its second reader's SF2: a batch's findings, each with the step whose own outcome names
 * it. They are matched by position: each step's own findings, in their order, take the first not yet taken top-level
 * finding equal to them (the same code, severity, message and affected references), so a finding repeated on three steps
 * keeps all three steps. A finding no step names keeps no step, and is shown without a prefix. */
export function findingsBySteps(diagnostics: readonly OperationOutcomeDiagnostic[] | undefined,
  steps: readonly { index: number; diagnostics?: readonly OperationOutcomeDiagnostic[] }[]): ApplyFinding[] {
  const same = (a: OperationOutcomeDiagnostic, b: ApplyFinding) => a.code === b.code && a.severity === b.severity && a.message === b.message &&
    (a.affected_refs ?? []).length === b.affected_refs.length && (a.affected_refs ?? []).every((ref, index) => ref === b.affected_refs[index]);
  const found: ApplyFinding[] = (diagnostics ?? []).map(finding);
  const taken = new Set<number>();
  for (const step of steps) {
    for (const own of step.diagnostics ?? []) {
      const at = found.findIndex((item, index) => !taken.has(index) && same(own, item));
      if (at >= 0) { taken.add(at); found[at] = { ...found[at], step: step.index + 1 }; }
    }
  }
  return found;
}

/** The findings that refused it: the blocking ones, or every finding where none is marked blocking. */
export function reasonsOf(findings: readonly ApplyFinding[]): readonly ApplyFinding[] {
  const blocking = findings.filter((item) => item.severity === "blocking");
  return blocking.length > 0 ? blocking : findings;
}

/** An outcome that did not apply: the draft is kept, and the region is an alert. */
export const notApplied = (outcome: ApplyOutcome) => outcome.kind !== "applied" && !(outcome.kind === "routed" && outcome.queued);
