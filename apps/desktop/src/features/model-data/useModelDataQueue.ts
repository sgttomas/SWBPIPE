// Queues a model-data intent after the asynchronous canonicalization of its
// before-value, and only while the model and pending changes it was prepared
// against are still current (the same discipline as rich authoring's queue).
import { useEffect, useRef, useState } from "react";
import type { EditorOperationIntent, PreviewModel } from "../../types";
import { canonicalJsonString } from "../../services/hashService";
import { useHandOver } from "../workspace/handOvers";
import type { Canonicalize } from "./modelDataIntents";

export type ModelDataQueueProps = {
  model: PreviewModel;
  queuedIntents?: EditorOperationIntent[];
  onQueueIntent: (intent: EditorOperationIntent) => void;
  operationBusy?: boolean;
};

export function useModelDataQueue(props: ModelDataQueueProps, canonicalize: Canonicalize = canonicalJsonString) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const latest = useRef(props);
  latest.current = props;
  const live = useRef(false);
  const handOver = useHandOver();
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  async function queue(build: (canonicalize: Canonicalize) => Promise<EditorOperationIntent>): Promise<boolean> {
    if (busy || props.operationBusy) return false;
    const captured = props;
    setBusy(true);
    setError("");
    setNotice("");
    // Rule 2 (`useHandOver`): from the press until the change is queued or refused.
    return handOver(async (attempt) => {
      try {
        const intent = await build(canonicalize);
        const current = latest.current;
        const why = attempt.stands();
        if (why) { attempt.notQueued(why); return false; }
        if (current.model !== captured.model || current.queuedIntents !== captured.queuedIntents || current.operationBusy) {
          throw new Error("The model or pending changes changed. Review this draft and queue it again.");
        }
        if (current.queuedIntents?.some((queued) =>
          queued.target.object_type === intent.target.object_type && queued.target.ref === intent.target.ref &&
          queued.change.field_path === intent.change.field_path)) {
          throw new Error("Review or remove the pending change for this record before queuing another.");
        }
        attempt.within(() => current.onQueueIntent(intent));
        setNotice(`${intent.change.field_label} queued for validation and review.`);
        return true;
      } catch (caught) {
        attempt.notQueued(caught instanceof Error ? caught.message : String(caught), setError);
        return false;
      } finally {
        if (live.current) setBusy(false);
      }
    });
  }

  return { busy: busy || Boolean(props.operationBusy), error, notice, setError, queue };
}
