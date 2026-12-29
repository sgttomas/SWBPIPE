import { useCallback, useLayoutEffect, useMemo, useState } from "react";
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
    link?: Location;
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

function updatesReading(next: Location, prior?: Location) {
  return prior?.source && next.source && prior.reading && prior.reading.ordinal !== undefined &&
    next.source.solve === prior.source.solve && next.source.revision === prior.source.revision &&
    next.source.state === prior.source.state && next.key.kind === prior.key.kind && next.key.id === prior.key.id &&
    (!next.reading || (next.reading.ordinal === prior.reading.ordinal && next.reading.kind === prior.reading.kind));
}

/** Each native session has its own selection. A successful open starts a new document even at the same state. */
export function useModelSelection(session: Session, snapshot: Snapshot) {
  const {selection, setPrimarySelection, orderedSelectionRef, setOrderedSelection} = useSelectionSessionState();
  // Why: A read-only solve can refer to a record the open model has moved or deleted.
  const [past, inspect] = useState<{document: string; revision: number; request: Location; link?: Location}>();
  const document = session.windowKey + "/" + (snapshot.openedAt ?? 0);
  const view = snapshot.view;
  const item = selection?.item;
  const live = item?.document === document && view && (item.revision === view.revision || session.contains(item.key));
  const available = (source: Location["source"]) => !source || snapshot.runs.some(run => run.id === source.solve
    && run.revision === source.revision && run.outcome?.report.result_available);
  const active = live && (item.revision!==view.revision || available(item.locate?.source)) ? item : undefined;
  const liveRequest = active?.revision===view?.revision ? active?.locate : undefined;
  const earlier = past?.document === document && past.revision === view?.revision
    && available(past.request.source) ? past.request : undefined;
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

  const choose = useCallback((key: SelectionKey, locate?: Location, link?: Location) => {
    const current = session.snapshot();
    if (!current.view || current.openedAt !== snapshot.openedAt) return;
    inspect(undefined);
    const target = {key, document, revision: current.view.revision, locate, link};
    publish({type: category(key.kind), id: key.id, item: target});
  }, [document, publish, session, snapshot.openedAt]);

  const pick = useCallback((key: SelectionKey) => choose(key), [choose]);
  const select = useCallback((key: SelectionKey) => {
    const view = session.snapshot().view;
    choose(key, view && hasDrawingPlace(view.geometry, key) ? {key} : undefined);
  }, [choose, session]);
  const request = earlier ?? liveRequest;
  const link = earlier ? past?.link : active?.link;
  // Why: The table needs the exact reply token. A newly mounted or restored drawing needs the whole selection.
  const drawing = useMemo(() => request && link ? {...request, refresh: false, link} : request, [request, link]);
  const locate = useCallback<LocateResult>((location, refreshOf, dismiss) => {
    // Why: Changing units can refresh an open label but must never reopen a dismissed reading.
    if (refreshOf && refreshOf !== request) return;
    if (location?.refresh && !updatesReading(location, refreshOf)) return;
    const origin = location?.refresh ? link ?? refreshOf : undefined;
    const current = session.snapshot();
    if (!current.view || current.openedAt !== snapshot.openedAt) return;
    if (location?.source && location.source.revision !== current.view.revision) {
      inspect({document, revision: current.view.revision, request: location, link: origin});
    } else if (location) choose(location.key, location, origin);
    else {
      inspect(undefined);
      if (dismiss !== "earlier-only") publish(null);
    }
  }, [choose, document, link, publish, request, session, snapshot.openedAt]);
  const returnToModel = useCallback(() => {
    inspect(undefined);
    if (active?.locate) choose(active.key);
  }, [active, choose]);
  return {document, selected: active?.key, pick, select, locate, returnToModel, request: drawing};
}
