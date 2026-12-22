import { useLayoutEffect, useMemo, useRef } from "react";
import { Vector3 } from "three";
import type { SelectionKey } from "@swbpipe/app";
import type { GeometryIndex } from "./geometry.js";
import { entityKey } from "./geometry.js";
import { authoredToLocal, effectiveHiddenEntityKeys } from "./viewportSelection.js";
import type { ViewportResource } from "./viewportResource.js";
import { colourTable, type Colours } from "./resultColourOverlay.js";
import { stateSlot, stateSymbol, type StateName } from "./supportState.js";
import type { ViewOptions } from "./display.js";

export function StateMark({state}:{state:StateName}) {
  return <span className="state-mark" aria-hidden="true" style={{color:"var(--cat-"+stateSlot(state)+")"}}>
    {stateSymbol(state)}
  </span>;
}

function supportMarks(index:GeometryIndex,colours:Colours,options:ViewOptions,resource:ViewportResource) {
  const hidden=effectiveHiddenEntityKeys(index,options.hidden);
  const table=colourTable(colours);
  const counts=new Map<string,number>();
  const marks=[];
  for (const {id,node} of index.supports) {
    const key=entityKey({type:"support",id});
    const entry=colours.readings.get(id);
    if (!entry || hidden.has(key) || (options.isolate && !options.isolate.has(key))) continue;
    const slot=counts.get(node) ?? 0;
    counts.set(node,slot+1);
    const point=authoredToLocal(index.entities.get(key)!.anchor,resource.origin);
    marks.push({id,node,slot,point,entry,colour:table.get(key)!,state:colours.states?.get(id)});
  }
  return marks.map(mark=>({...mark,offset:(mark.slot-(counts.get(mark.node)!-1)/2)*24}));
}

/** Keep coincident supports individually selectable as the camera turns. */
export function SupportMarks({index,colours,options,resource,selected,onSelect}:{
  index:GeometryIndex;colours:Colours;options:ViewOptions;resource:ViewportResource;
  selected?:SelectionKey;onSelect:(key:SelectionKey)=>void;
}) {
  const layer=useRef<HTMLDivElement>(null);
  const marks=useMemo(()=>supportMarks(index,colours,options,resource),[index,colours,options,resource]);
  useLayoutEffect(()=>{
    const host=layer.current!;
    const buttons=Array.from(host.querySelectorAll("button"));
    const projected=new Vector3();
    function update() {
      const width=host.clientWidth,height=host.clientHeight;
      marks.forEach(({point,offset,colour},i)=>{
        const {x,y,z}=projected.copy(point).project(resource.camera);
        const button=buttons[i];
        button.hidden=!(Math.max(Math.abs(x),Math.abs(y),Math.abs(z))<=1);
        if (button.hidden) return;
        button.style.color="#"+colour[resource.activeTheme].toString(16).padStart(6,"0");
        button.style.transform="translate("+Math.round((1+x)*width/2+offset-12)+"px,"+
          Math.round((1-y)*height/2+6)+"px)";
      });
    }
    resource.setLabelUpdater(update);
    update();
    return ()=>resource.setLabelUpdater(null);
  },[marks,resource]);
  return <div ref={layer} className="support-marks">
    {marks.map(({id,entry,state,offset})=>{
      const label=id+" · "+(state ?? colours.label)+" · "+entry.shown;
      return <button key={id} type="button" aria-label={label} title={label} data-ordinal={entry.ordinal}
        aria-pressed={selected?.kind==="support" && selected.id===id}
        onClick={()=>onSelect({kind:"support",id})}>
        <i style={{height:Math.hypot(6,offset),transform:"rotate("+Math.atan2(-offset,6)+"rad)"}}/>
        {state ? <StateMark state={state}/> : "●"}
      </button>;
    })}
  </div>;
}
