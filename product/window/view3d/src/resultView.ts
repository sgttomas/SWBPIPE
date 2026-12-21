import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from "react";
import type { ResultBasis, SolvedView } from "@swbpipe/app";
import { addQuantities, caseName, cases, displacementKinds, readArrays, reactionKind, rotationKinds, solvedView, type Preview,
  type Sources, type ViewHost } from "./arraySource.js";
import { geometry, type GeometryIndex } from "./geometry.js";
import { buildDeformationOverlay, buildRotationOverlay, deformationAtPhase } from "./deformationOverlay.js";
import { buildReactionOverlay } from "./reactionOverlay.js";
import { buildResultColourOverlay, type ColourScale } from "./resultColourOverlay.js";
import type { Overlays } from "./layers.js";

type Choice = Readonly<{solve:string;basis?:string;quantity:string;openedAt:number;rotations?:boolean}>;
type Loaded = Readonly<{
  key: string;
  view?: SolvedView;
  available?: readonly ResultBasis[];
  source?: Sources;
  problem?: string;
}>;

function message(error:unknown) {
  return (error instanceof Error ? error.message : String(error)).trim() || "Could not read the selected results.";
}

async function readChoice(host:ViewHost,preview:Preview,revision:number,selected:string|undefined,key:string):Promise<Loaded> {
  const view = await solvedView(host,preview,revision);
  const available = cases(view);
  const basis = selected ? available.find(item=>caseName(item)===selected) : available[0];
  if (!basis) return {key,view,available,problem:"This solve has no selected case."};
  const kinds: string[] = [...displacementKinds,reactionKind];
  const source = await readArrays(host,view,basis,revision,kinds);
  return {key,view,available,source};
}

type Extra = Readonly<{key:string; basis:Sources; source?:Sources; problem?:string}>;

// Why: Replacing the solve when only the quantity changes loses keyboard focus and scroll position.
function useExtra(host:ViewHost,revision:number,basis?:Sources,choice?:Choice) {
  const [last,read] = useState<Extra>();
  const quantity=choice?.quantity;
  const rotations=choice?.rotations;
  const colour=quantity && !basis?.arrays.has(quantity) && !(rotations && rotationKinds.includes(quantity))
    ? quantity : undefined;
  const kinds=useMemo(()=>{
    const needed=rotations ? [...rotationKinds] : [];
    if (colour) needed.push(colour);
    return needed;
  },[colour,rotations]);
  const key=JSON.stringify(kinds);
  useEffect(()=>{
    if (!basis) {read(undefined);return;}
    if (!kinds.length) {read(undefined);return;}
    let live=true;
    async function extend(basis:Sources) {
      try {
        const more=await readArrays(host,basis.view,basis.basis,revision,kinds);
        if (!live) return;
        read({key,basis,source:addQuantities(basis,more)});
      } catch (error) {
        if (live) read({key,basis,problem:message(error)});
      }
    }
    void extend(basis);
    return ()=>{live=false;};
  },[host,revision,basis,kinds,key]);
  const extra = last && last.key===key && last.basis===basis ? last : undefined;
  const source=extra?.source ?? basis;
  return {source,pending:!!basis && !!kinds.length && !extra,problem:extra?.problem};
}

type Setter<T> = Dispatch<SetStateAction<T>>;
export type ResultView = Readonly<{
  active:boolean;
  pending:boolean;
  problem:string|undefined;
  source:Sources|undefined;
  view:SolvedView|undefined;
  index:GeometryIndex|undefined;
  available:readonly ResultBasis[];
  overlays:Overlays;
  choice:Choice|undefined;
  show:(id:string)=>void;
  close:()=>void;
  selectCase:(basis:string)=>void;
  colour:(quantity:string)=>void;
  rotate:(rotations:boolean)=>void;
  setFactor:Setter<number|undefined>;
  setPhase:Setter<number|undefined>;
  shape:boolean;
  setShape:Setter<boolean>;
  loads:boolean;
  setLoads:Setter<boolean>;
  stations:boolean;
  setStations:Setter<boolean>;
  setScale:Setter<ColourScale>;
}>;

export function useResultView(host: ViewHost,revision:number,previews:readonly Preview[]):ResultView {
  const [choice,choose] = useState<Choice>();
  const [loaded,receive] = useState<Loaded>();
  const [factor,setFactor] = useState<number>();
  const [phase,setPhase] = useState<number>();
  const [shape,setShape] = useState(true);
  const [loads,setLoads] = useState(true);
  const [stations,setStations] = useState(false);
  const [scale,setScale] = useState<ColourScale>("absolute");
  const wanted = choice && choice.openedAt===revision ? choice.solve : undefined;
  const preview = previews.find(item=>item.solve===wanted);
  const solve = preview?.solve;
  const from = preview?.revision;
  const selected=choice?.basis;
  const key = JSON.stringify([revision,from,solve,selected]);

  // Why: A discarded solve or a new model revision invalidates any pending reads.
  useEffect(()=>{
    if (!preview?.solve) { receive(undefined); return; }
    let live = true;
    async function load(item:Preview) {
      try {
        const data=await readChoice(host,item,revision,selected,key);
        if (!live) return;
        receive(data);
      } catch (error) {
        if (live) receive({key,problem:message(error)});
      }
    }
    void load(preview);
    return ()=>{ live=false; };
  },[host,solve,from,revision,selected,key]);

  const result = preview && loaded?.key === key ? loaded : undefined;
  const index = useMemo(()=> result?.view && geometry(result.view), [result?.view]);
  const extra = useExtra(host,revision,result?.source,choice);
  const source = extra.source;
  const quantity = choice?.quantity;
  const rotations = choice?.rotations;
  const overlays = useMemo(():{layers:Overlays; problem?:string}=>{
    if (!index) return {layers:{}};
    if (!source) return {layers:{}};
    try {
      const array = quantity ? source.arrays.get(quantity) : undefined;
      return {layers:{
        deformation:shape ? deformationAtPhase(index,buildDeformationOverlay(index,source,factor),phase ?? 1) : undefined,
        rotations:rotations ? buildRotationOverlay(index,source) : undefined,
        reactions:loads ? buildReactionOverlay(index,source) : undefined,
        colours:array && buildResultColourOverlay(index,array,stations ? "station" : "member",scale),
      }};
    } catch (error) {
      return {layers:{},problem:message(error)};
    }
  },[index,quantity,rotations,source,factor,phase,shape,loads,stations,scale]);
  const change = (next?:Choice)=>{
    setFactor(undefined); setPhase(undefined); choose(next);
  };
  return {
    active:!!preview, pending:(!!preview && !result) || extra.pending,
    problem:result?.problem || extra.problem || overlays.problem,
    source, view:result?.view, index, available:result?.available ?? [], overlays:overlays.layers,
    choice:preview && choice, show:(id:string)=>change({solve:id,quantity:"global_nodal_displacement_y",openedAt:revision}),
    close:()=>change(), selectCase:(basis:string)=>{ if (choice) change({...choice,basis}); },
    colour:(quantity:string)=>{ if (choice) choose({...choice,quantity}); },
    rotate:(rotations:boolean)=>{ if (choice) choose({...choice,rotations}); },
    setFactor, setPhase, shape,setShape,loads,setLoads,stations,setStations,setScale,
  };
}
