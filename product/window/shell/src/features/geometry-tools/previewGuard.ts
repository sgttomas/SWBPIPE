import type {Session} from "../../session.js";
import type {Change} from "../entry/types.js";
import {batchRequiresPreview, previewSatisfied, type CheckedChange, type Preview} from "./previewPredicate.js";

function expands(session: Session, name: string) {
  const effect = session.offered.get(name)?.operation;
  return effect && "action" in effect && effect.action === "expand";
}

export function needsPreview(session: Session, batch: readonly Change[]) {
  return batchRequiresPreview(batch) || batch.some(change => expands(session,change?.operation));
}

function complete(change: CheckedChange) {
  const edit = change.expansion;
  if (!edit || !Array.isArray(edit.operations) || !edit.operations.length || !Array.isArray(edit.selection)) return false;
  const ids = new Set<string>();
  for (const op of edit.operations) {
    if (!op?.id || !op.operation || !op.target || ids.has(op.id)) return false;
    ids.add(op.id);
  }
  return edit.selection.every(item => {
    switch(item?.kind) {
      case "record": return !!item.record;
      case "match": return item.record && item.field && item.value != null;
      case "shared_number": return typeof item.number === "string" && Array.isArray(item.nodes) && item.nodes.length > 1;
      case "omitted": return item.record && item.retained && item.omitted_values && item.retained_values;
      default: return false;
    }
  });
}

export async function checkPreview(session: Session, revision: number, argumentsText: string): Promise<Preview> {
  const response = await session.send("check_changes", argumentsText, {model:revision}) as {
    model: number; step?: number; changes: CheckedChange[];
  };
  if (response.model !== revision || response.step !== undefined || session.snapshot().view?.revision !== revision) {
    throw Error("The model changed. Preview again.");
  }
  const {changes} = JSON.parse(argumentsText) as {changes: (Change & {id:string})[]};
  if (!changes.length || response.changes.length !== changes.length || changes.some((intent,index) => {
    const change = response.changes[index];
    return !change || (expands(session,intent.operation) && (change.id !== intent.id || !complete(change))) ||
      change.operation !== intent.operation || change.target !== intent.arguments.target ||
      !Array.isArray(change.records) || !change.records.length;
  })) throw Error("The preview did not identify the requested changes.");
  return {argumentsText, windowKey:session.windowKey, basisRevision:revision, changes:response.changes};
}

export async function commit(session: Session, revision: number, argumentsText: string, preview?: Preview) {
  const {changes} = JSON.parse(argumentsText) as {changes: (Change & {id:string})[]};
  if (!changes.length) throw Error("Enter a change.");
  if (session.snapshot().view?.revision !== revision) throw Error("The model changed. Review the current values.");
  if (needsPreview(session,changes) && (preview?.windowKey !== session.windowKey || !previewSatisfied(preview, argumentsText, revision))) {
    throw Error("Preview these exact changes on the current revision first.");
  }
  return session.send("apply_changes", argumentsText, {model:revision});
}
