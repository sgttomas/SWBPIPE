import { Fragment, useLayoutEffect, useRef, useState } from "react";
import { useOptionalEditLineTitles } from "../workspace/WorkspaceSessionContext";
import type { ApplyOutcome } from "../workspace/applyOutcome";
import { notApplied } from "../workspace/applyOutcome";
import { ApplyOutcomeRegion, shownOutcome, type ShownOutcome } from "../workspace/ApplyOutcomeRegion";
import { applyOutcomeSaid } from "../workspace/outcomeWords";
import type { OperationBatch, OperationBatchOutcome } from "../../services/operationBatchService";
import type { ModelHashEvidence, OperationOutcomeDiagnostic, PreviewModel } from "../../types";

export type QueuedBatch = {
  /** Immutable original agent attribution and assumptions, outside native intents. */
  agentContext?: import("../../services/embeddedAgentSession").AgentContext;
  /** Immutable display-only claimed attribution of an offline import. */
  importContext?: import("../../services/operationAuthorship").ImportContext;
  key: string;
  batch: OperationBatch;
  basisModel: PreviewModel;
  basisHash: ModelHashEvidence;
  basisRevision: number;
  /** Desktop-side only (never on the batch wire): set centrally when any
   * submitted operation requires preview (`operationRequiresPreview`). Such a
   * batch is applied only after a clean validation-only preview on the same basis. */
  requiresPreview?: boolean;
  /** Set when the session retired this registration because the model changed
   * after it was prepared (run sheet S2): a notice whose only action is Dismiss. */
  retired?: string;
  /** Set when the host's own precondition refused the last Apply (the batch stays queued and Apply stays offered);
   * cleared when the entry is next run to an outcome. */
  lastApplyRefusal?: { kind: "precondition"; reason: string };
};
/** The operation kinds applied only after a clean preview of their exact batch on
 * the current model: a reconnect (W-10, DEL-16-06 Design `pipe-reconnect.md` §3),
 * whose pipe takes a new chord, and a bend insertion (O6, DEL-07-02 Design
 * `run-sheet-entry.md` §3.5), which moves the corner to tangent points the user
 * did not type. */
const PREVIEW_OPERATION_KINDS: ReadonlySet<string> = new Set(["reconnect_pipe_run", "insert_bend_at_corner"]);
/** The one preview predicate, used by the batch gate and the single-intent apply path. */
export function operationRequiresPreview(changeKind: unknown): boolean {
  return typeof changeKind === "string" && PREVIEW_OPERATION_KINDS.has(changeKind);
}
/** The preview-gated operation kinds a batch contains, in first-seen order. */
export function previewOperationKinds(batch: OperationBatch): string[] {
  const kinds: string[] = [];
  for (const operation of Array.isArray(batch?.operations) ? batch.operations : []) {
    const kind = operation?.change?.change_kind;
    if (operationRequiresPreview(kind) && !kinds.includes(kind)) kinds.push(kind);
  }
  return kinds;
}
/** True when any submitted operation requires preview. */
export function batchRequiresPreview(batch: OperationBatch): boolean {
  return previewOperationKinds(batch).length > 0;
}
const blocking = (items: readonly OperationOutcomeDiagnostic[] | undefined) => (items ?? []).some((item) => item.severity === "blocking");
/** The one preview gate, checked by the Apply button and the apply path alike. */
export function previewSatisfied(entry: QueuedBatch, outcome: OperationBatchOutcome | undefined, revision: number): boolean {
  // Derived from the batch's operations; the flag can only add the requirement.
  if (!entry.requiresPreview && !batchRequiresPreview(entry.batch)) return true;
  return Boolean(outcome)
    && outcome!.mode === "validate_only"
    && outcome!.batch_id === entry.batch.batch_id
    && outcome!.validation.batch_validation_status === "passed"
    && !blocking(outcome!.diagnostics)
    && !outcome!.operation_outcomes.some((step) => blocking(step.diagnostics))
    && outcome!.initial_model_hash?.value === entry.basisHash.value
    && entry.basisRevision === revision;
}
/** Why Apply waits, naming the batch's preview-gated operation kinds. */
export function PREVIEW_REQUIRED_REASON(batch: OperationBatch): string {
  const kinds = previewOperationKinds(batch);
  const named = (kinds.length ? kinds : ["an operation that requires preview"]).join(" and ");
  return `This batch contains ${named}. Validate it on the current model first; Apply is enabled only after a preview with no blocking finding.`;
}
export type BatchReceipt = { batch: OperationBatch; outcome: OperationBatchOutcome; agentContext?: import("../../services/embeddedAgentSession").AgentContext; importContext?: import("../../services/operationAuthorship").ImportContext };
type Props = {
  batches: QueuedBatch[];
  outcomes: Record<string, OperationBatchOutcome>;
  receipts: BatchReceipt[];
  revision: number;
  busy: boolean;
  message: string | null;
  onClear: () => void;
  onValidate: (entry: QueuedBatch) => void;
  /** The session's Apply entire batch: its outcome comes back here and is said on the entry (DEL-07-11 REQ-002). */
  onApply: (entry: QueuedBatch) => Promise<ApplyOutcome>;
  /** Dismiss a retired notice. */
  onDismiss?: (entry: QueuedBatch) => void;
  /** Select an affected ref through the existing selection. */
  onSelectRef?: (ref: string) => void;
};

export function BatchReviewPanel({ batches, outcomes, receipts, revision, busy, message, onClear, onValidate, onApply, onDismiss, onSelectRef }: Props) {
  // DEL-07-07, round one's B5: the edit's own native sentence behind the line's short form, from the session.
  const lineTitle = useOptionalEditLineTitles()?.batch ?? null;
  const retiredCount = batches.filter((entry) => entry.retired).length;
  // The silent Apply: the outcome of an entry's Apply entire batch, said on that entry (by its key). An entry that
  // applied leaves; its receipt and the model are the statement (Agent 0's 5). A retired entry's own notice is the
  // statement, and a cleared one is gone (Agent 0's second ruling, 2): nothing is added for either.
  const [entryOutcomes, setEntryOutcomes] = useState<Readonly<Record<string, ShownOutcome>>>({});
  // An applied batch's warnings stay above its receipt, by its batch id, until dismissed or another entry's Apply entire
  // batch (Agent 0's item 5).
  // Round three, R3: the outcome is kept with its own receipt, the one its press added (at the index the receipts list
  // had at the press; the session runs one apply at a time), never with a later receipt sharing its batch id.
  const [receiptOutcome, setReceiptOutcome] = useState<Readonly<{ batchId: string; index: number; shown: ShownOutcome }> | null>(null);
  const panel = useRef<HTMLElement>(null);
  const controls = useRef(new Map<string, HTMLButtonElement>());
  // An entry whose outcome has no region: focus goes to its Apply once it can take it, its Dismiss when it was retired,
  // or the panel when it is gone; never the body.
  const placing = useRef<string | null>(null);
  useLayoutEffect(() => {
    const key = placing.current;
    if (key === null) return;
    const active = document.activeElement;
    const ours = active === null || active === document.body || active === panel.current;
    const entry = batches.find((candidate) => candidate.key === key);
    const target = entry ? controls.current.get(key) ?? null : null;
    if (target && !target.disabled) {
      placing.current = null;
      if (ours) target.focus();
      return;
    }
    if (ours && active !== panel.current) panel.current?.focus();
    if (!target) placing.current = null;
  });
  async function applyEntry(entry: QueuedBatch) {
    setEntryOutcomes(({ [entry.key]: _earlier, ...rest }) => rest);
    setReceiptOutcome(null);
    const receiptAt = receipts.length;
    let outcome: ApplyOutcome;
    try { outcome = await onApply(entry); } catch (error) { outcome = { kind: "failed", failure: String(error) }; }
    // Kept above the receipt where the engine's warnings or info findings rode on it (Agent 0's item 5; round one, B2).
    if (outcome.kind === "applied" && (outcome.warnings.length > 0 || (outcome.info?.length ?? 0) > 0)) {
      const warned = applyOutcomeSaid(outcome, { at: "batch" });
      if (warned) { setReceiptOutcome({ batchId: entry.batch.batch_id, index: receiptAt, shown: shownOutcome(warned, false) }); return; }
    }
    const said = outcome.kind === "applied" ? null : applyOutcomeSaid(outcome, { at: "batch" });
    if (said) setEntryOutcomes((current) => ({ ...current, [entry.key]: shownOutcome(said, notApplied(outcome)) }));
    else placing.current = entry.key;
  }
  return (
    <section className="panel" id="batch-review" tabIndex={-1} aria-label="Batch review" ref={panel}>
      <h3>Batch review</h3>
      <p data-testid="batch-review-summary">{batches.length - retiredCount} queued batches; {receipts.length} batches applied this session.{retiredCount ? ` ${retiredCount} withdrawn on a model change.` : ""}</p>
      <p>Validate to preview all steps on temporary state. Apply commits the entire batch once or leaves the model unchanged. Batch drafts and receipts shown here belong to this session.</p>
      <button
        type="button"
        data-testid="clear-pending-batches"
        onClick={onClear}
        disabled={batches.length === 0 && !busy}
        title={batches.length === 0 && !busy ? "No pending batches or requests to clear." : undefined}
      >
        Clear pending changes and batches
      </button>
      {message ? <p role="status" data-testid="batch-review-message"
        title={lineTitle ? `${message} ${lineTitle}` : undefined} aria-description={lineTitle ?? undefined}>{message}</p> : null}
      {batches.map((entry) => {
        if (entry.retired) {
          return (
            <article key={entry.key} data-testid={`batch-${entry.key}`} data-retired="true">
              <h4>{entry.batch.batch_id}</h4>
              <p role="note" data-testid={`retired-batch-${entry.key}`}>{entry.retired}</p>
              <button type="button" data-testid={`dismiss-batch-${entry.key}`} onClick={() => onDismiss?.(entry)} disabled={!onDismiss}
                ref={(element) => { if (element) controls.current.set(entry.key, element); }}>Dismiss</button>
            </article>
          );
        }
        const outcome = outcomes[entry.key];
        const stale = entry.basisRevision !== revision;
        const reason = stale ? "The model changed. Prepare a new batch from the current model." : busy ? "Wait for the current request to finish." : undefined;
        const gated = !previewSatisfied(entry, outcome, revision);
        const previewReason = PREVIEW_REQUIRED_REASON(entry.batch);
        const applyReason = reason ?? (gated ? previewReason : undefined);
        return (
          <article key={entry.key} data-testid={`batch-${entry.key}`}>
            <h4>{entry.batch.batch_id}</h4>
            <AgentProposalContext context={entry.agentContext} />
            <ImportedProposalContext context={entry.importContext} />
            <p>{entry.batch.operations.length} proposed changes. {stale ? reason : "Bound to the model used to prepare this batch."}</p>
            <button type="button" data-testid={`validate-batch-${entry.key}`} disabled={stale || busy} title={reason} onClick={() => onValidate(entry)}>Validate batch</button>
            <button type="button" data-testid={`apply-batch-${entry.key}`} disabled={stale || busy || gated} title={applyReason} onClick={() => { void applyEntry(entry); }}
              ref={(element) => { if (element) controls.current.set(entry.key, element); }}>Apply entire batch</button>
            {gated && !stale ? <p data-testid={`preview-required-${entry.key}`}>{previewReason}</p> : null}
            {entry.lastApplyRefusal ? <p data-testid={`apply-refused-${entry.key}`}>Last apply refused: {entry.lastApplyRefusal.reason}</p> : null}
            {entryOutcomes[entry.key] ? (
              <ApplyOutcomeRegion shown={entryOutcomes[entry.key]} testId={`batch-apply-outcome-${entry.key}`} label={`Outcome of Apply entire batch for ${entry.batch.batch_id}`}
                control={() => controls.current.get(entry.key) ?? null} fallback={() => panel.current}
                onClose={() => setEntryOutcomes(({ [entry.key]: _closed, ...rest }) => rest)} />
            ) : null}
            <details><summary>Submitted changes and source metadata</summary><pre>{JSON.stringify(entry.batch, null, 2)}</pre></details>
            {outcome ? <BatchOutcome outcome={outcome} onSelectRef={onSelectRef} /> : null}
          </article>
        );
      })}
      {receipts.map((receipt, index) => (
        <Fragment key={`${index}:${receipt.batch.batch_id}`}>
        {receiptOutcome?.batchId === receipt.batch.batch_id && index === receiptOutcome.index ? (
          <ApplyOutcomeRegion shown={receiptOutcome.shown} testId="batch-receipt-outcome" label={`Outcome of Apply entire batch for ${receipt.batch.batch_id}`}
            control={() => null} fallback={() => panel.current} onClose={() => setReceiptOutcome(null)} />
        ) : null}
        <details data-testid="batch-receipt">
          <summary>Applied batch: {receipt.batch.batch_id}</summary>
          <AgentProposalContext context={receipt.agentContext} />
          <ImportedProposalContext context={receipt.importContext} />
          <BatchOutcome outcome={receipt.outcome} onSelectRef={onSelectRef} />
          <pre>{JSON.stringify({ submitted: receipt.batch, outcome: receipt.outcome }, null, 2)}</pre>
        </details>
        </Fragment>
      ))}
    </section>
  );
}

function AgentProposalContext({context}:{context:QueuedBatch["agentContext"]}) {
  if(!context)return null;
  return <section aria-label="Agent proposal context">
    <p>Proposed by agent at model revision {context.basis.modelRevision}. Review its rationale and assumptions before Apply.</p>
    {context.assumptions.length===0?<p>No assumptions declared.</p>:<ul>{context.assumptions.map((value,index)=>{
      const assumption=value;
      return <li key={`${index}:${assumption.assumptionId}`}><strong>{assumption.assumptionId}</strong>: {assumption.statement} <span>Operations: {assumption.affectedOperationIds.join(", ")}</span></li>;
    })}</ul>}
    <details><summary>Original agent reference</summary><p>{context.threadId} · {context.turnId} · {context.callId}</p><p>{context.requestRef}</p></details>
  </section>;
}

function ImportedProposalContext({context}:{context:QueuedBatch["importContext"]}) {
  if(!context)return null;
  return <section aria-label="Imported proposal context">
    <p>Imported; attribution unverified. Every operation is recorded as agent-proposed.</p>
    <details><summary>Attribution the file claims (display only)</summary><ul>{context.claimed.map((claim,index)=>
      <li key={`${index}:${claim.operationId}`}>{claim.operationId}: {JSON.stringify(claim.authorType)} · {JSON.stringify(claim.source)}</li>)}</ul></details>
  </section>;
}

function Diagnostic({ item, onSelectRef }: { item: OperationOutcomeDiagnostic; onSelectRef?: (ref: string) => void }) {
  return <div data-testid={`batch-diagnostic-${item.code}`}>
    <p><code>{item.code}</code> ({item.severity}): {item.message} {item.remediation}</p>
    {item.affected_refs?.length ? <p>Affected: {item.affected_refs.map((ref, index) => <Fragment key={`${index}:${ref}`}>
      {index > 0 ? ", " : null}
      {onSelectRef ? <button type="button" className="link-button" onClick={() => onSelectRef(ref)}>{ref}</button> : <code>{ref}</code>}
    </Fragment>)}</p> : null}
  </div>;
}

function BatchOutcome({ outcome, onSelectRef }: { outcome: OperationBatchOutcome; onSelectRef?: (ref: string) => void }) {
  return (
    <div>
      <p>{outcome.validation.application_status === "applied_to_session_model"
        ? "Applied as one batch. One session checkpoint was created."
        : outcome.simulation_disposition === "rolled_back_no_model_published"
          // B4 (Agent 0): the model was not changed, always; temporary changes were rolled back only where a step ran
          // on temporary state (a batch refused as a whole, or at its first step, made none).
          ? outcome.operation_outcomes.some((step) => step.simulation_status === "validated_on_temporary_state")
            ? "Blocked. Temporary changes were rolled back. The model was not changed."
            : "Blocked. The model was not changed."
          : "Preview only. Temporary state was discarded; no change was applied or accepted."}</p>
      {outcome.diagnostics.map((item, index) => <Diagnostic key={`${index}:${item.code}`} item={item} onSelectRef={onSelectRef} />)}
      {outcome.operation_outcomes.map((step) => (
        <div key={step.index}>
          <h5>Temporary step {step.index + 1}: {step.target_ref}</h5>
          {step.diff_preview.map((diff, index) => <p key={index}>{diff.field_path}: {diff.before} → {diff.after}</p>)}
          {step.diagnostics.map((item, index) => <Diagnostic key={`${index}:${item.code}`} item={item} onSelectRef={onSelectRef} />)}
        </div>
      ))}
    </div>
  );
}
