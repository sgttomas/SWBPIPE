// Run sheet S2 (DEL-07-02 Design `run-sheet-entry.md` §3.6): the sheet's
// transient state, held beside the workspace session so it follows every
// session checkpoint whichever surface is shown. It listens on the session's
// event channel: a staged transition is the pure `applySessionEvent` of the
// event and the current state, and its publish places that value (a ref and
// one setter). Statuses are derived on every model revision from the
// session's `activeModelIndex`; the sheet never builds an index of its own.
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ModelIndex } from "../../workspace/modelIndex";
import type { SessionEventChannel } from "../../workspace/sessionEvents";
import { entityKey } from "../../workspace/selectionState";
import type { MutableRefObject } from "react";
import { applySessionEvent, initialRunSheetState, reconcileRunSheet, runSheetWork, type OwnedRef, type RecordLookup, type RowReconciliation, type RunSheetCellEdit, type RunSheetState, type RunSheetWork } from "./runSheetLedger";

/** One map lookup in the index's `entities` per expected id. */
export function indexLookup(index: ModelIndex | null | undefined): RecordLookup {
  return (ref: OwnedRef) => index?.entities.get(entityKey({ type: ref.type, id: ref.id }))?.record;
}

export type RunSheetStore = Readonly<{
  state: RunSheetState;
  /** The latest published state, for handlers that run between renders. */
  current: () => RunSheetState;
  statuses: ReadonlyMap<string, RowReconciliation>;
  lookup: RecordLookup;
  /** A sheet edit: a pure update of the latest state, published at once. */
  update: (change: (state: RunSheetState) => RunSheetState) => void;
  /** The cell whose editor is open, with its text as typed (set by the sheet while it edits). */
  editing: MutableRefObject<RunSheetCellEdit | null>;
  /** Sets the open editor and tells subscribers (the toolbar's note of what is at stake). */
  setEditing: (next: RunSheetCellEdit | null) => void;
  subscribe: (listener: () => void) => () => void;
  /** The entered work no save keeps, read from the latest state and the open editor. */
  work: () => RunSheetWork;
}>;

export function useRunSheetStore(events: SessionEventChannel, modelIndex: ModelIndex | null | undefined, projectId: string | null): RunSheetStore {
  const [state, setState] = useState<RunSheetState>(() => initialRunSheetState(projectId));
  const latest = useRef(state);
  const editing = useRef<RunSheetCellEdit | null>(null);
  const listeners = useRef(new Set<() => void>());
  // The work at stake, recomputed only when the sheet's state or its open editor changes.
  const workMemo = useRef<{ state: RunSheetState; editing: RunSheetCellEdit | null; lookup: RecordLookup; work: RunSheetWork } | null>(null);
  const publish = (next: RunSheetState) => {
    latest.current = next;
    setState(next);
  };
  useLayoutEffect(() => events.listen((event) => {
    const next = applySessionEvent(latest.current, event);
    return next === latest.current ? undefined : () => publish(next);
  }), [events]);
  // The first model of the session (no history reset precedes it) names the
  // sheet's project; any later change of project arrives as a history reset.
  useLayoutEffect(() => {
    if (projectId !== null && latest.current.projectId === null) publish({ ...latest.current, projectId });
  }, [projectId]);
  const lookup = useMemo(() => indexLookup(modelIndex), [modelIndex]);
  const statuses = useMemo(() => reconcileRunSheet(state, lookup), [state, lookup]);
  return {
    editing,
    setEditing: (next) => {
      editing.current = next;
      for (const listener of [...listeners.current]) listener();
    },
    subscribe: (listener) => {
      listeners.current.add(listener);
      return () => { listeners.current.delete(listener); };
    },
    work: () => {
      const memo = workMemo.current;
      if (memo && memo.state === latest.current && memo.editing === editing.current && memo.lookup === lookup) return memo.work;
      const work = runSheetWork(latest.current, latest.current === state ? statuses : reconcileRunSheet(latest.current, lookup), editing.current);
      workMemo.current = { state: latest.current, editing: editing.current, lookup, work };
      return work;
    },
    state,
    current: () => latest.current,
    statuses,
    lookup,
    update: (change) => {
      const next = change(latest.current);
      if (next !== latest.current) publish(next);
    },
  };
}
