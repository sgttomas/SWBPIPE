import type {Session} from "../../session.js";
import type {Change} from "../entry/types.js";
import {batchRequiresPreview, operationRequiresPreview, previewSatisfied, type CheckedChange, type Preview} from "./previewPredicate.js";

export function needsPreview(batch: readonly Change[]) {
  if (batch.length === 1) return operationRequiresPreview(batch[0].operation);
  return batchRequiresPreview(batch);
}

export async function checkPreview(session: Session, revision: number, argumentsText: string): Promise<Preview> {
  const response = await session.send("check_changes", argumentsText, {model:revision}) as {
    model: number; step?: number; changes: CheckedChange[];
  };
  if (response.model !== revision || response.step !== undefined || session.snapshot().view?.revision !== revision) {
    throw Error("The model changed. Preview again.");
  }
  const {changes} = JSON.parse(argumentsText) as {changes: Change[]};
  if (!changes.length || response.changes.length !== changes.length || changes.some((intent,index) => {
    const change = response.changes[index];
    return change.operation !== intent.operation || change.target !== intent.arguments.target ||
      !Array.isArray(change.records) || !change.records.length;
  })) throw Error("The preview did not identify the requested changes.");
  return {argumentsText, basisRevision:revision, changes:response.changes};
}

export async function commit(session: Session, revision: number, argumentsText: string, preview?: Preview) {
  const {changes} = JSON.parse(argumentsText) as {changes: Change[]};
  if (!changes.length) throw Error("Enter a change.");
  if (session.snapshot().view?.revision !== revision) throw Error("The model changed. Review the current values.");
  if (batchRequiresPreview(changes) && !previewSatisfied(preview, argumentsText, revision)) {
    throw Error("Preview these exact changes on the current revision first.");
  }
  return session.send("apply_changes", argumentsText, {model:revision});
}
