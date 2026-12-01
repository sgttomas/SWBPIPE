import { useEffect, useRef, useState } from "react";
import type { EditorOperationIntent, EntityRef, PreviewModel } from "../../types";
import type { OperationBatch } from "../../services/operationBatchService";
export type WorkflowProps = {
  model: PreviewModel;
  selection: EntityRef;
  /** `importContext` is passed only by offline intake: the file's claimed attribution, for display. */
  onQueueBatch: (batch: OperationBatch, options?: { importContext?: import("../../services/operationAuthorship").ImportContext }) => void | Promise<unknown>;
  busy?: boolean;
  requestEpoch?: number;
};
export function draftIntent(input: Pick<EditorOperationIntent, "operation_kind" | "target" | "change" | "rationale">): EditorOperationIntent {
  return {
    ...input,
    operation_id: `operation:${crypto.randomUUID()}`,
    operation_status: "proposed",
    author_type: "user",
    validation: {
      schema_validation: "not_run", constraint_validation: "not_run", unit_validation: "not_run",
      diff_preview_status: "not_generated", application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only", direct_model_mutation_allowed: false,
      requires_user_acceptance: true, mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true, software_makes_compliance_claim: false,
      software_makes_certification_claim: false, software_makes_sealing_claim: false,
      software_makes_approval_claim: false, software_makes_authentication_claim: false
    }
  };
}
// Every asynchronous preparation is invalidated by inputs, model, selection or external busy changes.
/** Why a prepared result was not used: what it was prepared from changed, or its form was closed, meanwhile. */
export const PREPARATION_SUPERSEDED = "the model, the selection or the form's entries changed, or the form was closed, while it was prepared; prepare it again.";

export function usePreparation(props: WorkflowProps, inputs: unknown) {
  const basis = [props.model, props.selection.id, props.selection.type, props.busy, props.requestEpoch, inputs];
  const current = useRef(basis);
  const epoch = useRef(0);
  const revision = useRef(0);
  const inFlight = useRef(false);
  if (basis.some((value, index) => value !== current.current[index])) {
    epoch.current += 1;
    revision.current += 1;
    current.current = basis;
  }
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => () => { epoch.current += 1; }, []);
  return {
    pending, error, setError, revision: revision.current,
    /** Prepares, then consumes the result while the model, selection and inputs are those it was prepared
     * from and the form is shown. A result or failure that no longer applies is passed to `dropped` (a form
     * that queues says it, `useHandOver`'s notQueued), never discarded unsaid by a form that gave one. */
    async run<T>(prepare: () => Promise<T>, consume: (result: T) => void | Promise<void>, dropped?: (reason: string) => void) {
      if (props.busy || inFlight.current) return;
      inFlight.current = true;
      const token = ++epoch.current;
      setPending(true); setError("");
      try {
        const result = await prepare();
        if (epoch.current === token) await consume(result);
        else dropped?.(PREPARATION_SUPERSEDED);
      } catch (cause) {
        const message = cause instanceof Error ? cause.message : String(cause);
        if (epoch.current === token) setError(message);
        else dropped?.(message);
      } finally { inFlight.current = false; setPending(false); }
    }
  };
}
