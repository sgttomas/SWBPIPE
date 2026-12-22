import { useId, useState, type ReactNode } from "react";
import type { SelectionKey, ViewReading } from "@swbpipe/app";
import { caseName, displacementKinds, reactionKind, shown, type Preview, type Sources, type VectorComponent } from "./arraySource.js";
import { DeflectedShapeControls, deflectionLabel } from "./DeflectedShapeControls.js";
import { field, unitless, type Vec3 } from "./geometry.js";
import { forceAxes, momentAxes, type ReactionOverlay } from "./reactionOverlay.js";
import { quantities, type Colours, type ColourScale } from "./resultColourOverlay.js";
import type { ResultView } from "./resultView.js";

export function Readout({label,children}: {label:string; children:ReactNode}) {
  const id = useId();
  return <div className="view-reading">
    <span id={id}>{label}</span>
    <output aria-labelledby={id}>{children}</output>
  </div>;
}

function Source({entry}: {entry:ViewReading}) {
  const { row } = entry;
  return <li>
    <strong>{row.metadata?.component || row.kind}</strong> · {entry.shown===null ? "Unavailable" : entry.shown}
    <div>{row.entity_ref} · {caseName(row.basis_ref)}</div>
    <code>{row.id}</code>
    {row.metadata && <p>{row.metadata.location} · {row.metadata.coordinate_system} · {row.metadata.basis}
      <br/>{row.metadata.sign_convention}</p>}
    {row.source_result_refs?.map(ref=><code key={ref}>{ref}</code>)}
  </li>;
}

function Components({names,items=[]}: {names:readonly string[];items?:readonly VectorComponent[]}) {
  const [si,setSI] = useState(false);
  return <>
    {names.map(key=>{
      const component = items.find(value=>value.key===key);
      return <Readout key={key} label={"3D "+key}>{component ? shown(component,si) : "Unavailable"}</Readout>;
    })}
    <details>
      <summary>Component sources</summary>
      <label><input type="checkbox" checked={si} onChange={event=>setSI(event.target.checked)}/>SI values</label>
      <ul>{items.map(c=><Source key={c.reading.row.id} entry={c.reading}/>)}</ul>
    </details>
  </>;
}

function Places({label,ids,at,choose}: {label:string;ids:readonly string[];at:string;choose:(id:string)=>void}) {
  return <label>{label}
    <select aria-label={label} value={at} onChange={e=>choose(e.target.value)}>
      {ids.map(id=><option key={id} value={id}>{id}</option>)}
    </select>
  </label>;
}

function selectedPlace(selected:SelectionKey|undefined,kind:string,places:string[],fallback:string|undefined) {
  if (!selected) return fallback;
  return selected.kind===kind && places.includes(selected.id) ? selected.id : fallback;
}

type FitLoads = (support:string, directions:readonly Vec3[])=>void;

function Reactions({source,reactions,selected,select,fitLoads}: {
  source:Sources;reactions:ReactionOverlay;selected?:SelectionKey;select:(key:SelectionKey)=>void;
  fitLoads?:FitLoads;
}) {
  const supports=[...reactions.readings.keys()];
  const id=selectedPlace(selected,"support",supports,supports[0]);
  if (!id) return null;
  const support=reactions.readings.get(id)!;
  const locked=support.participation==="locked";
  const arrows=[reactions.forces.get(id),reactions.moments.get(id)]
    .flatMap(vector=>vector?.displayLength ? [vector.direction] : []);
  return <div className="view-components">
    <strong>Support on pipe · global axes</strong>
    <Places label="Drawing support" ids={supports} at={id} choose={id=>select({kind:"support",id})}/>
    <Readout label="Reaction node">{support.node}</Readout>
    {fitLoads && arrows.length>0 && <button type="button" onClick={()=>fitLoads(id,arrows)}
      title="Turn the view to see the load arrows at this support in profile">Fit load arrows</button>}
    {support.participation==="left_out" ? <span>Left out of this case</span> : <>
      {locked && <p>Locked in this case</p>}
      <Components key={id} names={[...forceAxes,...momentAxes]} items={[...support.components.values()]}/>
      <p>{source.arrays.get(reactionKind)?.sign}</p>
      <p>{vectorNote("Force",reactions.forces.get(id))} · {vectorNote("Moment",reactions.moments.get(id))}</p>
    </>}
  </div>;
}

function ColourKey({colours}: {colours:Colours}) {
  const {highest,scale}=colours;
  if (!highest) return <p>No readings of this quantity</p>;
  const lowest=colours.lowest!;
  if (scale !== "absolute") return <>
    <div className={highest.row.value===lowest.row.value ? "colour-scale uniform" : "colour-scale"}/>
    <Readout label="Colour minimum">{lowest.shown}</Readout>
    <Readout label="Colour minimum at">{lowest.row.entity_ref}</Readout>
    <Readout label="Colour maximum">{highest.shown}</Readout>
    <Readout label="Colour maximum at">{highest.row.entity_ref}</Readout>
    <details><summary>Range sources</summary><ul>
      <Source entry={lowest}/>
      {highest!==lowest && <Source entry={highest}/>}
    </ul></details>
  </>;
  return <>
    <div className="colour-scale"/>
    <div className="scale-labels"><span>0 {colours.unit}</span><span>|{highest.shown}|</span></div>
    <p>Absolute values on the original geometry · {colours.resolution==="member" ? "peak at each place" : "stations along each member"}</p>
    <Readout label="Colour peak at">{highest.row.entity_ref}</Readout>
    <details><summary>Peak source</summary><ul><Source entry={highest}/></ul></details>
    {colours.signGapIntervalCount>0 && <p>Gaps between stations of opposing or uncertain sign</p>}
  </>;
}

function methodName(method?:string) {
  switch (method) {
    case "algebraic": return "Linear combination";
    case "absolute": return "Absolute sum";
    case "srss": return "Square root of the sum of squares (SRSS)";
    default: return "Combination method unavailable";
  }
}

function BasisTerms({source}: {source:Sources}) {
  const {ref_type,ref_id}=source.basis;
  switch (ref_type) {
    case "envelope": return <>
      <strong>Envelope</strong>
      <p>Different cases can govern each component.</p>
    </>;
    case "combination": break;
    default: return null;
  }
  // Why: Unsigned combinations have terms even when there is no vector to draw.
  const rows=source.view.document.records;
  const combination=rows.find(row=>row.kind==="combination" && row.id===ref_id);
  const method=field(combination,"method");
  const terms=rows.filter(row=>row.kind==="term" && field(row,"combination")===ref_id);
  return <>
    <strong>{methodName(method)}</strong>
    {!terms.length && <p>No terms supplied</p>}
    {terms.map(row=><p key={row.id}>
      {unitless(row,"factor") ?? "Factor unavailable"} × {field(row,"operand") || "Operand unavailable"}
    </p>)}
  </>;
}

function Readings({source,overlays,selected,select,fitLoads}: {
  source:Sources;overlays:ResultView["overlays"];selected?:SelectionKey;select:(key:SelectionKey)=>void;
  fitLoads?:FitLoads;
}) {
  const {deformation,reactions,colours,rotations}=overlays;
  const nodes = [...(deformation?.readings.keys() ?? rotations?.readings.keys() ?? [])];
  const node = selectedPlace(selected,"node",nodes,nodes.at(-1));
  return <>
    {colours && <div className="drawing-key">
      <strong>{colours.label} · {caseName(source.basis)}</strong>
      <ColourKey colours={colours}/>
    </div>}
    {node ? <>
    {deformation && <div className="view-components">
      <strong>Displacement · global axes</strong>
      <Places label="Drawing node" ids={nodes} at={node} choose={id=>select({kind:"node",id})}/>
      <Components key={node} names={["UX","UY","UZ"]} items={deformation.readings.get(node)}/>
      <p>{deflectionLabel(deformation,caseName(source.basis))}</p>
      {displacementKinds.map(kind=>source.arrays.get(kind)?.sign).filter(Boolean).join(" ")}
    </div>}
    {rotations && <div className="view-components">
      <strong>Rotation · right-hand axes</strong>
      {!deformation && <Places label="Drawing node" ids={nodes} at={node} choose={id=>select({kind:"node",id})}/>}
      <Components names={["RX","RY","RZ"]} items={rotations.readings.get(node)}/>
    </div>}
    </> : null}
    {reactions && <Reactions source={source} reactions={reactions} selected={selected} select={select} fitLoads={fitLoads}/>}
    <details><summary>Solve and basis</summary>
      <p>Revision {source.view.revision} · {source.view.solve}</p>
      <code>{source.view.state}</code>
      <BasisTerms source={source}/>
      {[...source.arrays].map(([kind,array])=><p key={kind}>{array.quantity}
        {source.basis.ref_type==="load_case" && <> · {array.combine.replaceAll("_"," ")}</>} · {array.entries.length} readings</p>)}
    </details>
  </>;
}

function vectorNote(label:string,vector?:{displayLength:number}) {
  if (!vector) return label + " has no complete signed vector";
  if (!vector.displayLength) return label + " is zero";
  return label==="Force" ? "Single arrow for force" : "Double arrow for moment";
}

export function ResultOverlayLegend({view,previews,ghost,onGhost,select,selected,fitLoads,missing}: {
  view:ResultView;previews:readonly Preview[];ghost:boolean;onGhost:(on:boolean)=>void;missing?:boolean;
  select:(key:SelectionKey)=>void;selected?:SelectionKey;
  fitLoads?:FitLoads;
}) {
  const {choice,source,overlays} = view;
  if (!choice) return null;
  const quantity=source?.arrays.get(choice.quantity);
  const member=quantity?.place==="member";
  const current=view.view?.current;
  const request=choice.request;
  const reading = !missing && source && request?.basis && selected
    && request.key.kind === selected.kind && request.key.id === selected.id
    && caseName(source.basis) === caseName(request.basis) ? request.reading : undefined;
  return <div className="view-legend" aria-label="Results on model" aria-busy={view.pending}>
    <Readout label="Drawing results">{view.pending ? "Loading" : view.problem || missing ? "Unavailable"
      : current ? "Current revision" : "Earlier revision"}</Readout>
    {reading && <div className="linked-reading"
      title={[selected?.id, reading.quantity, reading.component, reading.station, reading.frame].filter(Boolean).join(" · ")}>
      <Readout label="Table reading">{reading.value}</Readout>
      <strong>{selected?.id} · {reading.quantity}{selected?.kind === "support" && " · " + reading.component}</strong>
    </div>}
    <label>Solve
      <select aria-label="Drawing solve" value={choice.solve} onChange={e=>view.show(e.target.value)}>
        {!previews.some(p=>p.solve===choice.solve) && <option disabled value={choice.solve}>
          Unavailable · {choice.solve}
        </option>}
        {previews.map(p=><option key={p.solve} value={p.solve}>Revision {p.revision} · {p.name || p.solve}</option>)}
      </select>
    </label>
    {view.problem && <p role="alert">{view.problem}</p>}
    {source && <>
      <Places label="Drawing case" ids={view.available.map(caseName)} at={caseName(source.basis)} choose={view.selectCase}/>
      <label>Colour by
        <select aria-label="Colour by" value={choice.quantity} onChange={e=>view.colour(e.target.value)}>
          <option value="">No colouring</option>
          {quantities.map(([kind,label])=><option key={kind} value={kind}>{label}</option>)}
        </select>
      </label>
      {quantity?.combine==="signed_component" && overlays.colours && <label>Colour scale
        <select aria-label="Colour scale" value={overlays.colours.scale}
          onChange={event=>view.setScale(event.currentTarget.value as ColourScale)}>
          <option value="absolute">Absolute values</option>
          <option value="maximum">{member ? "Highest per member" :
            source.basis.ref_type==="load_case" ? "Signed values" : "Component values"}</option>
          {member && <option value="minimum">Lowest per member</option>}
        </select>
      </label>}
      {!missing && <Readings source={source} overlays={overlays} selected={selected} select={select} fitLoads={fitLoads}/>}
      <fieldset>
        <legend>Display</legend>
        {member && overlays.colours?.scale==="absolute" &&
          <label><input type="checkbox" checked={view.stations} onChange={e=>view.setStations(e.target.checked)}/>Show stations</label>}
        <label><input type="checkbox" checked={view.loads} onChange={e=>view.setLoads(e.target.checked)}/>Support loads</label>
        <label><input type="checkbox" checked={!!choice.rotations} onChange={e=>view.rotate(e.target.checked)}/>Nodal rotations</label>
        <label><input type="checkbox" checked={view.shape} onChange={e=>view.setShape(e.target.checked)}/>Displaced shape</label>
        {overlays.deformation && <DeflectedShapeControls deformation={overlays.deformation}
          onFactorChange={view.setFactor} onPhaseChange={view.setPhase} ghost={ghost} onGhostChange={onGhost}/>}
      </fieldset>
    </>}
  </div>;
}
