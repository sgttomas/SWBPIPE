import { useLayoutEffect, useRef, useState, type MutableRefObject } from "react";
import type { SelectionKey } from "@swbpipe/app";
import { entityKey, selectionKeys, type GeometryIndex } from "./geometry.js";
import { Drawing, type ViewOptions } from "./display.js";
import { SupportMarks } from "./SupportMarks.js";
import { ResultValueLabels } from "./ResultValueLabels.js";
import type { LinkedReading } from "./resultView.js";
import type { Overlays } from "./layers.js";
import type { ViewportSizeWatch } from "./viewportSizeWatch.js";
import { startPointerGesture, updatePointerGesture, pointerGestureMayAuthor, type PointerGesture } from "./viewportRouting.js";

export type Pointer = Readonly<{clientX:number; clientY:number}>;
export type CanvasMenu = Readonly<{
  key: SelectionKey;
  request: {anchor: {x:number; y:number};returnFocus: HTMLElement};
  entries: readonly { kind:"command";id:string;label:string;run:()=>void }[];
}>;

export function drawingMenu(key:SelectionKey,returnFocus:HTMLElement,anchor:{x:number;y:number},
  select:(key:SelectionKey)=>void,fit:()=>void):CanvasMenu {
  return {key,request:{anchor,returnFocus},entries:[
    {kind:"command",id:"select",label:"Select "+key.id,run:()=>select(key)},
    {kind:"command",id:"fit",label:"Fit "+key.id,run:fit},
  ]};
}

/** The renderer receives positions, selection keys and presentation state for one revision. */
export function PipeViewport({index, options, overlays, selected, reading, labels, watch, drawing, onPoint, onSelect, menu, suspended}: {
  index: GeometryIndex;
  options: ViewOptions;
  overlays: Overlays;
  selected?: SelectionKey;
  reading?: LinkedReading;
  suspended?: boolean;
  labels: boolean;
  watch: ViewportSizeWatch;
  drawing: MutableRefObject<Drawing|null>;
  onPoint: (event: Pointer, key?: SelectionKey) => void;
  onSelect: (key: SelectionKey) => void;
  menu?: (request: CanvasMenu) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const gesture = useRef<{scene:Drawing; pointer:PointerGesture}|null>(null);
  const [state, setState] = useState("Starting 3D view");
  const [rendered, setRendered] = useState<number>();
  useLayoutEffect(() => {
    try {
      const view = Drawing.open(host.current!,watch,setState,setRendered,index.up);
      drawing.current = view;
      return () => {
        drawing.current = null;
        view.dispose();
      };
    } catch (error) {
      setState(error instanceof Error ? error.message : "Cannot open the drawing");
    }
  },[drawing,watch,index.up]);
  useLayoutEffect(() => {
    gesture.current = null;
    const view = drawing.current;
    if (!view || suspended) return;
    try {
      view.show(index,overlays,options);
    } catch (error) {
      view.dispose();
      drawing.current = null;
      setState(error instanceof Error ? error.message : "Cannot draw this revision");
    }
  },[drawing,index,overlays,options,suspended]);
  useLayoutEffect(() => { drawing.current?.select(selected); },[drawing,selected?.kind,selected?.id,index,options.radii,suspended]);

  const active = !suspended && state === "ready" && rendered === index.revision;
  function invoke(key:SelectionKey,point:Pointer) {
    const view=drawing.current;
    if (!active) return;
    if (!view) return;
    if (!menu) return;
    menu(drawingMenu(key,view.resource.renderer.domElement,{x:point.clientX,y:point.clientY},
      onSelect,()=>view.fitCamera(undefined,selectionKeys(index,key))));
  }
  return <div className="figure" hidden={suspended} aria-busy={state==="ready" && !active}>
    <div ref={host} className="figure-canvas"
      onPointerDown={event => {
        const scene=drawing.current;
        const primary = active && event.button === 0 && event.isPrimary;
        gesture.current = scene && primary
          ? {scene,pointer:startPointerGesture(event.pointerId,event.clientX,event.clientY)} : null;
      }}
      onPointerMove={event => {
        const drag=gesture.current;
        if (drag) drag.pointer = updatePointerGesture(drag.pointer,event.pointerId,event.clientX,event.clientY);
        const view = drawing.current;
        if (!view) return;
        if (!active) return;
        const hit = view.resource.pick(event);
        view.resource.setHoverPresentation(hit ? entityKey(hit) : null);
      }}
      onPointerLeave={() => { gesture.current = null; drawing.current?.resource.setHoverPresentation(null); }}
      onPointerCancel={() => { gesture.current = null; }}
      onPointerUp={event => {
        const start = gesture.current;
        gesture.current = null;
        if (!start) return;
        if (active && start.scene===drawing.current &&
            pointerGestureMayAuthor(start.pointer,event.pointerId,event.clientX,event.clientY)) {
          onPoint(event,start.scene.hit(event));
        }
      }}
      onContextMenu={event => {
        event.preventDefault();
        const view = drawing.current;
        const key = view?.hit(event);
        if (key) invoke(key,event);
      }}
      onKeyDown={event=>{
        const shortcut=event.key==="F10" && event.shiftKey;
        if (event.key!=="ContextMenu" && !shortcut) return;
        if (!selected) return;
        if (!menu || !selectionKeys(index,selected).length) return;
        event.preventDefault();
        const rect=event.currentTarget.getBoundingClientRect();
        invoke(selected,{clientX:rect.left+rect.width/2,clientY:rect.top+rect.height/2});
      }} />
    {active && drawing.current && labels && <ResultValueLabels resource={drawing.current.resource}
      index={index} selected={selected} reading={reading} overlays={overlays} hidden={options.hidden} onSelect={onSelect}/>}
    {active && drawing.current && overlays.colours?.support && <SupportMarks index={index} resource={drawing.current.resource}
      colours={overlays.colours} options={options} selected={selected} onSelect={onSelect}/>}
    {!active && <div className="figure-note" role="status">{state === "ready" ? "Drawing…" : state}</div>}
    {active && !index.nodes.length && <div className="figure-note">Draw a run or enter a layout row</div>}
    <div className="drawing-revision">
      <span id="drawing-revision-label">Drawing revision</span>
      <output aria-labelledby="drawing-revision-label">{active ? String(rendered) : "Waiting"}</output>
      {index.invalidGeometry.size > 0 && <span>{index.invalidGeometry.size} incomplete</span>}
    </div>
  </div>;
}
