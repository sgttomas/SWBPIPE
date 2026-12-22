import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from "react";
import type { ResultBasis, SelectionKey, SolveIdentity, SolvedView } from "@swbpipe/app";
import { addQuantities, caseName, cases, displacementKinds, readArrays, reactionKind, rotationKinds, solvedView, type Preview,
  type Sources, type ViewHost } from "./arraySource.js";
import { geometry, type GeometryIndex } from "./geometry.js";
import { buildDeformationOverlay, buildRotationOverlay, deformationAtPhase } from "./deformationOverlay.js";
import { buildReactionOverlay } from "./reactionOverlay.js";
import { buildResultColourOverlay, quantities, type ColourScale } from "./resultColourOverlay.js";
import type { Overlays } from "./layers.js";

export type Locate = Readonly<{
  key: SelectionKey;
  source?: SolveIdentity;
  basis?: ResultBasis;
  reading?: Readonly<{kind: string; quantity: string; value: string; station: string; component: string; frame: string}>;
}>;
export type LinkedReading = NonNullable<Locate["reading"]>;

export function linkedReading(view:ResultView, selected?:SelectionKey): LinkedReading|undefined {
  const request=view.choice?.request;
  if (!view.source || view.problem || !request?.basis || !selected ||
    request.key.kind!==selected.kind || request.key.id!==selected.id ||
    caseName(view.source.basis)!==caseName(request.basis)) return;
  return view.choice?.reading;
}

type Choice = Readonly<{
  solve:string;basis?:string;quantity:string;openedAt:number;rotations?:boolean;request?:Locate;
  // Why: Retire the reading without repeating navigation or losing an earlier solve's local selection.
  reading?:LinkedReading;
}>;
const defaultQuantity="global_nodal_displacement_y";
type Loaded = Readonly<{
  key: string;
  host: ViewHost;
  view?: SolvedView;
  available?: readonly ResultBasis[];
  source?: Sources;
  problem?: string;
}>;

function message(error:unknown) {
  return (error instanceof Error ? error.message : String(error)).trim() || "Could not read the selected results.";
}

async function readChoice(host:ViewHost,preview:Preview,revision:number,selected:string|undefined,key:string,
  state?:string):Promise<Loaded> {
  const view = await solvedView(host,preview,revision);
  if (state!==undefined && view.state!==state) throw Error("The selected result and drawing belong to different model states.");
  const available = cases(view);
  const basis = selected ? available.find(item=>caseName(item)===selected) : available[0];
  if (!basis) return {key,host,available,problem:"This solve has no selected case."};
  const kinds: string[] = [...displacementKinds,reactionKind];
  const source = await readArrays(host,view,basis,revision,kinds);
  return {key,host,view,available,source};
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

export function useResultView(host: ViewHost,revision:number,previews:readonly Preview[],
  locate?:Locate,openState?:string):ResultView {
  const [previous,remember]=useState<Locate>();
  const [attempt,retry]=useState(0);
  const [choice,choose] = useState<Choice>();
  const [loaded,receive] = useState<Loaded>();
  const [factor,setFactor] = useState<number>();
  const [phase,setPhase] = useState<number>();
  const [shape,setShape] = useState(true);
  const [loads,setLoads] = useState(true);
  const [stations,setStations] = useState(false);
  const [scale,setScale] = useState<ColourScale>("absolute");
  const request=choice?.request;
  const expected=request?.source;
  const wanted = choice && (expected || choice.openedAt===revision) ? choice.solve : undefined;
  const preview = previews.find(item=>item.solve===wanted);
  const mismatch=expected && (!preview || preview.revision!==expected.revision)
    ? "The selected solve is unavailable at this revision."
    : expected && expected.revision===revision && expected.state!==openState
      ? "The selected result and open model belong to different states." : undefined;
  const solve = mismatch ? undefined : preview?.solve;
  const from = preview?.revision;
  const selected=choice?.basis;
  const state=expected?.state ?? (from===revision ? openState : undefined);
  const key = JSON.stringify([revision,from,solve,selected,state,attempt]);

  // Why: A discarded solve or a new model revision invalidates any pending reads.
  useEffect(()=>{
    if (!solve || !preview) { receive(undefined); return; }
    let live = true;
    async function load(item:Preview) {
      try {
        const data=await readChoice(host,item,revision,selected,key,state);
        if (!live) return;
        receive(data);
      } catch (error) {
        if (live) receive({key,host,problem:message(error)});
      }
    }
    void load(preview);
    return ()=>{ live=false; };
  },[host,solve,from,revision,selected,key]);

  const result = solve && loaded?.key===key && loaded.host===host ? loaded : undefined;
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
  // Why: Apply the instruction before a frame can combine the new selection with the previous solve.
  if (previous!==locate) {
    remember(locate);
    if (locate?.source) {
      const {solve}=locate.source;
      const basis=locate.basis && caseName(locate.basis);
      const kind = locate.reading?.kind;
      // Why: A reaction or a newly declared kind may have no colour map. Never substitute another quantity.
      const colour = kind ? (quantities.some(([id]) => id === kind) ? kind : "") : undefined;
      if (choice?.solve===solve && basis===choice.basis) {
        if (!result?.view) retry(attempt+1);
        choose({...choice,quantity:colour ?? choice.quantity,request:locate,reading:locate.reading});
      }
      else change({solve,basis,quantity:colour ?? defaultQuantity,openedAt:revision,request:locate,reading:locate.reading});
    } else if (!locate && choice && result?.view?.current) {
      choose({...choice,request:undefined,reading:undefined,openedAt:revision});
    } else if (locate || request) change();
  }
  const active=!!expected || !!preview;
  return {
    active, pending:(!!solve && !result) || extra.pending,
    problem:mismatch || result?.problem || extra.problem || overlays.problem,
    source, view:result?.view, index, available:result?.available ?? [], overlays:overlays.layers,
    choice:active ? choice : undefined, show:(id:string)=>change({solve:id,quantity:defaultQuantity,openedAt:revision}),
    close:()=>change(), selectCase:(basis:string)=>{ if (choice) change({...choice,basis,reading:undefined}); },
    colour:(quantity:string)=>{ if (choice) choose({...choice,quantity,
      reading:quantity && quantity!==choice.reading?.kind ? undefined : choice.reading}); },
    rotate:(rotations:boolean)=>{ if (choice) choose({...choice,rotations}); },
    setFactor, setPhase, shape,setShape,loads,setLoads,stations,setStations,setScale,
  };
}
