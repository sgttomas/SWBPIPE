import { useLayoutEffect, useRef, useState } from "react";
import { CheckCheck, Layers, PlayCircle, Redo2, SearchCheck, Undo2 } from "lucide-react";
import type { ApplyOutcome } from "../workspace/applyOutcome";
import { notApplied } from "../workspace/applyOutcome";
import { ApplyOutcomeRegion, shownOutcome, type ShownOutcome } from "../workspace/ApplyOutcomeRegion";
import { applyOutcomeSaid } from "../workspace/outcomeWords";
import type { OperationEngineStatus } from "../../services/operationService";
import { useOptionalEditLineTitles } from "../workspace/WorkspaceSessionContext";
import type { AppliedOperationReceipt, EditorOperationIntent, OperationOutcome } from "../../types";

export function OperationApplyPanel({
  queuedIntents,
  outcomes,
  appliedOperations,
  undoCount,
  redoCount,
  busy,
  message,
  engineStatus,
  onValidate,
  onApply,
  onReviewAllAsBatch,
  movingToBatch = false,
  onUndo,
  onRedo
}: {
  queuedIntents: EditorOperationIntent[];
  outcomes: Record<string, OperationOutcome>;
  appliedOperations: AppliedOperationReceipt[];
  undoCount: number;
  redoCount: number;
  busy: boolean;
  message: string | null;
  engineStatus: OperationEngineStatus;
  onValidate: (intent: EditorOperationIntent) => void;
  /** The session's Apply: its outcome comes back here and is said on the row that was pressed (DEL-07-11 REQ-002). */
  onApply: (intent: EditorOperationIntent) => Promise<ApplyOutcome>;
  /** G9: moves the person's queued changes into batch review as one batch. */
  onReviewAllAsBatch?: () => void;
  /** A move to batch review is running: its control is inert until it ends (repair c). */
  movingToBatch?: boolean;
  onUndo: () => void;
  onRedo: () => void;
}) {
  // DEL-07-07, round one's B5: the edit's own native sentence behind the line's short form, from the session.
  const lineTitle = useOptionalEditLineTitles()?.operation ?? null;
  // The silent Apply: the outcome of a row's Apply, said on that row (by the row's key). A row that applied leaves the
  // queue; the ledger entry and the model are the statement (Agent 0's 5), and focus goes to this panel.
  const [rowOutcomes, setRowOutcomes] = useState<Readonly<Record<string, ShownOutcome>>>({});
  // An applied change's warnings stay on its ledger entry, by the receipt the session recorded, until dismissed or
  // another row's Apply (Agent 0's item 5).
  const [ledgerOutcome, setLedgerOutcome] = useState<Readonly<{ receipt: string; shown: ShownOutcome }> | null>(null);
  const panel = useRef<HTMLElement>(null);
  const applyButtons = useRef(new Map<string, HTMLButtonElement>());
  const focusAfterLeave = useRef<string | null>(null);
  // The queue as last rendered: whether a row has really left is read from it, never assumed from an outcome (B4).
  const latestQueued = useRef(queuedIntents);
  latestQueued.current = queuedIntents;
  useLayoutEffect(() => {
    const key = focusAfterLeave.current;
    if (key === null || queuedIntents.some((intent) => intentKey(intent) === key)) return;
    focusAfterLeave.current = null;
    const active = document.activeElement;
    if (active === null || active === document.body) panel.current?.focus();
  });
  async function applyRow(intent: EditorOperationIntent) {
    const key = intentKey(intent);
    // The field by the label its intent carries (the row shows the path; Agent 0's second ruling, 6).
    const label = intent.change.field_label || intent.change.field_path;
    setRowOutcomes(({ [key]: _earlier, ...rest }) => rest);
    setLedgerOutcome(null);
    let outcome: ApplyOutcome;
    try { outcome = await onApply(intent); } catch (error) { outcome = { kind: "failed", failure: String(error) }; }
    const said = applyOutcomeSaid(outcome, { at: "change", label });
    // A Clear empties the queue: a row that has left adds nothing (as for a cleared batch), and focus goes to the panel.
    // A row still listed says it on the row (round one, B4); focus goes to the panel once it leaves.
    if (outcome.kind === "overtaken" && outcome.by === "cleared") {
      focusAfterLeave.current = key;
      if (!latestQueued.current.some((queued) => intentKey(queued) === key)) return;
    }
    if (!notApplied(outcome) && outcome.kind === "applied") {
      // Kept on its ledger entry where the engine's warnings or info findings rode on it (Agent 0's item 5; round one,
      // B2: a row applied from the queue is a place, and its info findings are behind Details as elsewhere).
      if (said && (outcome.warnings.length > 0 || (outcome.info?.length ?? 0) > 0) && outcome.receipt) {
        setLedgerOutcome({ receipt: outcome.receipt, shown: shownOutcome(said, false) });
        return;
      }
      focusAfterLeave.current = key;
      return;
    }
    if (said) setRowOutcomes((current) => ({ ...current, [key]: shownOutcome(said, notApplied(outcome)) }));
  }
  return (
    <section className="panel operation-apply-panel" aria-label="Apply structured operations" data-testid="operation-apply-panel" ref={panel} tabIndex={-1}>
      <div className="panel-title">
        <CheckCheck size={16} aria-hidden="true" />
        Apply Operations
      </div>
      <p className="muted" data-testid="operation-apply-summary">
        {queuedIntents.length} queued; {appliedOperations.length} applied this session. Applying validates through the
        structured-operation seam and replaces the session model document; saving the project stores it locally.
      </p>
      <div className="operation-status-chips" aria-label="Operation status">
        <span data-testid="operation-engine-chip">Engine {engineStatus.state}</span>
        <span data-testid="operation-unit-policy-chip">
          {operationApplyUnitPolicySummary(queuedIntents, outcomes, appliedOperations)}
        </span>
      </div>
      <div className="operation-history-actions" aria-label="Session edit history">
        <button
          data-testid="undo-session-model-edit"
          disabled={busy || undoCount === 0}
          onClick={onUndo}
          title="Undo last local session model edit"
          type="button"
        >
          <Undo2 size={14} aria-hidden="true" />
          Undo
        </button>
        <button
          data-testid="redo-session-model-edit"
          disabled={busy || redoCount === 0}
          onClick={onRedo}
          title="Redo last undone local session model edit"
          type="button"
        >
          <Redo2 size={14} aria-hidden="true" />
          Redo
        </button>
        <span className="operation-history-chip" data-testid="session-history-chip">
          {undoCount} undo / {redoCount} redo
        </span>
      </div>
      {message ? (
        <p className="muted" data-testid="operation-apply-message"
          title={lineTitle ? `${message} ${lineTitle}` : undefined} aria-description={lineTitle ?? undefined}>
          {message}
        </p>
      ) : null}
      {queuedIntents.length === 0 ? (
        <p className="muted" data-testid="operation-apply-empty">
          Queue a review intent from the property inspector or viewport to validate and apply it here.
        </p>
      ) : (
        <>
        {onReviewAllAsBatch && batchableCount(queuedIntents) >= 2 ? (
          <div className="operation-batch-all" data-testid="operation-review-all-as-batch">
            <button
              aria-describedby="operation-review-all-as-batch-help"
              data-testid="review-all-as-batch"
              disabled={busy || movingToBatch}
              onClick={onReviewAllAsBatch}
              type="button"
            >
              <Layers size={14} aria-hidden="true" />
              Review all {batchableCount(queuedIntents)} queued changes as one batch
            </button>
            <small className="muted" id="operation-review-all-as-batch-help">
              The changes move to batch review in the order they were queued. Apply entire batch validates and
              applies them all or none, as one undo step; Validate batch checks them first without applying. A
              change whose before-value depends on another queued change is refused by name, never adjusted.
            </small>
          </div>
        ) : null}
        <div className="operation-record-list" data-testid="operation-apply-queue">
          {queuedIntents.map((intent) => {
            const key = intentKey(intent);
            const outcome = outcomes[key] ?? null;
            return (
              <article className="operation-record" data-testid={`operation-apply-row-${key}`} key={key}>
                <strong>{intent.operation_id}</strong>
                <small>
                  {intent.target.object_type} {intent.target.ref}; {intent.change.field_path}:{" "}
                  {intent.change.before} to {intent.change.after}
                </small>
                <div className="operation-apply-actions">
                  <button
                    data-testid={`validate-intent-${key}`}
                    disabled={busy}
                    onClick={() => onValidate(intent)}
                    title="Validate without applying"
                    type="button"
                  >
                    <SearchCheck size={14} aria-hidden="true" />
                    Validate
                  </button>
                  <button
                    data-testid={`apply-intent-${key}`}
                    disabled={busy}
                    ref={(element) => { if (element) applyButtons.current.set(key, element); else applyButtons.current.delete(key); }}
                    onClick={() => { void applyRow(intent); }}
                    title="Validate and apply to the session model"
                    type="button"
                  >
                    <PlayCircle size={14} aria-hidden="true" />
                    Apply
                  </button>
                </div>
                {rowOutcomes[key] ? (
                  <ApplyOutcomeRegion shown={rowOutcomes[key]} testId={`operation-apply-outcome-${key}`} label={`Outcome of Apply for ${intent.operation_id}`}
                    control={() => applyButtons.current.get(key) ?? null} fallback={() => panel.current}
                    onClose={() => setRowOutcomes(({ [key]: _closed, ...rest }) => rest)} />
                ) : null}
                {outcome ? <OutcomeSummary outcome={outcome} testKey={key} /> : null}
              </article>
            );
          })}
        </div>
        </>
      )}
      {appliedOperations.length > 0 ? (
        <div className="operation-record-list" data-testid="operation-applied-ledger">
          <div className="panel-subtitle">Applied this session</div>
          {appliedOperations.map((receipt) => (
            <article className="operation-record" data-testid={`applied-operation-${receipt.receipt_id}`} key={receipt.receipt_id}>
              <strong>{receipt.operation_id}</strong>
              <small>
                {receipt.target_object_type} {receipt.target_ref}; {receipt.field_path}: {receipt.before} to{" "}
                {receipt.after}
              </small>
              <small data-testid={`applied-operation-route-${receipt.receipt_id}`}>
                Applied through {receipt.application_route}. Acceptance basis {receipt.acceptance.acceptance_basis};
                persistence {receipt.acceptance.persistence_status}; professional approval{" "}
                {receipt.acceptance.acceptance_is_professional_approval ? "recorded" : "not recorded"}.
              </small>
              <small>model_hash={shortHash(receipt.applied_model_hash)}</small>
              {ledgerOutcome?.receipt === receipt.receipt_id ? (
                <ApplyOutcomeRegion shown={ledgerOutcome.shown} testId={`applied-operation-outcome-${receipt.receipt_id}`} label={`Outcome of Apply for ${receipt.operation_id}`}
                  control={() => null} fallback={() => panel.current} onClose={() => setLedgerOutcome(null)} />
              ) : null}
            </article>
          ))}
        </div>
      ) : null}
      <small className="report-note">
        Applying a structured operation records a user-initiated local-session acceptance only. Results of earlier
        solves are cleared because they no longer describe the edited model.
      </small>
    </section>
  );
}

function OutcomeSummary({ outcome, testKey }: { outcome: OperationOutcome; testKey: string }) {
  return (
    <div className="operation-outcome" data-testid={`operation-outcome-${testKey}`}>
      <small data-testid={`operation-outcome-status-${testKey}`}>
        {outcome.mode} outcome: {outcome.validation.application_status}. Schema {outcome.validation.schema_validation};
        units {outcome.validation.unit_validation}; prior state {outcome.validation.before_state_validation}. Route{" "}
        {outcome.application_route}.
      </small>
      {outcome.diff_preview.map((row) => (
        <small data-testid={`operation-outcome-diff-${testKey}`} key={`${row.field_path}-${row.after}`}>
          diff: {row.entity_ref} {row.field_path} {row.before} to {row.after} [{row.unit}]
        </small>
      ))}
      {outcome.diagnostics.map((diagnostic) => (
        <small data-testid={`operation-outcome-diagnostic-${diagnostic.code}`} key={diagnostic.id}>
          {diagnostic.severity}: {diagnostic.code} — {diagnostic.message}
        </small>
      ))}
    </div>
  );
}

function operationApplyUnitPolicySummary(
  queuedIntents: EditorOperationIntent[],
  outcomes: Record<string, OperationOutcome>,
  appliedOperations: AppliedOperationReceipt[]
) {
  const queuedUnitBearing = queuedIntents.filter((intent) => intent.change.unit !== "none").length;
  const queuedDimensionless = queuedIntents.length - queuedUnitBearing;
  const unitValidationStatuses = Array.from(
    new Set(
      Object.values(outcomes)
        .map((outcome) => outcome.validation.unit_validation)
        .filter((status) => status.trim().length > 0)
    )
  ).sort();
  return `${queuedUnitBearing} unit-bearing queued, ${queuedDimensionless} dimensionless queued; ${
    unitValidationStatuses.length > 0 ? unitValidationStatuses.join(", ") : "no unit validations yet"
  }; ${appliedOperations.length} applied receipts.`;
}

export function intentKey(intent: EditorOperationIntent): string {
  return intent.queue_id ?? intent.operation_id;
}

function shortHash(value: string): string {
  return value.length > 24 ? `${value.slice(0, 24)}…` : value;
}

/** The queued changes the person authored; another author's stay single (G9). */
function batchableCount(intents: EditorOperationIntent[]): number {
  return intents.filter((intent) => intent.author_type === "user").length;
}
