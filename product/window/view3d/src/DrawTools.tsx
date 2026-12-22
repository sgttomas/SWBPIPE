import { useEffect, useLayoutEffect, useRef, useState, type MutableRefObject } from "react";
import type { NativeModelView, SelectionKey } from "@swbpipe/app";
import { directions, type ViewHost } from "./arraySource.js";
import { commitDrawing, convertPoint, enteredPoint, fieldsFor, nameOf, runs, supports, type PointName, type RouteDraft } from "./routeDraft.js";
import { applicableRoutingAxes, constrainRoutingPoint, routingPlaneDefinition, RoutingPlacementGate,
  type RoutingAxisConstraint, type RoutingPlane } from "./viewportRouting.js";
import type { GeometryIndex, Vec3 } from "./geometry.js";
import type { Drawing } from "./display.js";
import type { Pointer } from "./PipeViewport.js";

const zero = {x:0,y:0,z:0};

export function useDrawingTools(host:ViewHost, view:NativeModelView, index:GeometryIndex,
  drawing:MutableRefObject<Drawing|null>, complete:(key:SelectionKey)=>void, paused=false) {
  const [state,write] = useState<{revision:number;data:RouteDraft}>();
  const [plane,setPlane] = useState<RoutingPlane>("XY");
  const [axis,setAxis] = useState<RoutingAxisConstraint>("Free");
  const [placing,place] = useState<PointName>("start");
  const [problem,report] = useState("");
  const [busy,wait] = useState(false);
  const gate = useRef(new RoutingPlacementGate()).current;
  const revision = view.revision;
  const draft = state && state.revision===revision ? state.data : undefined;

  function update(data?:RouteDraft) {
    gate.invalidate();
    report("");
    write(data ? {data,revision} : undefined);
  }
  function edit(key:string,value:string) {
    if (!draft) return;
    if (busy) return;
    switch (key) {
      case "kind":
        place("start");
        update({kind:value});
        return;
      case "start":
        if (value && !supports.includes(draft.kind)) place("end");
    }
    update({...draft,[key]:value});
  }
  useEffect(()=>()=>{gate.invalidate();},[gate,revision]);
  useLayoutEffect(()=>{if (paused) gate.invalidate();},[gate,paused]);
  function begin() {
    place("start");
    setAxis("Free");
    update({kind:"pipe"});
  }
  async function anchor(data:RouteDraft):Promise<Vec3> {
    if (placing==="start") return zero;
    if (data.start) {
      const node=index.nodes.find(node=>node.id===data.start);
      if (!node) throw Error("No position for node "+data.start+".");
      return node.position;
    }
    const {point,unit}=enteredPoint(data,"start");
    return unit==="m" ? point : convertPoint(host,revision,point,"m",unit);
  }
  async function point(event:Pointer,key?:SelectionKey) {
    const view=drawing.current;
    if (!view) return;
    if (!draft) return;
    if (busy) return;
    if (key && key.kind==="node") {edit(placing,key.id);return;}
    const id=gate.invalidate();
    const unit=draft[placing+"_unit"] || "m";
    try {
      const base = await anchor(draft);
      if (!gate.isCurrent(id) || drawing.current!==view) return;
      const {normal,fixedValue}=routingPlaneDefinition(plane,base);
      const hit=view.resource.projectToAuthoredPlane(event,normal,fixedValue);
      if (!hit) {report("Choose a drawing plane facing the camera.");return;}
      const captured=constrainRoutingPoint(hit,base,plane,axis);
      const values = await convertPoint(host,revision,captured,unit);
      if (!gate.isCurrent(id) || drawing.current!==view) return;
      const next = {...draft,[placing]:"",[placing+"_unit"]:unit};
      for (const a of directions) next[placing+"_"+a] = String(values[a]);
      update(next);
      if (placing==="start" && !supports.includes(draft.kind)) place("end");
    } catch (error) {
      if (gate.isCurrent(id) && drawing.current===view) report(String(error));
    }
  }
  async function commit() {
    if (!draft) return;
    if (busy) return;
    wait(true);
    gate.invalidate();
    report("");
    try {
      const edit = await commitDrawing(host,view,draft);
      update();
      complete(edit.target);
    } catch (error) {
      report(error instanceof Error ? error.message : String(error));
    } finally { wait(false); }
  }
  return {draft,edit,begin,close:()=>update(),commit,problem,busy,point,plane,axis,placing,
    place:(at:PointName)=>{gate.invalidate();place(at);},
    changePlane:(next:RoutingPlane)=>{gate.invalidate();setPlane(next);setAxis("Free");},
    changeAxis:(next:RoutingAxisConstraint)=>{gate.invalidate();setAxis(next);}};
}
type Tools = ReturnType<typeof useDrawingTools>;

export function DrawTools({tools,view}: {tools:Tools;view:NativeModelView}) {
  const {draft,edit,placing}=tools;
  if (!draft) return null;
  const support=supports.includes(draft.kind);
  const ids=(kind:string)=>view.document.records.filter(item=>item.kind===kind).map(item=>item.id);
  const field=(name:string,label:string,choices?:readonly string[],hint?:string)=>
    <label key={name}>{label}
      {choices ? <select aria-label={"Draw "+label} value={draft[name] ?? ""} onChange={e=>edit(name,e.target.value)}>
        <option value="">{hint || "Choose…"}</option>
        {choices.map(id=><option key={id} value={id}>{id}</option>)}
      </select> : <input aria-label={"Draw "+label} value={draft[name] ?? ""} placeholder={hint}
        onChange={e=>edit(name,e.target.value)}/>}
    </label>;
  function endpoint(name:PointName) {
    const label=name==="start" ? "Start" : "End";
    return <fieldset>
      <legend><button type="button" aria-pressed={placing===name} onClick={()=>tools.place(name)}>Pick {name}</button></legend>
      {field(name,label+" node",ids("node"),"New point")}
      {!draft![name] && <>
        {field(name+"_id",label+" ID")}
        {directions.map(axis=>field(name+"_"+axis,label+" "+axis.toUpperCase()))}
        {field(name+"_unit",label+" unit",["m","mm","in","ft"])}
      </>}
    </fieldset>;
  }
  return <form className="view-legend draw-tools" aria-label="Draw in model"
    onSubmit={event=>{event.preventDefault();void tools.commit();}} aria-busy={tools.busy}>
    <div className="draw-fields">
      <fieldset disabled={tools.busy}>
        <legend>Draw in model</legend>
        <label>Kind<select aria-label="Draw kind" value={draft.kind} onChange={e=>edit("kind",e.target.value)}>
          <optgroup label="Run">{runs.map(kind=><option key={kind} value={kind}>{nameOf(kind)}</option>)}</optgroup>
          <optgroup label="Support">{supports.map(kind=><option key={kind} value={kind}>{nameOf(kind)}</option>)}</optgroup>
        </select></label>
        {field("id",support ? "Support ID" : "Element ID")}
        <p>Pick a node or click the plane to set the {placing} point. Picks use metres unless you choose a unit. Coordinates are absolute.</p>
        <label>Plane<select aria-label="Drawing plane" value={tools.plane}
          onChange={e=>tools.changePlane(e.target.value as RoutingPlane)}>
          {["XY","XZ","YZ"].map(p=><option key={p}>{p}</option>)}
        </select></label>
        <label>Constrain<select aria-label="Drawing axis" value={tools.axis}
          onChange={e=>tools.changeAxis(e.target.value as RoutingAxisConstraint)}>
          {applicableRoutingAxes(tools.plane).map(axis=><option key={axis}>{axis}</option>)}
        </select></label>
        {endpoint("start")}
        {support ? field("restraints","Restraints",undefined,"UX UY UZ RX RY RZ") : <>
          {endpoint("end")}
          {draft.kind==="expansion_joint" && field("replaces_span","Replaced span ID")}
          {["valve","flange"].includes(draft.kind) && field("use_pipe_section","Use pipe section",["true","false"])}
          {field("material","Material",ids("material"))}
          {field("section","Section",ids("section"))}
          {field("local_y","Local Y",undefined,"x y z")}
        </>}
        {fieldsFor(draft.kind).map(({key,form,options})=>field(key,nameOf(key),
          key==="branch_node" ? ids("node") : options,form==="measure" ? "value unit" : undefined))}
      </fieldset>
    </div>
    {tools.problem && <p role="alert">{tools.problem}</p>}
    <div className="draw-actions">
      <button type="submit" disabled={tools.busy}>{support ? "Place support" : "Draw element"}</button>
      <button type="button" disabled={tools.busy} onClick={tools.close}>Cancel drawing</button>
    </div>
  </form>;
}
