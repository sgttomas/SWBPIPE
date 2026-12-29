import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { NativeModelView, SelectionKey } from "@swbpipe/app";
import type { Preview, ViewHost } from "./arraySource.js";
import { geometry, selectionKeys, type EntityKey } from "./geometry.js";
import { DrawTools, useDrawingTools } from "./DrawTools.js";
import { PipeViewport, type CanvasMenu, type Pointer } from "./PipeViewport.js";
import { ResultOverlayLegend } from "./ResultOverlayLegend.js";
import { linkedReading, useResultView, type Locate } from "./resultView.js";
import type { Drawing, ViewOptions } from "./display.js";
import { ViewportSizeWatch } from "./viewportSizeWatch.js";
import { ViewportOverflowBar, type ViewportBarGroup } from "./ViewportOverflowBar.js";
import { buildElementAxesView, type ElementAxesFrame } from "./elementAxes.js";
import { hideSelectionVisibility, revealSelection } from "./viewportSelection.js";
import { outsideRadii } from "./diameters.js";
import type { StandardView } from "./viewportCameraRule.js";

export type ViewProps = Readonly<{
  host:ViewHost;
  revision:number;
  previews:readonly Preview[];
  selected?:SelectionKey;
  // Why: Except for a units refresh, a fresh object requests navigation even when the key repeats.
  locate?:Locate;
  onReturnToModel?:()=>void;
  onSelect:(place:SelectionKey)=>void;
  menu?:(request:CanvasMenu)=>void;
}>;

type Open = Readonly<{revision:number;data?:NativeModelView;problem?:string}>;
const empty: ReadonlySet<EntityKey> = new Set();
const schematic: ReadonlyMap<EntityKey,number> = new Map();

export function Viewport(props:ViewProps) {
  const {host,revision}=props;
  const [open,receive]=useState<Open>();
  useEffect(()=>{
    let live=true;
    async function refresh() {
      try {
        const view=await host.send("read_model","{}",{model:revision}) as NativeModelView;
        if (view.revision!==revision || view.geometry.revision!==revision || !view.document?.records) {
          throw Error("The model and drawing revisions disagree.");
        }
        if (live) receive({revision,data:view});
      } catch (error) {
        if (live) receive({revision,problem:String(error).trim() || "Could not read the model geometry."});
      }
    }
    void refresh();
    return ()=>{live=false;};
  },[host,revision]);
  const pending = open?.revision!==revision;
  const problem = open?.problem;
  return <div className="drawing" aria-busy={pending}>
    {pending && <div className="figure-note">Reading geometry…</div>}
    {open?.data && <div className="drawing-frame" hidden={pending}>
      <Workspace {...props} open={open.data}/>
    </div>}
    {!pending && problem && <p role="alert">{problem}</p>}
  </div>;
}

function Workspace({open,host,revision,previews,selected,onSelect,menu,locate,onReturnToModel}: ViewProps & {open:NativeModelView}) {
  const drawing=useRef<Drawing|null>(null);
  const watch=useMemo(()=>new ViewportSizeWatch(),[]);
  const [grid,setGrid]=useState(true);
  const [labels,setLabels]=useState(true);
  const [ghost,setGhost]=useState(true);
  const [axes,setAxes]=useState<ElementAxesFrame|"">("");
  const [actual,setActual]=useState(false);
  const [projection,setProjection]=useState<{view:NativeModelView;radii?:ViewOptions["radii"];problem?:string}>();
  const [hidden,hide]=useState<ReadonlySet<EntityKey>>(empty);
  const [isolate,dim]=useState<ReadonlySet<EntityKey>|null>(null);
  const [inspected,inspect]=useState<{solve:string;request?:Locate;key:SelectionKey}>();
  const result=useResultView(host,revision,previews,locate,open.state);
  const suspended=result.active && !result.view;
  // Why: A record chosen in the open model has no place in an earlier solve.
  const live=!result.active || result.view?.current;
  const request=result.choice?.request ?? (locate?.source || !live ? undefined : locate);
  const openIndex=useMemo(()=>geometry(open),[open]);
  const index=result.index ?? openIndex;
  const source=result.view || open;
  const historical=result.view?.current===false ? result.view : undefined;
  const local=historical && inspected && inspected.solve===historical.solve && inspected.request===request ? inspected.key : undefined;
  const conflict=request && !suspended && !historical &&
    (selected?.kind!==request.key.kind || selected.id!==request.key.id);
  const focus=suspended || conflict ? undefined : historical ? local ?? request?.key : selected;
  const select=historical ? (key:SelectionKey)=>{
    // Why: Keep the earlier solve and its display choices, but release the table's original row.
    result.release();
    inspect({solve:historical.solve,request,key});
  } : onSelect;
  const tools=useDrawingTools(host,open,openIndex,drawing,onSelect,result.active);
  const drafting=!!tools.draft && !result.active;
  const selectedKeys=useMemo(()=>selectionKeys(index,focus),[index,focus]);
  const noSelection=selectedKeys.length===0;
  const diameter=actual && source===projection?.view ? projection : undefined;
  const radii=diameter?.radii ?? schematic;
  useEffect(()=>{
    if (suspended) return;
    if (!actual) {setProjection(undefined);return;}
    let live=true;
    async function resizePipes() {
      try {
        const radii=await outsideRadii(host,source,revision);
        if (!live) return;
        setProjection({view:source,radii});
      } catch (error) {
        if (live) setProjection({view:source,problem:String(error).trim() || "Could not read section diameters."});
      }
    }
    void resizePipes();
    return ()=>{live=false;};
  },[actual,host,source,revision,suspended]);
  const options=useMemo<ViewOptions>(()=>({grid,ghost,hidden,isolate,radii}),[grid,ghost,hidden,isolate,radii]);
  const overlays=useMemo(()=>({...result.overlays,
    axes:axes ? buildElementAxesView(index,source,axes) : undefined,
  }),[axes,index,source,result.overlays]);

  function click(point:Pointer, key?:SelectionKey) {
    if (drafting) void tools.point(point,key);
    else if (key) select(key);
  }
  function reveal() {
    // Why: A fitted reaction can fade its neighbours even when nothing is hidden or isolated.
    drawing.current?.leaveLoadProfile();
    hide(empty); dim(null);
  }

  const recorded=request?.recorded;
  const [visibilityOwner,resetVisibility]=useState({revision:source.revision,state:source.state,recorded});
  if (!suspended && (source.state!==visibilityOwner.state || source.revision!==visibilityOwner.revision || recorded!==visibilityOwner.recorded)) {
    resetVisibility({revision:source.revision,state:source.state,recorded});
    inspect(undefined);
    hide(empty);
    dim(null);
  }
  const located=useRef<Locate>(undefined);
  const missing=request && !suspended && !local && noSelection;
  const reading=missing || local ? undefined : linkedReading(result,focus);
  useLayoutEffect(()=>{
    if (!locate) {located.current=undefined;return;}
    if (!request || located.current===request || suspended || missing || open.revision!==revision) return;
    const visible=revealSelection(index,hidden,selectedKeys);
    if (visible!==hidden) hide(visible);
    const isolated=isolate && selectedKeys.some(key=>!isolate.has(key));
    if (isolated) dim(new Set([...isolate,...selectedKeys]));
    // Why: The renderer tests the projection against the mask it has applied.
    if (isolated || visible!==hidden) return;
    drawing.current?.locate(selectedKeys);
    located.current=request;
  },[locate,request,suspended,missing,open,revision,index,hidden,isolate,selectedKeys]);

  function toggleResults() {
    if (!result.active) {result.show(previews[0].solve);return;}
    result.close();
    onReturnToModel?.();
  }
  const groups:ViewportBarGroup[]=[
    {key:"view",label:"Standard views",heading:"Views",onCount:0,signature:"views",content:<>
      {(["iso","front","top","side"] as StandardView[]).map(view=>
        <button key={view} type="button" onClick={()=>drawing.current?.fitCamera(view)}>
          {view==="iso" ? "Iso" : view.charAt(0).toUpperCase()+view.slice(1)}
        </button>)}
    </>},
    {key:"display",label:"Drawing options",heading:"Display",onCount:Number(grid)+Number(labels),signature:"display",content:<>
      <button type="button" aria-pressed={grid} onClick={()=>setGrid(!grid)}>Grid</button>
      <button type="button" aria-pressed={labels} onClick={()=>setLabels(!labels)}>Labels</button>
    </>},
  ];
  const additional:ViewportBarGroup[]=[
    {key:"selection",label:"Visibility",heading:"Selection",signature:"selection",onCount:Number(!!isolate)+Number(!!hidden.size),
      content:<>
        <button type="button" disabled={noSelection} onClick={()=>drawing.current?.fitCamera(undefined,selectedKeys)}>Fit selection</button>
        <button type="button" disabled={noSelection} onClick={()=>hide(hideSelectionVisibility(hidden,selectedKeys))}>Hide</button>
        <button type="button" disabled={noSelection} onClick={()=>dim(new Set(selectedKeys))}>Isolate</button>
        <button type="button" onClick={reveal}>Show all</button>
      </>},
    {key:"diameter",label:"Pipe size",heading:"Pipe size",signature:"diameter",onCount:Number(actual),content:
      <button type="button" aria-pressed={actual} onClick={()=>setActual(!actual)}>Outside diameter</button>},
    {key:"axes",label:"Axes",heading:"Axes",signature:"axes",onCount:Number(!!axes),content:
      <select aria-label="Element axes" value={axes} onChange={e=>setAxes(e.target.value as ElementAxesFrame|"")}>
        <option value="">No member axes</option><option value="global">Global axes</option><option value="local">Local axes</option>
      </select>},
  ];
  return <>
    <div className="drawing-tools">
      <button type="button" className="draw-toggle" disabled={result.active || tools.busy}
        aria-pressed={drafting} onClick={tools.draft ? tools.close : tools.begin}>Draw</button>
      <button type="button" onClick={()=>drawing.current?.fitCamera()}>Fit</button>
      {(previews.length>0 || result.active) && <button type="button" aria-pressed={result.active} disabled={drafting}
        onClick={toggleResults}>
        {result.active ? "Return to model" : "Show results on model"}</button>}
      <ViewportOverflowBar label="Drawing controls" groups={groups} menuGroups={additional} watchSize={watch.watch}/>
    </div>
    {historical && <strong className="earlier-solve">{recorded ? "Recorded solve" : "Earlier solve"} · revision {source.revision} · read only</strong>}
    {tools.draft && result.active && <div className="earlier-solve">Drawing paused · Return to model to resume</div>}
    {missing && <div className="earlier-solve" role="alert">
      {conflict ? "The model selection disagrees with the requested location." :
        <>No drawing location for {request.key.kind.replaceAll("_"," ")} {request.key.id} in revision {source.revision}.</>}
    </div>}
    {!suspended && actual && !diameter?.radii && <div role="status" aria-busy={!diameter}>
      {diameter?.problem ? diameter.problem + " · Schematic drawing" : "Reading section diameters…"}
    </div>}
    {!suspended && overlays.axes && overlays.axes.withheld.size>0 && <div className="view-reasons">
      {[...overlays.axes.withheld].map(([id,reason])=><span key={id}>{id} · {reason}</span>)}
    </div>}
    <div className="drawing-content">
      {suspended && <div className="figure"><div className="figure-note">
        {result.pending ? "Reading solved geometry…" : "Solved drawing unavailable"}
      </div></div>}
      <PipeViewport index={index} suspended={suspended} options={options} selected={focus} labels={labels}
        overlays={overlays} reading={reading} watch={watch} drawing={drawing} onPoint={click}
        onSelect={key=>drafting && key.kind==="node" ? tools.edit(tools.placing,key.id) : select(key)}
        menu={historical || suspended || tools.draft ? undefined : menu}/>
      {drafting && <DrawTools tools={tools} view={open}/>}
      <ResultOverlayLegend view={result} previews={previews} selected={noSelection ? undefined : focus}
        missing={missing} reading={reading}
        fitLoads={(id,vectors)=>drawing.current?.fitLoads(id,vectors)}
        select={select} ghost={ghost} onGhost={setGhost}/>
    </div>
  </>;
}
