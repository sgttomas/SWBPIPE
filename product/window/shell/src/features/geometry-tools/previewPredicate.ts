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
