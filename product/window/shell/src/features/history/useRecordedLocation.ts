import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import { openRecordedDrawing } from "@swbpipe/view3d";
import type { SelectionKey } from "@swbpipe/app";
import type { Session } from "../../session.js";
import type { LocateResult, Location } from "../workspace/modelSelection.js";
import type { ResultRow, View } from "../result-export/csvTable.js";
import { filterKey } from "../result-export/csvValues.js";
import { locateResult } from "../results/locateResult.js";
import type { Page } from "./RecordedResults.js";
import type { Run } from "./useModelStateHistory.js";

function checkPlace(page:Page,location:Location) {
  const {key,basis,reading,recorded}=location;
  if (!recorded || !reading?.row) throw Error("The recorded row is missing.");
  const entity=reading.row.entity_ref;
  const names=recorded.initial.names as Page["names"];
  for (const id of basis ? [entity,basis.ref_id] : [entity]) {
    const label=Object.hasOwn(page.names,id) && page.names[id];
    const solved=Object.hasOwn(names,id) && names[id];
    if (!label || !solved || label.kind!==solved.kind || label.member!==solved.member
        || label.number!==solved.number || label.name!==solved.name) {
      throw Error("The solved labels and recorded drawing disagree.");
    }
  }
  const {geometry,document}=recorded.view;
  const record=document.records.find(r=>r.id===key.id && r.kind===key.kind);
  const part=geometry.connections.find(c=>c.id===key.id && c.kind===key.kind);
  if (!record || (key.kind!=="node" && (!part?.nodes || !Object.keys(part.nodes).length
      || !Object.entries(part.nodes).every(([name,id])=>
      record.fields[name]?.entered?.value===id)))) throw Error("The recorded drawing connections disagree.");
  if (key.kind==="node" || key.kind==="support") {
    const node=key.kind==="node" ? key.id : part?.nodes.node;
    const point=Object.hasOwn(page.places,entity) && page.places[entity];
    const matches=geometry.points.filter(p=>p.id===node);
    if (!point || point.id!==node || matches.length!==1 || matches[0].metres.length!==3
        || !point.metres.every((n,i)=>Number.isFinite(n) && n===matches[0].metres[i])) {
      throw Error("The solved position and recorded drawing disagree.");
    }
  }
}

export async function recordedLocation(session:Session,revision:number,run:Run,page:Page,row:ResultRow,signal:AbortSignal):Promise<Location|undefined> {
  const table={...page,selection:row.ordinal};
  const openedAt=session.snapshot().openedAt;
  const windowKey=session.windowKey;
  const anchor={windowKey,openedAt,projectRevision:revision,ordinal:row.ordinal,id:filterKey(table,row,"id")};
  function isOpen() {
    const current=session.snapshot();
    return windowKey===session.windowKey && current.openedAt===openedAt && current.view?.revision===revision;
  }
  const location=await locateResult(session,table,row,revision,(kind,basis)=>
    openRecordedDrawing(session,anchor,page.identity,run.rows,kind,basis,isOpen,signal));
  if (location) checkPlace(page,location);
  if (isOpen() && !signal.aborted) return location;
}

export type DrawingLink = {
  linked:RefObject<WeakRef<Location>|undefined>;
  pendingRow?:string;
  setPendingRow:(identity:string|undefined)=>void;
};

export function useRecordedLocation(session:Session,revision:number,run:Run,view:View,page:Page|undefined,
  selected?:SelectionKey,onLocate?:LocateResult,drawingLink?:DrawingLink,navigation?:number) {
  const [notice,tell]=useState<string>();
  const [busy,setBusy]=useState(false);
  const pending=useRef<AbortController>(undefined);
  // Why: The open view owns the arrays. Returning from it can release them while History stays open.
  const local=useRef<WeakRef<Location>>(undefined);
  const linked=drawingLink?.linked ?? local;
  const available=!!onLocate && session.offered.has("read_project_drawing");
  // Why: Panels may wrap the callback on each render. Only the host knows when the user left this drawing.
  const locate=useRef(onLocate);
  useLayoutEffect(()=>{locate.current=onLocate;},[onLocate]);
  useLayoutEffect(()=>{
    setBusy(false);
    return ()=>pending.current?.abort();
  },[page,available,navigation]);
  useLayoutEffect(()=>{tell(undefined);},[page,selected?.kind,selected?.id]);
  function identity(table:Page,row:ResultRow) {
    return JSON.stringify([session.windowKey,session.snapshot().openedAt,revision,run.solve,run.state,run.revision,
      row.ordinal,filterKey({...table,selection:row.ordinal},row,"id"),view.units,view.offset,view.limit,view.filter,view.sort,view.locate,navigation]);
  }
  function interrupted(row:ResultRow) {
    return !!page && !!drawingLink?.pendingRow && drawingLink.pendingRow===identity(page,row);
  }
  function cancel() {
    pending.current?.abort();
    drawingLink?.setPendingRow(undefined);
    setBusy(false);
    tell("Cancelled");
  }
  function leave() {
    pending.current?.abort();
    const prior=linked.current?.deref();
    if (prior) onLocate?.(undefined,prior,"earlier-only");
    linked.current=undefined;
  }
  async function show(row:ResultRow) {
    if (!available || !page || !onLocate) return;
    pending.current?.abort();
    const controller=new AbortController();
    pending.current=controller;
    drawingLink?.setPendingRow(identity(page,row));
    setBusy(true);
    tell(undefined);
    try {
      const location=await recordedLocation(session,revision,run,page,row,controller.signal);
      if (controller.signal.aborted) return;
      linked.current=location && new WeakRef(location);
      locate.current?.(location,undefined,"earlier-only");
      if (!location) tell("No drawing location");
    } catch (error) {
      if (controller.signal.aborted) return;
      linked.current=undefined;
      locate.current?.(undefined,undefined,"earlier-only");
      tell(String(error));
    } finally {
      // Why: An interrupted read must not clear a newer request or its retry notice after a reload.
      if (!controller.signal.aborted) {
        drawingLink?.setPendingRow(undefined);
        setBusy(false);
      }
    }
  }
  return {available,busy,notice,interrupted,show,cancel,leave};
}
