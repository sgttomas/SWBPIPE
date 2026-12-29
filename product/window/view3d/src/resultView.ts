import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from "react";
import type { ResultBasis, SelectionKey, SolveIdentity, SolvedView, ViewReading } from "@swbpipe/app";
import { addQuantities, caseName, cases, displacementKinds, readArrays, reactionKind, rotationKinds, sameSolve, solvedView,
  type Preview, type Sources, type ViewHost } from "./arraySource.js";
import { geometry, type GeometryIndex } from "./geometry.js";
import { buildDeformationOverlay, buildRotationOverlay, deformationAtPhase } from "./deformationOverlay.js";
import { buildReactionOverlay } from "./reactionOverlay.js";
import { buildResultColourOverlay, drawingPlace, quantities, type ColourScale } from "./resultColourOverlay.js";
import { availableFor, publicationKey, quantityKey, refine, summarisesMembers, type Group, type Origin, type Publication, type Refinement } from "./resultGroups.js";
import type { RecordedDrawing } from "./recordedDrawing.js";
import type { Overlays } from "./layers.js";

export type Locate = Readonly<{
  key: SelectionKey;
  source?: SolveIdentity;
  recorded?: RecordedDrawing;
  // Why: A units change updates only a still-linked label, retiring it if its row is unavailable.
  refresh?: boolean;
  basis?: ResultBasis;
  reading?: Readonly<{ordinal?:number; kind: string; quantity: string; value: string; station: string; component: string; frame: string;
    sign?:string; row?:ViewReading["row"]}>;
}>;
export type LinkedReading = NonNullable<Locate["reading"]>;

export function linkedReading(view:ResultView, selected?:SelectionKey): LinkedReading|undefined {
  const request=view.choice?.request;
  if (!view.source || view.problem || !request || !selected ||
    request.key.kind!==selected.kind || request.key.id!==selected.id ||
    (request.basis ? caseName(view.source.basis)!==caseName(request.basis) : view.group?.item.basis!==null)) return;
  return view.choice?.reading;
}

type Choice = Readonly<{
  solve:string;basis?:string;quantity:string;openedAt:number;rotations?:boolean;request?:Locate;
  // Why: Retire the reading without repeating navigation or losing an earlier solve's local selection.
  reading?:LinkedReading; refinement?:Refinement;
  origin?:Origin;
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
  state:string|undefined,recorded:RecordedDrawing|undefined,signal:AbortSignal):Promise<Loaded> {
  const view = recorded?.view ?? await solvedView(host,preview,revision);
  if (state!==undefined && view.state!==state) throw Error("The selected result and drawing belong to different model states.");
  const list=view.quantities;
  const available=cases(view).filter(basis=>!list || list.some(q=>q.basis && caseName(q.basis)===caseName(basis)));
  if (!available.length && list?.some(item=>!item.basis)) available.push(...cases(view));
  const basis = selected ? available.find(item=>caseName(item)===selected) : available[0];
  if (!basis) return {key,host,available,problem:"This solve has no selected case."};
  const stateKinds=availableFor(view,basis)?.filter(item=>item.basis && item.combine==="state" && item.place==="support") ?? [];
  const kinds=[...displacementKinds,reactionKind,...stateKinds.map(publicationKey)];
  const source = await readArrays(host,view,basis,revision,kinds,recorded && {recorded,signal});
  return {key,host,view,available,source};
}

type Extra = Readonly<{key:string; basis:Sources; source?:Sources; problem?:string}>;

// Why: Replacing the solve when only the quantity changes loses keyboard focus and scroll position.
function useExtra(host:ViewHost,revision:number,basis?:Sources,quantity?:string,rotations?:boolean,recorded?:RecordedDrawing) {
  const [last,read] = useState<Extra>();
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
    const controller=new AbortController();
    async function extend(basis:Sources) {
      try {
        const more=await readArrays(host,basis.view,basis.basis,revision,kinds,recorded && {recorded,signal:controller.signal});
        if (controller.signal.aborted) return;
        read({key,basis,source:addQuantities(basis,more)});
      } catch (error) {
        if (!controller.signal.aborted) read({key,basis,problem:message(error)});
      }
    }
    void extend(basis);
    return ()=>controller.abort();
  },[host,revision,basis,kinds,key,recorded]);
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
  menu?:readonly Publication[];
  group?:Group;
  refine:(values:Refinement)=>void;
  release:()=>void;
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
  const recorded=request?.recorded;
  const preview = recorded?.view ?? previews.find(item=>item.solve===wanted);
  const mismatch=expected && (!preview || preview.revision!==expected.revision)
    ? "The selected solve is unavailable at this revision."
    : !recorded && expected && expected.revision===revision && expected.state!==openState
      ? "The selected result and open model belong to different states." : undefined;
  const solve = mismatch ? undefined : preview?.solve;
  const from = preview?.revision;
  const selected=choice?.basis;
  const state=expected?.state ?? (from===revision ? openState : undefined);
  const key = JSON.stringify([revision,from,solve,selected,state,attempt,recorded?.ordinal,recorded?.id]);

  // Why: A discarded solve or a new model revision invalidates any pending reads.
  useEffect(()=>{
    if (!solve || !preview) { receive(undefined); return; }
    const controller=new AbortController();
    async function load(item:Preview) {
      try {
        const data=await readChoice(host,item,revision,selected,key,state,recorded,controller.signal);
        if (controller.signal.aborted) return;
        receive(data);
      } catch (error) {
        if (!controller.signal.aborted) receive({key,host,problem:message(error)});
      }
    }
    void load(preview);
    return ()=>controller.abort();
  },[host,solve,from,revision,selected,key,recorded]);

  const result = solve && loaded?.key===key && loaded.host===host ? loaded : undefined;
  const index = useMemo(()=> result?.view && geometry(result.view), [result?.view]);
  const base=result?.source;
  const menu=useMemo(()=>base && availableFor(base.view,base.basis),[base]);
  const item=menu?.find(row=>publicationKey(row)===choice?.quantity);
  const quantity=menu ? item ? publicationKey(item) : "" :
    choice?.reading && !quantities.some(([kind])=>kind===choice.quantity) ? "" : choice?.quantity;
  const rotations=choice?.rotations;
  const extra = useExtra(host,revision,base,quantity,rotations,recorded);
  const source = extra.source;
  const reading=choice?.reading;
  const refinement=choice?.refinement;
  const origin=choice?.origin;
  const array=quantity ? source?.arrays.get(quantity) : undefined;
  const requestedPlace=choice?.request?.key.id;
  const projection=useMemo(()=>{
    try {
      if (menu && reading && !item) throw Error("The chosen table quantity is missing from this solve.");
      if (!item || !array) return {};
      let ordinal=reading?.ordinal;
      if (reading && ordinal===undefined) {
        const matches=array.entries.filter(entry=>{
          const meta=entry.row.metadata;
          return drawingPlace(entry,array.names)===requestedPlace && (meta?.component ?? "")===reading.component &&
            (meta?.location ?? "")===reading.station && (entry.shown===reading.value || entry.si_shown===reading.value);
        });
        if (matches.length!==1) throw Error("The chosen table reading is missing or ambiguous. Select its exact row.");
        ordinal=matches[0].ordinal;
      }
      const group=refine(array,item,refinement,ordinal,origin);
      if (group.target && drawingPlace(group.target,array.names)!==requestedPlace) {
        throw Error("The chosen table row refers to another drawing location.");
      }
      return {group};
    } catch (error) {return {problem:message(error)};}
  },[menu,item,array,refinement,origin,reading,requestedPlace]);
  const group=projection.group;
  const overlays = useMemo(():{layers:Overlays; problem?:string}=>{
    if (!index) return {layers:{}};
    if (!source) return {layers:{}};
    try {
      const values=item ? group?.array : array;
      const spatial=values && values.place!=="case" && values.place!=="schedule";
      return {layers:{
        deformation:shape ? deformationAtPhase(index,buildDeformationOverlay(index,source,factor),phase ?? 1) : undefined,
        rotations:rotations ? buildRotationOverlay(index,source) : undefined,
        reactions:loads ? buildReactionOverlay(index,source) : undefined,
        colours:spatial ? buildResultColourOverlay(index,values,stations && !group?.selected.station ?
          "station" : "member",scale==="minimum" && !summarisesMembers(values,group) ? "maximum" : scale) : undefined,
      }};
    } catch (error) {
      return {layers:{},problem:message(error)};
    }
  },[index,item,group,array,rotations,source,factor,phase,shape,loads,stations,scale]);
  // Why: The person may choose another case or place before the followed row's array has arrived.
  const released=(from:Choice):Choice=>({...from,reading:undefined,refinement:from.refinement ?? group?.selected,
    origin:from.reading ? from.reading.row && from.reading.ordinal!==undefined ?
      {ordinal:from.reading.ordinal,row:from.reading.row} : group?.target : from.origin});
  const change = (next?:Choice)=>{
    setFactor(undefined); setPhase(undefined); choose(next);
  };
  // Why: Apply the instruction before a frame can combine the new selection with the previous solve.
  if (previous!==locate) {
    remember(locate);
    // Why: A rejected refresh can change previous, while Return from History can clear the active choice.
    const inspecting=previous?.recorded || (expected && expected.revision!==revision);
    const returning=inspecting && !locate?.recorded && locate?.source?.revision===revision;
    if (locate?.refresh && !returning) {
      // Why: The original request owns the camera and any later selection within an earlier solve.
      if (choice && expected && locate.source && sameSolve(locate.source,expected) && reading) {
        if (!locate.reading) choose(released(choice));
        else if (reading.ordinal!==undefined && reading.ordinal===locate.reading.ordinal) {
          choose({...choice,reading:{...reading,value:locate.reading.value}});
        }
      }
    } else if (locate?.source) {
      const {solve}=locate.source;
      // Why: A model input belongs to no case, so following it leaves the chosen case alone.
      const basis=locate.basis ? caseName(locate.basis) : choice?.solve===solve ? choice.basis : undefined;
      const colour=locate.reading && quantityKey(locate.reading.kind,!locate.basis);
      if (!recorded && !locate.recorded && choice?.solve===solve && basis===choice.basis) {
        if (!result?.view) retry(attempt+1);
        choose({...choice,quantity:colour ?? choice.quantity,refinement:undefined,origin:undefined,
          request:locate,reading:locate.reading});
      }
      else {
        if (recorded || locate.recorded) retry(attempt+1);
        change({solve,basis,quantity:colour ?? defaultQuantity,openedAt:revision,request:locate,reading:locate.reading});
      }
    } else if (!recorded && choice && solve && from===revision && !result?.problem) {
      // Why: Selecting a record elsewhere in the window keeps the exact quantity being read on the current model.
      choose({...released(choice),request:undefined,openedAt:revision});
    } else if (locate || request) change();
  }
  const active=!!expected || !!preview;
  return {
    active, pending:(!!solve && !result) || extra.pending,
    problem:mismatch || result?.problem || extra.problem || projection.problem || overlays.problem,
    menu,group,refine:refinement=>{if (choice) choose({...choice,refinement,origin:undefined,reading:undefined});},
    release:()=>{if (choice?.reading) choose(released(choice));},
    source, view:result?.view, index, available:result?.available ?? [], overlays:overlays.layers,
    choice:active && choice ? {...choice,quantity:quantity ?? ""} : undefined, show:(id:string)=>change({solve:id,quantity:defaultQuantity,openedAt:revision}),
    close:()=>change(), selectCase:(basis:string)=>{ if (choice) change({...released(choice),basis}); },
    colour:(quantity:string)=>{ if (choice) choose({...choice,quantity,refinement:undefined,origin:undefined,
      reading:quantity===choice.quantity ? choice.reading : undefined}); },
    rotate:(rotations:boolean)=>{ if (choice) choose({...choice,rotations}); },
    setFactor, setPhase, shape,setShape,loads,setLoads,stations,setStations,setScale,
  };
}
