import { useCallback, useLayoutEffect, useState } from "react";
import type { SelectionKey } from "@swbpipe/app";
import type { ViewProps } from "@swbpipe/view3d";
import type { Session, Snapshot } from "../../session.js";
import { useSelectionSessionState } from "./selectionSessionState.js";
import { applySelection, emptySelection } from "./selectionState.js";

export type Location = NonNullable<ViewProps["locate"]>;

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

function position(view: Snapshot["view"], key: SelectionKey): SelectionKey | undefined {
  if (!view) return;
  if (key.kind === "node") return view.geometry.points.some(p => p.id === key.id) ? key : undefined;
  const part = view.geometry.connections.find(p => p.id === key.id && p.kind === key.kind);
  if (!part) return;
  if (part.kind === "point_load" && part.nodes.node) return key;
  if (part.kind === "support" || part.nodes.from_node || part.nodes.to_node) return key;
}

/** Each native session has its own selection. A successful open starts a new document even at the same state. */
export function useModelSelection(session: Session, snapshot: Snapshot) {
  const {selection, setPrimarySelection, orderedSelectionRef, setOrderedSelection} = useSelectionSessionState();
  // Why: A read-only solve can refer to a record the open model has moved or deleted.
  const [past, inspect] = useState<{document: string; revision: number; request: Location}>();
  const document = session.windowKey + "/" + (snapshot.openedAt ?? 0);
  const view = snapshot.view;
  const item = selection?.item;
  const live = item?.document === document && view && (item.revision === view.revision ||
    (!item.locate?.source && session.contains(item.key)));
  const available = (source: Location["source"]) => !source || snapshot.runs.some(run => run.id === source.solve
    && run.revision === source.revision && run.outcome?.report.result_available);
  const active = live && available(item.locate?.source) ? item : undefined;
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

  const choose = useCallback((key: SelectionKey, locate?: Location) => {
    const current = session.snapshot();
    if (!current.view || current.openedAt !== snapshot.openedAt) return;
    inspect(undefined);
    const target = {key, document, revision: current.view.revision, locate};
    publish({type: category(key.kind), id: key.id, item: target});
  }, [document, publish, session, snapshot.openedAt]);

  const pick = useCallback((key: SelectionKey) => choose(key), [choose]);
  const select = useCallback((key: SelectionKey) => {
    const found = position(session.snapshot().view, key);
    choose(key, found && {key: found});
  }, [choose, session]);
  const locate = useCallback((location: Location | undefined) => {
    const current = session.snapshot();
    if (!current.view || current.openedAt !== snapshot.openedAt) return;
    if (location?.source && location.source.revision !== current.view.revision) {
      inspect({document, revision: current.view.revision, request: location});
    } else if (location) choose(location.key, location);
    else {
      inspect(undefined);
      if (!earlier) publish(null);
    }
  }, [choose, document, earlier, publish, session, snapshot.openedAt]);
  const returnToModel = useCallback(() => {
    inspect(undefined);
    if (active?.locate) choose(active.key);
  }, [active, choose]);
  return {document, selected: active?.key, pick, select, locate, returnToModel, request: earlier ?? active?.locate};
}
