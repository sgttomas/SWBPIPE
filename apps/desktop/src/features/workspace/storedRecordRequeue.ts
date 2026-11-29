// The one rule for queueing a stored record again after a reopen (DEL-07-11 REQ-002, AC-002;
// DEL-16-03): the author is read from the record (`requeueRetainedRecord`), and a record that
// writes a support's hanger selection is refused whatever its labels say. Requeue after a reopen
// applies it, and the unsaved-changes guard reads it to say which queued changes a save keeps as
// records to queue again and which only as records whose values must be entered again.
import { requeueRetainedRecord, type RequeueResult } from "../../services/operationAuthorship";
import { SUPPORT_HANGER_WRITE_REFUSED_TEXT, writesSupportHangerSelection } from "../hanger-selection/hangerSelection";

export function requeueStoredRecord(intent: unknown, index: number): RequeueResult {
  const result = requeueRetainedRecord(intent, index);
  if ("refused" in result) return result;
  // Read by the batch's structure, after requeue's own refusals.
  if (writesSupportHangerSelection(result.batch)) return { refused: SUPPORT_HANGER_WRITE_REFUSED_TEXT };
  return result;
}

/** Whether a queued change, once saved and reopened, can be queued again from its stored record. */
export function queuesAgainAfterReopen(record: unknown): boolean {
  return !("refused" in requeueStoredRecord(record, 0));
}
