// The one rule for queueing a stored record again after a reopen (DEL-07-11 REQ-002, AC-002, REQ-006;
// DEL-16-03): the author is read from the record (`requeueRetainedRecord`), and a record that
// writes a support's hanger selection is refused whatever its labels say. Requeue after a reopen
// applies it, and the unsaved-changes guard reads the same rule, and its own words for a refusal
// (the reason and the remedy), to say which queued changes the reopen will refuse and what to do.
import { requeueRetainedRecord, type RequeueResult } from "../../services/operationAuthorship";
import { SUPPORT_HANGER_WRITE_REFUSED_TEXT, writesSupportHangerSelection } from "../hanger-selection/hangerSelection";

export function requeueStoredRecord(intent: unknown, index: number): RequeueResult {
  const result = requeueRetainedRecord(intent, index);
  if ("refused" in result) return result;
  // Read by the batch's structure, after requeue's own refusals.
  if (writesSupportHangerSelection(result.batch)) return { refused: SUPPORT_HANGER_WRITE_REFUSED_TEXT };
  return result;
}

/** The reopen's refusal of a stored record, in the rule's own words (its reason and remedy), or
 * null when the reopen will queue it again. */
export function requeueRefusal(record: unknown): string | null {
  const result = requeueStoredRecord(record, 0);
  return "refused" in result ? result.refused : null;
}

/** Whether a queued change, once saved and reopened, can be queued again from its stored record. */
export function queuesAgainAfterReopen(record: unknown): boolean {
  return requeueRefusal(record) === null;
}

/** A record's content as text with sorted keys, so that two records are the same record exactly when
 * their texts are equal (a copy, a record moved into a batch, a record read back from the store). */
export function recordContentKey(value: unknown): string {
  if (value === undefined) return "null";
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(recordContentKey).join(",")}]`;
  const record = value as Record<string, unknown>;
  return `{${Object.keys(record).filter((key) => record[key] !== undefined).sort().map((key) => `${JSON.stringify(key)}:${recordContentKey(record[key])}`).join(",")}}`;
}
