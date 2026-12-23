import { useLayoutEffect, useRef } from "react";
import * as THREE from "three";
import type { SelectionKey } from "@swbpipe/app";
import { below, entityKey, selectionKeys, type EntityKey, type GeometryIndex, type Vec3 } from "./geometry.js";
import { authoredToLocal, effectiveHiddenEntityKeys, prioritizedLabelKeys } from "./viewportSelection.js";
import { layoutLabels, type LabelCandidate } from "./viewportLabelLayout.js";
import { profileObstacle } from "./reactionLeaders.js";
import type { ViewportResource } from "./viewportResource.js";
import type { Overlays } from "./layers.js";
import type { ContourValueLabel } from "./resultContour.js";
import { shown, type VectorComponent } from "./arraySource.js";
import { stationFraction, stationName } from "./resultColourOverlay.js";
import type { LinkedReading } from "./resultView.js";

export type ResultValueLabelAnchor = Readonly<{ label: ContourValueLabel; position: Readonly<Vec3> }>;

function along(from:Vec3,to:Vec3,t:number):Vec3 {
  const lerp=(a:number,b:number)=>a*(1-t)+b*t;
  return {x:lerp(from.x,to.x),y:lerp(from.y,to.y),z:lerp(from.z,to.z)};
}

export function resultValueLabelAnchors(
  labels: readonly ContourValueLabel[],
  members: ReadonlyMap<string, Readonly<{ from: Readonly<Vec3>; to: Readonly<Vec3> }>>
): ResultValueLabelAnchor[] {
  return labels.flatMap((label) => {
    const member = members.get(label.memberId);
    if (!member) return [];
    const { from, to } = member;
    return [{ label, position: along(from,to,label.fraction) }];
  });
}

function signedValues(axes: Iterable<VectorComponent>) {
  return [...axes].filter(a => a.signed && a.reading.si_value !== 0).map(a => a.key + " " + shown(a,false)).join("   ");
}

export function ResultValueLabels({resource,index,selected,hidden,overlays,onSelect,reading}: {
  resource:ViewportResource; index:GeometryIndex; selected?:SelectionKey;
  reading?:LinkedReading;
  hidden:ReadonlySet<EntityKey>; overlays:Overlays; onSelect:(key:SelectionKey)=>void;
}) {
  const layerRef = useRef<HTMLDivElement>(null);
  const [primaryKey] = selectionKeys(index,selected);
  const boundaryKeys = index.supports.map(item=>entityKey({type:"support",id:item.id}));
  const keys = prioritizedLabelKeys(index,{primaryKey,boundaryKeys,hiddenKeys:effectiveHiddenEntityKeys(index,hidden)});
  const anchors = keys.map(key=>{
    const item = index.entities.get(key)!;
    const { type,id } = item.ref;
    let position = item.anchor;
    let attachment="";
    const notes:string[] = [];
    const picked=key===primaryKey ? reading : undefined;
    // Why: A member's peak colour can come from the opposite end with the opposite sign.
    if (picked && "from" in item.record) {
      notes.push(picked.value);
      if (picked.station && picked.station!==id) attachment=" · "+stationName(picked.station);
      const fraction=stationFraction(picked.station);
      if (fraction!==null) {
        const from=index.entities.get(entityKey({type:"node",id:item.record.from}))!.anchor;
        const to=index.entities.get(entityKey({type:"node",id:item.record.to}))!.anchor;
        position=along(from,to,fraction);
      }
    }
    const shape=overlays.deformation;
    if (type === "node") {
      if (shape?.state === "available") position = shape.nodePositions.get(id)!;
      if (picked) {
        const axis = [...shape?.readings.get(id) ?? [], ...overlays.rotations?.readings.get(id) ?? []]
          .find(entry=>entry.reading.row.kind===picked.kind);
        notes.push((axis?.key || picked.quantity)+" "+picked.value);
      } else if (shape?.state === "available") {
        const text = signedValues(shape.readings.get(id) ?? []);
        if (text) notes.push(text);
      }
    }
    if (type === "support") {
      position = below(position,index.up,.28);
      const reactions=overlays.reactions;
      const data = reactions?.readings.get(id);
      if (data && (reactions?.forces.get(id)?.displayLength || reactions?.moments.get(id)?.displayLength)) {
        attachment=" · node "+data.node;
      }
      if (picked) notes.push((picked.component || picked.quantity)+" "+picked.value);
      else if (data) {
        if (data.participation === "left_out") notes.push("Left out");
        else for (const prefix of ["F","M"]) {
          const text = signedValues([...data.components.values()].filter(c=>c.key.startsWith(prefix)));
          if (text) notes.push(text);
        }
      }
    }
    const scalar = overlays.colours?.keys.has(key) ? overlays.colours.readings.get(id) : undefined;
    const state = overlays.colours?.states?.get(id);
    if (state && !picked) notes.unshift(state);
    if (scalar?.shown && !notes.length) notes.push(scalar.shown);
    const anchor = authoredToLocal(position,resource.origin);
    return {key,item,notes,attachment,point:new THREE.Vector3(anchor.x,anchor.y,anchor.z)};
  });
  useLayoutEffect(() => {
    const layer = layerRef.current!;
    const elements = Array.from(layer.querySelectorAll<HTMLButtonElement>("button"));
    const preferred = new Map<string,number>();
    const projected = new THREE.Vector3();
    const item=index.entities.get(primaryKey);
    // Why: A result label can follow displaced geometry. Keep the original selection marker clear too.
    const marker=item && authoredToLocal(item.ref.type==="support" ? below(item.anchor,index.up,.26) : item.anchor,resource.origin);
    const place = () => {
      const width = layer.clientWidth, height = layer.clientHeight;
      const candidates:LabelCandidate[] = [];
      const profile=resource.loadProfile;
      const obstacle=profile && profileObstacle(resource,profile,width,height);
      for (const [i, { key, item, point, notes }] of anchors.entries()) {
        const element = elements[i];
        element.style.visibility = "hidden";
        projected.copy(point).project(resource.camera);
        if (![projected.x,projected.y,projected.z].every(n=>Math.abs(n)<=1)) continue;
        candidates.push({key,kind:item.ref.type,x:(projected.x+1)*width/2,y:(1-projected.y)*height/2,
          width:element.offsetWidth,height:element.offsetHeight,preferredPlace:preferred.get(key),
          emphasised:key===primaryKey || key===profile,emphasisRank:profile && key!==profile ? 1 : 0,
          boundary:Boolean(notes.length)});
      }
      const obstacles=[...resource.labelObstacles ?? []];
      if (obstacle) obstacles.push(obstacle);
      if (marker) {
        projected.copy(marker).project(resource.camera);
        const x=(projected.x+1)*width/2, y=(1-projected.y)*height/2;
        const radius=item?.ref.type==="load" ? 11 : 6;
        obstacles.push({left:x-radius,top:y-radius,right:x+radius,bottom:y+radius});
      }
      const placements = layoutLabels(candidates,{width,height},obstacles);
      const positions = new Map(placements.map(p=>[p.key,p]));
      for (const [i, {key}] of anchors.entries()) {
        const label = positions.get(key);
        if (!label?.drawn) continue;
        if (!profile) preferred.set(key,label.place);
        const style = elements[i].style;
        style.transform = "translate(" + Math.round(label.left) + "px," + Math.round(label.top) + "px)";
        style.visibility = "visible";
      }
    };
    resource.setOverlayLabelUpdater(place);
    if (resource.submissionSequence > 0) place();
    resource.scheduler.invalidate();
    return () => resource.setOverlayLabelUpdater(null);
  },[anchors,resource,primaryKey]);
  return <div ref={layerRef} className="figure-labels">
    {anchors.map(({key,item,notes,attachment})=><button key={key} type="button" aria-pressed={key===primaryKey}
      aria-label={"Select " + item.selection.kind + " " + item.selection.id + " in drawing"}
      onClick={()=>onSelect(item.selection)}>
      <b>{item.ref.type==="node" ? "" : item.selection.kind.replaceAll("_"," ") + " "}{item.ref.id}{attachment}</b>
      {notes.map(note=><span key={note}>{note}</span>)}
    </button>)}
  </div>;
}
