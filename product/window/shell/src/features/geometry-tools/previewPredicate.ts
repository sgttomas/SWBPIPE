import type { Change } from "../entry/types.js";

// Why: A reconnect changes the chord and a corner moves tangent points the person did not enter.
const PREVIEW_OPERATION_KINDS: ReadonlySet<string> = new Set(["reconnect_pipe_run", "insert_bend_at_corner"]);
/** The one preview predicate, used by the batch gate and the single-intent apply path. */
export function operationRequiresPreview(changeKind: unknown): boolean {
  return typeof changeKind === "string" && PREVIEW_OPERATION_KINDS.has(changeKind);
}
/** The preview-gated operation kinds a batch contains, in first-seen order. */
export function previewOperationKinds(batch: readonly Change[]): string[] {
  const kinds: string[] = [];
  for (const operation of batch) {
    const kind = operation?.operation;
    if (operationRequiresPreview(kind) && !kinds.includes(kind)) kinds.push(kind);
  }
  return kinds;
}
/** True when any submitted operation requires preview. */
export function batchRequiresPreview(batch: readonly Change[]): boolean {
  return previewOperationKinds(batch).length > 0;
}

type Datum = Parameters<typeof import("@swbpipe/tables").shown>[0];
export type Expansion = {
  operations: readonly {id:string; operation:string; target:string}[];
  selection: readonly (
    | {kind:"record"; record:string}
    | {kind:"match"; record:string; field:string; value:Datum}
    | {kind:"shared_number"; number:string; nodes:readonly string[]}
    | {kind:"omitted"; record:string; retained:string; omitted_values:Record<string,Datum>; retained_values:Record<string,Datum>}
  )[];
};

export type CheckedChange = {
  id?: string;
  expansion?: Expansion;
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
  windowKey: number;
  changes: readonly CheckedChange[];
};

/** IF-22 rejects invalid edits. Only an unapplied reply on this revision is a preview. */
export function previewSatisfied(entry: Preview | undefined, argumentsText: string, revision: number) {
  return entry !== undefined && entry.argumentsText === argumentsText && entry.basisRevision === revision;
}
