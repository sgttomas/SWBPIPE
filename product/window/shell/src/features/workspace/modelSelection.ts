import { useCallback, useLayoutEffect } from "react";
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
  const document = session.windowKey + "/" + (snapshot.openedAt ?? 0);
  const view = snapshot.view;
  const item = selection?.item;
  const live = item?.document === document && view && (item.revision === view.revision ||
    (!item.locate?.source && session.contains(item.key)));
  const source = item?.locate?.source;
  const available = !source || snapshot.runs.some(run => run.id === source.solve
    && run.revision === source.revision && run.outcome?.report.result_available);
  const active = live && available ? item : undefined;
  const historical = !!source && source.revision !== view?.revision;
  const selected = historical ? undefined : active?.key;
  const publish = useCallback((next: EntityRef | null) => {
    const before = orderedSelectionRef.current;
    const after = next ? applySelection(before, next) : emptySelection(before.preparationEpoch + 1);
    orderedSelectionRef.current = after;
    setOrderedSelection(after);
    setPrimarySelection(next);
  }, [orderedSelectionRef, setOrderedSelection, setPrimarySelection]);

  useLayoutEffect(() => {
    if (item && !active) publish(null);
  }, [active, item, publish]);

  const choose = useCallback((key: SelectionKey, locate?: Location) => {
    const current = session.snapshot();
    if (!current.view || current.openedAt !== snapshot.openedAt) return;
    const target = {key, document, revision: current.view.revision, locate};
    publish({type: category(key.kind), id: key.id, item: target});
  }, [document, publish, session, snapshot.openedAt]);

  const pick = useCallback((key: SelectionKey) => choose(key), [choose]);
  const select = useCallback((key: SelectionKey) => {
    const found = position(session.snapshot().view, key);
    choose(key, found && {key: found});
  }, [choose, session]);
  const locate = useCallback((location: Location | undefined) => {
    if (location) choose(location.key, location);
    else publish(null);
  }, [choose, publish]);
  const clear = useCallback(() => publish(null), [publish]);
  return {document, selected, pick, select, locate, clear, request: active?.locate};
}
