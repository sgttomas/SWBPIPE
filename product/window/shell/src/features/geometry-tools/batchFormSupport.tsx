import { useEffect, useRef, useState } from "react";
import { useHandOver, NOT_QUEUED_SEE_REVIEW } from "../workspace/handOvers";
import type { EntityRef, PreviewModel } from "../../types";
import type { OperationBatch } from "../../services/operationBatchService";

export type BatchFormProps = {
  model: PreviewModel;
  selection: EntityRef;
  onQueueBatch: (batch: OperationBatch) => void | Promise<unknown>;
  busy?: boolean;
  requestEpoch?: number;
};
export function text(value: string, label: string): string {
  if (!value.trim()) throw new Error(`${label} is required.`);
  return value.trim();
}
export function number(value: string, label: string): number {
  if (!value.trim() || !Number.isFinite(Number(value))) throw new Error(`${label} requires a finite number.`);
  return Number(value);
}
export function issue(check: () => unknown): string {
  try { check(); return ""; } catch (error) { return error instanceof Error ? error.message : String(error); }
}
let nextBatch = 0;
export function batchId(kind: string): string {
  return `batch:${kind}:${Date.now()}:${++nextBatch}`;
}
/** No model publication. Every model/selection/busy/draft transition invalidates async preparation, including ABA. */
export function useBatchQueue(props: BatchFormProps, draft: unknown) {
  const [preparing, setPreparing] = useState(false);
  const [feedback, setFeedback] = useState("");
  const latest = useRef({ props, draft, epoch: 0 });
  const previous = latest.current;
  const changed = previous.props.model !== props.model || previous.props.selection.id !== props.selection.id ||
    previous.props.selection.type !== props.selection.type || previous.props.busy !== props.busy || previous.props.requestEpoch !== props.requestEpoch || previous.draft !== draft;
  latest.current = { props, draft, epoch: previous.epoch + (changed ? 1 : 0) };
  const live = useRef(false);
  const pending = useRef(false);
  const handOver = useHandOver();
  useEffect(() => {
    live.current = true;
    return () => { live.current = false; latest.current.epoch++; };
  }, []);
  function cancel(message = "") {
    latest.current.epoch++;
    setFeedback(message);
  }
  async function queue(build: () => Promise<OperationBatch> | OperationBatch) {
    if (props.busy || pending.current) return;
    const epoch = latest.current.epoch;
    pending.current = true;
    setPreparing(true);
    setFeedback("");
    // Rule 2 (`useHandOver`): from the press until the batch is in the review queue, or refused.
    return handOver(async (attempt) => {
      try {
        const batch = await build();
        const why = attempt.stands();
        if (why) { attempt.notQueued(why); return; }
        if (epoch !== latest.current.epoch || latest.current.props.busy) {
          setFeedback("Preparation cancelled because the model, selection or draft changed. Review and queue again.");
          return;
        }
        // The sink's result is read: a refusal is never said as queued (its reason is beside the review queue).
        const registered = await attempt.within(() => latest.current.props.onQueueBatch(batch));
        if (registered === false) { attempt.notQueued(NOT_QUEUED_SEE_REVIEW, setFeedback); return; }
        setFeedback("Batch queued for validation and review. No model changes applied.");
      } catch (error) {
        // A preparation the person cancelled says nothing more; any other failure is said, in the form or, once
        // the form is closed, beside the review queue.
        if (!attempt.shown() || epoch === latest.current.epoch) attempt.notQueued(error instanceof Error ? error.message : String(error), setFeedback);
      } finally {
        pending.current = false;
        if (live.current) setPreparing(false);
      }
    });
  }
  return { queue, cancel, feedback, preparing: preparing || Boolean(props.busy) };
}
