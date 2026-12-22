import type { Change } from "../entry/types.js";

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
export function previewOperationKinds(batch: readonly Change[]): string[] {
  const kinds: string[] = [];
  for (const operation of batch) {
    const kind = operation.operation;
    if (operationRequiresPreview(kind) && !kinds.includes(kind)) kinds.push(kind);
  }
  return kinds;
}
/** True when any submitted operation requires preview. */
export function batchRequiresPreview(batch: readonly Change[]): boolean {
  return previewOperationKinds(batch).length > 0;
}

export type CheckedChange = {
  operation: string;
  target: string;
  records: readonly {
    before?: {record: import("@swbpipe/tables").TableRow} | null;
    after?: {record: import("@swbpipe/tables").TableRow} | null;
  }[];
};

export type Preview = {
  argumentsText: string;
  basisRevision: number;
  changes: readonly CheckedChange[];
};

/** IF-22 rejects invalid edits. Only an unapplied reply on this revision is a preview. */
export function previewSatisfied(entry: Preview | undefined, argumentsText: string, revision: number) {
  return entry !== undefined && entry.argumentsText === argumentsText && entry.basisRevision === revision;
}
