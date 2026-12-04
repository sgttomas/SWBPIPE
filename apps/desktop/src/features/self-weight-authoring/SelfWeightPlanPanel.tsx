import { useMemo, useState } from "react";
import { useHandOver, NOT_QUEUED_SEE_REVIEW } from "../workspace/handOvers";
import type { OperationBatch } from "../../services/operationBatchService";
import { computeModelHash } from "../../services/hashService";
import { generateSelfWeightPlan, SELF_WEIGHT_SCOPES, type SelfWeightOperationPlan } from "../../services/selfWeightPlanService";
import { draftIntent, usePreparation, type WorkflowProps } from "../offline-proposal-intake/workflowSupport";
import { VirtualMultiTargetPicker } from "../workspace/VirtualTargetPicker";
import { makeRichIntent } from "../rich-authoring/formSupport";
import { isExactPressureContract } from "../pressure-authoring/pressureContract";

/** `exactRoute`: the plan is for an exact-route document, where a case the plan creates also states its empty
 * pressure-region list, in the same batch (one Apply, one Undo), as New case does (cleanup C1). */
export function selfWeightPlanBatch(plan: SelfWeightOperationPlan, sourceHash: string, exactRoute = false): OperationBatch {
  if (plan.source_model_hash !== sourceHash || !(SELF_WEIGHT_SCOPES as readonly string[]).includes(plan.scope_label) || !plan.changes.length)
    throw new Error("The self-weight plan does not match the current model or supported scope. Generate it again.");
  return {
    batch_id: `batch:self-weight:${crypto.randomUUID()}`,
    source_model_hash: sourceHash,
    operations: plan.changes.flatMap(change => {
      const { operation_kind: operationKind, change_kind: changeKind } = change;
      const creation = operationKind === "create" &&
        (changeKind === "create_load_case" || changeKind === "create_primitive_load");
      const refresh = operationKind === "modify" && changeKind === "update_load" &&
        change.field_path === "generated_self_weight" && change.unit === "none" && change.dimension === "dimensionless";
      if (change.object_type !== "Load" || (!creation && !refresh))
        throw new Error("The generator returned an unsupported operation. No batch was queued.");
      const operation = draftIntent({
        operation_kind: operationKind,
        target: { object_type: change.object_type, ref: change.target_ref },
        change: {
          change_id: `change:${crypto.randomUUID()}`, change_kind: changeKind,
          field_label: change.field_label, field_path: change.field_path,
          before: change.before, after: change.after, unit: change.unit,
          dimension: change.dimension, source_note: change.source_note
        },
        rationale: refresh ? "User-requested reconciliation of existing generated self-weight; preserve the reviewed manual overrides." : "User-requested self-weight plan for the selected pipes, with any mapped component's own weight."
      });
      return exactRoute && changeKind === "create_load_case" ? [operation, regionListIntent(change.target_ref)] : [operation];
    })
  };
}
/** The new case's explicit empty pressure-region list on an exact-route document. */
const regionListIntent = (caseRef: string) =>
  makeRichIntent({ object_type: "Load", ref: caseRef }, "update_load", "pressure_regions", "not_present", [], "Pressure regions");
type PlanChange = SelfWeightOperationPlan["changes"][number];
/** The changes the preview lists and counts: the plan's, with each new case's region list where the batch carries it,
 * so that the preview lists what is queued (PR 703 round two). */
export function selfWeightProposedChanges(plan: SelfWeightOperationPlan, exactRoute: boolean): PlanChange[] {
  return plan.changes.flatMap((change): PlanChange[] => {
    if (!exactRoute || change.change_kind !== "create_load_case") return [change];
    const regions = regionListIntent(change.target_ref);
    return [change, {
      operation_kind: regions.operation_kind, object_type: "Load", target_ref: change.target_ref,
      change_kind: regions.change.change_kind, field_label: regions.change.field_label, field_path: regions.change.field_path,
      before: regions.change.before, after: regions.change.after, unit: regions.change.unit, dimension: regions.change.dimension,
      source_note: regions.change.source_note
    }];
  });
}
export function SelfWeightPlanPanel(props: WorkflowProps & { selectedPipeRefs?: readonly string[] }) {
  const [input, setInput] = useState({ mode: "create" as "create" | "refresh", preserveModified: false,
    caseId: "", label: "", value: "", unit: "", axis: "", provenance: "", pipes: [] as string[] });
  const [review, setReview] = useState<{
    plan: SelfWeightOperationPlan; model: WorkflowProps["model"]; inputs: typeof input;
    selectionId: string; selectionType: string; requestEpoch?: number; revision: number;
  } | null>(null);
  const state = usePreparation(props, input);
  const pipeOptions = useMemo(() => props.model.pipe_segments.map((pipe) => ({
    value: pipe.id,
    label: pipe.label || pipe.id,
    keywords: [pipe.from, pipe.to]
  })), [props.model.pipe_segments]);
  const disabledReason = props.busy ? "Wait for the current operation to finish before changing this draft."
    : state.pending ? "Preparing the self-weight plan or its review batch. Wait for it to finish." : undefined;
  const current = review && review.revision === state.revision && review.model === props.model && review.inputs === input &&
    review.selectionId === props.selection.id && review.selectionType === props.selection.type &&
    review.requestEpoch === props.requestEpoch && !props.busy;
  const proposed = review ? selfWeightProposedChanges(review.plan, isExactPressureContract(props.model)) : [];
  async function generate() {
    setReview(null);
    await state.run(async () => {
      if (input.mode === "create" && (![input.caseId, input.label, input.value, input.unit, input.axis, input.provenance].every(v => v.trim()) || !input.pipes.length))
        throw new Error("Enter the case ID, label, gravity value, unit, direction, provenance and at least one pipe.");
      if (input.mode === "refresh" && !input.caseId.trim()) throw new Error("Choose the existing load case to refresh.");
      if (input.mode === "create" && !Number.isFinite(Number(input.value))) throw new Error("Gravity requires a finite explicit number.");
      const hash = await computeModelHash(props.model);
      if (!hash) throw new Error("Model hash is unavailable.");
      const result = await generateSelfWeightPlan(props.model, input.mode === "refresh" ? {
        mode: "refresh", case_id: input.caseId, source_model_hash: hash.value,
        manual_overrides: input.preserveModified ? "preserve" : "block"
      } : {
        case_id: input.caseId, label: input.label, pipe_refs: input.pipes,
        gravity: { value: Number(input.value), unit: input.unit, axis: input.axis },
        provenance: input.provenance, source_model_hash: hash.value
      }, { act: true });
      if (result.status !== "ready" || !result.plan)
        throw new Error(result.diagnostics.map(d => `${d.code}: ${d.message} ${d.remediation}`).join("\n") || "The generator did not return a plan.");
      if (result.source_model_hash !== hash.value || result.plan.source_model_hash !== hash.value)
        throw new Error("The generated plan has a different source model hash.");
      return result.plan;
    }, plan => setReview({ plan, model: props.model, inputs: input,
      selectionId: props.selection.id, selectionType: props.selection.type, requestEpoch: props.requestEpoch, revision: state.revision }));
  }
  const handOver = useHandOver();
  async function queue() {
    if (!current || !review) return;
    // Rule 2 (`useHandOver`): from the press until the plan's batch is in the review queue, or refused.
    return handOver((attempt) => state.run(async () => {
      const hash = await computeModelHash(props.model);
      if (!hash) throw new Error("Model hash is unavailable.");
      return selfWeightPlanBatch(review.plan, hash.value, isExactPressureContract(props.model));
    }, async batch => {
      // The sink's result is read, within this hand-over: a refusal is never said as queued.
      const registered = await attempt.within(() => props.onQueueBatch(batch));
      if (registered === false) attempt.notQueued(`the self-weight plan: ${NOT_QUEUED_SEE_REVIEW}`, state.setError);
      else setReview(null);
    }, (reason) => attempt.notQueued(`the self-weight plan: ${reason}`, state.setError)));
  }
  return <section id="self-weight-plan" tabIndex={-1} aria-label="Self-weight planning">
    <h3>Plan self-weight loads</h3>
    {disabledReason && <p id="self-weight-plan-disabled-reason" role="status">{disabledReason}</p>}
    <p>Uses each selected pipe's own mass. A selected member mapped by a valve, flange, reducer, rigid or specialty component in mechanics geometry only carries that component's weight instead, at the component's node with the moment r × F (r: its centre of gravity in global X/Y/Z from the node). Supports and equipment are excluded. Missing mass inputs are reported; none are assumed.</p>
    <fieldset disabled={props.busy || state.pending} aria-describedby={disabledReason ? "self-weight-plan-disabled-reason" : undefined} title={disabledReason}><legend>Load case and gravity</legend>
      <label>Self-weight action<select value={input.mode} onChange={event => setInput({ ...input, mode: event.target.value as "create" | "refresh", caseId: "", preserveModified: false })}>
        <option value="create">Create a self-weight case</option><option value="refresh">Refresh an existing case</option>
      </select></label>
      {input.mode === "refresh" ? <>
        <label>Existing self-weight case<select value={input.caseId} onChange={event => setInput({ ...input, caseId: event.target.value })}>
          <option value="">Choose a case</option>{props.model.load_cases.map(loadCase => <option key={loadCase.id} value={loadCase.id}>{loadCase.label || loadCase.id}</option>)}
        </select></label>
        <label><input type="checkbox" checked={input.preserveModified} onChange={event => setInput({ ...input, preserveModified: event.target.checked })} />Keep modified generated loads as manual overrides</label>
        <p>Refresh uses each generated load's recorded gravity and selected pipe. Modified loads block the plan unless you explicitly keep their current values as manual loads. Manual overrides will not update with later mass changes.</p>
      </> : <>
      {([['caseId', 'Self-weight case ID'], ['label', 'Self-weight case label'], ['value', 'Gravity value'], ['unit', 'Gravity unit'], ['provenance', 'Self-weight provenance']] as const).map(([key, label]) =>
        <label key={key}>{label}<input value={input[key]} onChange={event => setInput({ ...input, [key]: event.target.value })} /></label>)}
      <label>Gravity direction<select value={input.axis} onChange={event => setInput({ ...input, axis: event.target.value })}>
        <option value="">Choose an axis</option>{["global_x", "global_y", "global_z"].map(axis => <option key={axis} value={axis}>{axis.replace("global_", "Global ").toUpperCase()}</option>)}
      </select></label>
      <p>Enter a signed acceleration and a compatible acceleration unit, such as m/s^2.</p>
      <fieldset><legend>Pipes to include</legend><VirtualMultiTargetPicker
        label="Self-weight pipes"
        onChange={(pipes) => setInput({ ...input, pipes: [...pipes] })}
        options={pipeOptions}
        testId="self-weight-pipes"
        values={input.pipes}
      />
      <button
        disabled={!props.selectedPipeRefs?.length}
        title={props.selectedPipeRefs?.length ? "Freeze the current selected pipes into this self-weight draft." : "Select one or more pipes first."}
        onClick={() => setInput({ ...input, pipes: [...(props.selectedPipeRefs ?? [])] })}
        type="button"
      >Use selected pipes</button>
      <p>{input.pipes.length > 0
        ? `Frozen selected-pipe snapshot: ${input.pipes.join(", ")}`
        : "Select one or more pipes, then freeze them into this draft."}</p>
      </fieldset>
      </>}
      <button type="button" onClick={() => void generate()}>{input.mode === "refresh" ? "Generate self-weight refresh plan" : "Generate self-weight plan"}</button>
    </fieldset>
    {state.error && <p role="alert">{state.error}</p>}
    {current && review && <div>
      <p>{review.plan.scope_label === SELF_WEIGHT_SCOPES[1]
        ? `${proposed.length} proposed changes for ${review.plan.source_evidence.length} generated loads. A component's weight replaces its mapped member's distributed self-weight; each evidence record names the component and the omitted member.`
        : `${proposed.length} proposed changes for ${review.plan.source_evidence.length} selected pipes.`}</p>
      {review.plan.warnings?.length ? <ul aria-label="Self-weight warnings" data-testid="self-weight-plan-warnings">
        {review.plan.warnings.map((warning) => <li key={warning.id}>{warning.code}: {warning.message}</li>)}
      </ul> : null}
      <p>Review the source evidence, then queue the complete plan as one batch.</p>
      <pre aria-label="Self-weight source evidence">{JSON.stringify(review.plan.source_evidence, null, 2)}</pre>
      <details><summary>Proposed changes and model basis</summary><p>{review.plan.source_model_hash}</p>
        <pre>{JSON.stringify(proposed, null, 2)}</pre></details>
      <button type="button" disabled={state.pending} aria-describedby={disabledReason ? "self-weight-plan-disabled-reason" : undefined} title={disabledReason} onClick={() => void queue()}>Queue complete self-weight plan</button>
    </div>}
    {review && !current && <p role="status">This plan is stale. Generate it again against the current model and inputs.</p>}
  </section>;
}
