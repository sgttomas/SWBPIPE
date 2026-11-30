// Model document 0.9.0 S3b: queue a condition-set operation after the operation
// engine has checked it (validate-only, with the current model hash), as the
// load-state editor does (`load-cases/loadStateAuthoring.tsx`). The engine's
// outcome is shown in place exactly as it reports it: blocking refusals by name
// (nothing is queued), the solve's staged findings as warnings and permitted
// carried refusals as info (S3a's classified judgement, §11), with the code,
// message and affected references. The person then applies the queued change
// with Review/Apply; nothing here writes the model.
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { computeModelHash, canonicalJsonString } from "../../services/hashService";
import { validateModelOperation } from "../../services/operationService";
import { useHandOver } from "../workspace/handOvers";
import type { EditorOperationIntent, OperationOutcomeDiagnostic, PreviewModel } from "../../types";
import type { Canonicalize } from "../model-data/modelDataIntents";

export type EngineCheckedQueueProps = {
  model: PreviewModel;
  queuedIntents?: EditorOperationIntent[];
  onQueueIntent: (intent: EditorOperationIntent) => void;
  operationBusy?: boolean;
  preparationEpoch?: number;
  getPreparationEpoch?: () => number;
};

export const isBlocking = (item: Pick<OperationOutcomeDiagnostic, "severity">) => item.severity === "blocking" || item.severity === "error";

/** `record` names the record the form edits (a pipe, a set, a case, a support, a combination): its outcome is dropped
 * when that record or the working model changes. */
export function useEngineCheckedQueue(props: EngineCheckedQueueProps, canonicalize: Canonicalize = canonicalJsonString, record?: string) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [diagnostics, setDiagnostics] = useState<OperationOutcomeDiagnostic[]>([]);
  const latest = useRef(props);
  latest.current = props;
  const live = useRef(false);
  const pending = useRef(false);
  const handOver = useHandOver();
  useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  const epoch = (current: EngineCheckedQueueProps) => current.getPreparationEpoch?.() ?? current.preparationEpoch ?? 0;

  function reset() { setError(""); setNotice(""); setDiagnostics([]); }
  // The outcome belongs to the model and the record it was pressed on: it is dropped when either changes, and a
  // reply arriving after a change is not shown (the change is still queued or refused as before).
  const shown = useRef(0);
  useEffect(() => { shown.current += 1; reset(); }, [props.model, record]);

  /** Build, check and queue. Returns true when the intent was queued. */
  async function submit(build: (canonicalize: Canonicalize) => Promise<EditorOperationIntent> | EditorOperationIntent): Promise<boolean> {
    if (pending.current || props.operationBusy) return false;
    const captured = props;
    const capturedEpoch = epoch(captured);
    const pressedOn = shown.current;
    const publish = (show: () => void) => { if (live.current && shown.current === pressedOn) show(); };
    pending.current = true;
    setBusy(true); reset();
    // Rule 2 (`useHandOver`): from the press until the checked change is queued, refused, fails or is
    // abandoned. A form hidden or closed while it is checked still queues it while its model and basis stand
    // (repair d). What it does not queue is said in the form while the form shows the model and record it was
    // pressed on (pull request 649), else beside the review queue (`notQueued` without the form): a refusal that
    // arrives after the person moved to another record is never left unsaid.
    return handOver(async (attempt) => {
      const onPressed = () => live.current && shown.current === pressedOn;
      const refuse = (reason: string) => attempt.notQueued(reason, onPressed() ? setError : undefined);
      try {
        const intent = await build(canonicalize);
        if (captured.queuedIntents?.some((queued) => queued.target.object_type === intent.target.object_type && queued.target.ref === intent.target.ref && queued.change.field_path === intent.change.field_path)) {
          throw new Error("Review or remove the pending change for this record before queuing another.");
        }
        const outcome = await validateModelOperation(captured.model, intent, await computeModelHash(captured.model));
        const current = latest.current;
        // Repair d: queued wherever the person is, while its model and basis stand (checked next, on live props
        // while the form is mounted); refused here only where the form cannot tell (`stands`).
        const why = attempt.stands();
        if (why) {
          attempt.notQueued(`${intent.change.field_label}: ${why}`);
          return false;
        }
        if (epoch(current) !== capturedEpoch || current.model !== captured.model || current.operationBusy || current.queuedIntents !== captured.queuedIntents) {
          throw new Error("The model or pending changes changed. Review this draft and queue it again.");
        }
        publish(() => setDiagnostics(outcome.diagnostics));
        if (outcome.diagnostics.some(isBlocking)) {
          if (onPressed()) setError(`${intent.change.field_label} was refused by the operation engine; nothing was queued.`);
          // Pull request 649's given case: the person moved to another record, so the form does not show the
          // findings; the refusal is said beside the review queue, with where to see them.
          else attempt.notQueued(`${intent.change.field_label} was refused by the operation engine. Its findings were not shown, because its form no longer showed that record; queue it again from that record to see them.`);
          return false;
        }
        attempt.within(() => current.onQueueIntent(intent));
        publish(() => setNotice(`${intent.change.field_label} checked by the operation engine and queued for Review/Apply.`));
        return true;
      } catch (caught) {
        refuse(caught instanceof Error ? caught.message : String(caught));
        return false;
      } finally {
        pending.current = false;
        if (live.current) setBusy(false);
      }
    });
  }

  return { busy: busy || Boolean(props.operationBusy), error, notice, diagnostics, submit, setError, reset };
}

/** The engine's outcome in place: each finding with the engine's own severity, code, message and references,
 * and under it the engine's remediation, verbatim, where the reply carries one (nothing where it does not). */
export function EngineFeedback({ error, notice, diagnostics, testId }: { error: string; notice: string; diagnostics: readonly OperationOutcomeDiagnostic[]; testId: string }) {
  return <>
    {error ? <p role="alert" data-testid={`${testId}-error`}>{error}</p> : null}
    {diagnostics.length > 0 ? (
      <ul aria-label="Operation engine findings" data-testid={`${testId}-diagnostics`}>
        {diagnostics.map((item, index) => (
          <li key={`${item.id}:${index}`} data-testid={`${testId}-diagnostic-${item.code}`} data-severity={item.severity}>
            <strong>{item.severity}: {item.code}</strong> — {item.message}
            {item.affected_refs?.length ? <> <span>(refers to {item.affected_refs.join(", ")})</span></> : null}
            {typeof item.remediation === "string" && item.remediation.trim() !== ""
              ? <div data-testid={`${testId}-remediation-${item.code}`}>{item.remediation}</div>
              : null}
          </li>
        ))}
      </ul>
    ) : null}
    {notice ? <p role="status" data-testid={`${testId}-notice`}>{notice}</p> : null}
  </>;
}

/** A queue action whose disabled reason is visible text a keyboard user reaches: the reason is shown under
 * the button and named by its aria-describedby, as well as its title. */
export function QueueButton({ testId, state, onClick, children }: { testId: string; state: { disabled: boolean; title?: string }; onClick: () => void; children: ReactNode }) {
  const reasonId = useId();
  return <>
    <button type="button" data-testid={testId} disabled={state.disabled} title={state.title} aria-describedby={state.title ? reasonId : undefined} onClick={onClick}>{children}</button>
    {state.title ? <p className="muted queue-disabled-reason" id={reasonId} data-testid={`${testId}-reason`}>{state.title}</p> : null}
  </>;
}
