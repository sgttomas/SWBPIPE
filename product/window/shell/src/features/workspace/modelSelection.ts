import { useCallback, useLayoutEffect, useReducer, useState } from "react";
import type { SelectionKey } from "@swbpipe/app";
import type { ViewProps } from "@swbpipe/view3d";
import type { Geometry, Session, Snapshot } from "../../session.js";
import { useSelectionSessionState } from "./selectionSessionState.js";
import { applySelection, emptySelection } from "./selectionState.js";

export type Location = NonNullable<ViewProps["locate"]>;
export type LocateResult = (location: Location | undefined, refreshOf?: Location, dismiss?: "earlier-only") => void;

export type EntityRef = Readonly<{
  type: "project" | "material" | "section" | "node" | "pipe" | "support" | "component" | "load" | "combination" | "diagnostic";
  id: string;
  item?: Readonly<{
    key: SelectionKey;
    document: string;
    revision: number;
    locate?: Location;
  }>;
}>;

function category(kind: string): EntityRef["type"] {
  switch (kind) {
    case "project": case "material": case "section": case "node": case "pipe":
    case "support": case "combination": case "diagnostic": return kind;
    default: return kind.endsWith("_load") ? "load" : "component";
  }
}

export function hasDrawingPlace(geometry: Geometry, key: SelectionKey): boolean {
  if (key.kind === "node") return geometry.points.some(p => p.id === key.id);
  const part = geometry.connections.find(p => p.id === key.id && p.kind === key.kind);
  if (!part) return false;
  if (["point_load", "occasional_load", "support"].includes(part.kind)) return !!part.nodes.node;
  return !!(part.nodes.from_node || part.nodes.to_node);
}

/** Each native session has its own selection. A successful open starts a new document even at the same state. */
export function useModelSelection(session: Session, snapshot: Snapshot) {
  const [drawingNavigation, navigate] = useReducer((step:number)=>step+1, 0);
  const {selection, setPrimarySelection, orderedSelectionRef, setOrderedSelection} = useSelectionSessionState();
  // Why: A read-only solve can refer to a record the open model has moved or deleted.
  const [past, inspect] = useState<{document: string; revision: number; request: Location}>();
  const document = session.windowKey + "/" + (snapshot.openedAt ?? 0);
  const view = snapshot.view;
  const item = selection?.item;
  const live = item?.document === document && view && (item.revision === view.revision || session.contains(item.key));
  const available = (source: Location["source"]) => !source || snapshot.runs.some(run => run.id === source.solve
    && run.revision === source.revision && run.outcome?.report.result_available);
  const active = live && (item.revision!==view.revision || available(item.locate?.source)) ? item : undefined;
  const liveRequest = active?.revision===view?.revision ? active?.locate : undefined;
  const earlier = past?.document === document && past.revision === view?.revision
    && (past.request.recorded || available(past.request.source)) ? past.request : undefined;
  const publish = useCallback((next: EntityRef | null) => {
    const before = orderedSelectionRef.current;
    const after = next ? applySelection(before, next) : emptySelection(before.preparationEpoch + 1);
    orderedSelectionRef.current = after;
    setOrderedSelection(after);
    setPrimarySelection(next);
  }, [orderedSelectionRef, setOrderedSelection, setPrimarySelection]);

  useLayoutEffect(() => {
    if (item && !active) publish(null);
    if (past && !earlier) inspect(undefined);
  }, [active, item, publish, past, earlier]);

  const choose = useCallback((key: SelectionKey, locate?: Location) => {
    const current = session.snapshot();
    if (!current.view || current.openedAt !== snapshot.openedAt) return;
    if (!locate?.refresh) navigate();
    inspect(undefined);
    const target = {key, document, revision: current.view.revision, locate};
    publish({type: category(key.kind), id: key.id, item: target});
  }, [document, publish, session, snapshot.openedAt]);

  const pick = useCallback((key: SelectionKey) => choose(key), [choose]);
  const select = useCallback((key: SelectionKey) => {
    const view = session.snapshot().view;
    choose(key, view && hasDrawingPlace(view.geometry, key) ? {key} : undefined);
  }, [choose, session]);
  const request: Location | undefined = earlier ?? liveRequest;
  const locate = useCallback<LocateResult>((location, refreshOf, dismiss) => {
    // Why: Changing units can refresh an open label but must never reopen a dismissed reading.
    if (refreshOf && refreshOf !== request) return;
    const current = session.snapshot();
    if (!current.view || current.openedAt !== snapshot.openedAt) return;
    const recorded = location?.recorded;
    if (recorded && (recorded.windowKey !== session.windowKey || recorded.openedAt !== current.openedAt
        || recorded.projectRevision !== current.view.revision || recorded.view.current !== false
        || recorded.view.solve !== location.source?.solve || recorded.view.revision !== location.source.revision
        || recorded.view.state !== location.source.state || recorded.ordinal !== location.reading?.ordinal
        || recorded.id !== location.reading.row?.id)) return;
    if (location?.source && (recorded || location.source.revision !== current.view.revision)) {
      if (!location.refresh) navigate();
      inspect({document, revision: current.view.revision, request: location});
    } else if (location) choose(location.key, location);
    else {
      navigate();
      inspect(undefined);
      if (dismiss !== "earlier-only") publish(null);
    }
  }, [choose, document, publish, request, session, snapshot.openedAt]);
  const returnToModel = useCallback(() => {
    inspect(undefined);
    if (!earlier?.recorded && active?.locate) choose(active.key);
    else navigate();
  }, [active, choose, earlier]);
  return {document, selected: active?.key, pick, select, locate, returnToModel, request, drawingNavigation};
}
