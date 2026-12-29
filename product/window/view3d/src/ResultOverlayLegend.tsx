import { useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { NativeRecord, SelectionKey, ViewReading } from "@swbpipe/app";
import { caseName, displacementKinds, reactionKind, shown, type Preview, type Sources, type VectorComponent } from "./arraySource.js";
import { DeflectedShapeControls, deflectionLabel } from "./DeflectedShapeControls.js";
import { field, unitless, type Vec3 } from "./geometry.js";
import { forceAxes, momentAxes, type ReactionOverlay } from "./reactionOverlay.js";
import { drawingPlace, hasSignedScale, quantities, stationName, type Colours, type ColourScale } from "./resultColourOverlay.js";
import { StateMark } from "./SupportMarks.js";
import { publicationKey, summarisesMembers, type Group } from "./resultGroups.js";
import type { LinkedReading, ResultView } from "./resultView.js";

export function Readout({label,children}: {label:string; children:ReactNode}) {
  const id = useId();
  return <div className="view-reading">
    <span id={id}>{label}</span>
    <output aria-labelledby={id}>{children}</output>
  </div>;
}

function SourceLinks({row}: Pick<ViewReading,"row">) {
  const refs=row.source_result_refs ?? [];
  const envelope=row.basis_ref?.ref_type==="envelope" || row.metadata?.basis==="explicit_user_range_envelope" ||
    row.metadata?.sign_convention.includes(" mode-selected source result");
  if (!refs.length) {
    if (envelope) return <p>Governing source unavailable</p>;
    return row.basis_ref?.ref_type==="combination" ? <p>Source rows unavailable</p> : null;
  }
  // Why: IF-04 can link every envelope candidate without identifying the winner.
  return <>
    {envelope ? (refs.length>1 ? "Candidate rows · Governing source unavailable" : "Reported envelope source") :
      refs.length===1 ? "Reported source row" : "Reported source rows"}
    {refs.map((ref,i)=><code key={i}>{ref}</code>)}
  </>;
}

function Source({entry}: {entry:ViewReading}) {
  const { row } = entry;
  return <li>
    <strong>{row.metadata?.component || row.kind}</strong> · {entry.shown===null ? "Unavailable" : entry.shown}
    <div>{row.entity_ref} · {row.basis_ref ? caseName(row.basis_ref) : "Model input"} · Row {entry.ordinal}</div>
    <code>{row.id}</code>
    {row.metadata && <p>{row.metadata.location} · {row.metadata.coordinate_system} · {row.metadata.basis}
      <br/>{row.metadata.sign_convention}</p>}
    <SourceLinks row={row}/>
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
  const anchor=useRef<{field:HTMLSelectElement; top:number} | null>(null);
  useLayoutEffect(()=>{
    // Why: The reading above this picker can grow when a newly selected place has no matching value.
    const last=anchor.current;
    anchor.current=null;
    if (!last) return;
    const panel=last.field.closest(".view-legend");
    if (panel) panel.scrollTop+=last.field.getBoundingClientRect().top-last.top;
  });
  return <label>{label}
    <select aria-label={label} value={at} onChange={e=>{
      const field=e.currentTarget;
      anchor.current={field,top:field.getBoundingClientRect().top};
      choose(field.value);
    }}>
      {ids.map(id=><option key={id} value={id}>{id}</option>)}
    </select>
  </label>;
}

type FitLoads = (support:string, directions:readonly Vec3[])=>void;

function Reactions({source,reactions,selected,select,fitLoads}: {
  source:Sources;reactions:ReactionOverlay;selected?:SelectionKey;select:(key:SelectionKey)=>void;
  fitLoads?:FitLoads;
}) {
  const supports=[...reactions.readings.keys()];
  const id=selected?.kind==="support" ? selected.id : supports[0];
  const support=reactions.readings.get(id);
  if (!support) return null;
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
      {!locked && support.state && <Readout label="Support state"><StateMark state={support.state}/> {support.state}</Readout>}
      <Components key={id} names={[...forceAxes,...momentAxes]} items={[...support.components.values()]}/>
      <p>{source.arrays.get(reactionKind)?.sign}</p>
      <p>{vectorNote("Force",reactions.forces.get(id))} · {vectorNote("Moment",reactions.moments.get(id))}</p>
    </>}
  </div>;
}

function ColourKey({colours,group}: {colours:Colours;group?:Group}) {
  const {highest,scale}=colours;
  const station=group?.selected.station;
  const names=group?.array.names;
  if (!highest) return <p>No readings of this quantity</p>;
  if (colours.states) return <div className="support-states">
    {[...new Set(colours.states.values())].map(state=><span key={state}><StateMark state={state}/> {state}</span>)}
  </div>;
  const lowest=colours.lowest!;
  if (scale !== "absolute") return <>
    {station && <p>Values at {stationName(station)}</p>}
    <div className={highest.row.value===lowest.row.value ? "colour-scale uniform" : "colour-scale"}/>
    <Readout label="Colour minimum">{lowest.shown}</Readout>
    <Readout label="Colour minimum at">{drawingPlace(lowest,names)}</Readout>
    <Readout label="Colour maximum">{highest.shown}</Readout>
    <Readout label="Colour maximum at">{drawingPlace(highest,names)}</Readout>
    <details><summary>Range sources</summary><ul>
      <Source entry={lowest}/>
      {highest!==lowest && <Source entry={highest}/>}
    </ul></details>
  </>;
  return <>
    <div className="colour-scale"/>
    <div className="scale-labels"><span>0 {colours.unit}</span><span>|{highest.shown}|</span></div>
    <p>Absolute values on the original geometry · {station ? stationName(station) :
      colours.resolution==="member" ? "peak at each place" : "stations along each member"}</p>
    <Readout label="Colour peak at">{drawingPlace(highest,names)}</Readout>
    <details><summary>Peak source</summary><ul><Source entry={highest}/></ul></details>
    {colours.signGapIntervalCount>0 && <p>Gaps between stations of opposing or uncertain sign</p>}
  </>;
}

const labels=new Map(quantities.map(([kind,name])=>[kind,name]));

function QuantityControls({view}:{view:ResultView}) {
  const {menu,group}=view;
  return <>
    <label className="quantity-picker">Colour by
      <select aria-label="Colour by" value={view.choice?.quantity} onChange={e=>view.colour(e.target.value)}>
        <option value="">No colouring</option>
        {menu ? [...new Set(menu.map(item=>item.basis ? item.place : "model"))].map(place=>
          <optgroup key={place} label={place==="model" ? "Model inputs" : place==="case" ? "Case readings" :
            place[0].toUpperCase()+place.slice(1)}>
            {menu.filter(item=>(item.basis ? item.place : "model")===place).map(item=>
              <option key={publicationKey(item)} value={publicationKey(item)}>
                {item.basis ? labels.get(item.kind) ?? item.quantity : item.quantity}
              </option>)}
          </optgroup>) : quantities.map(([kind,label])=><option key={kind} value={kind}>{label}</option>)}
      </select>
    </label>
    {group?.options.map(({field,values,value})=><label key={field}>
      {field[0].toUpperCase()+field.slice(1)}
      <select aria-label={"Colour "+field} value={value}
        onChange={e=>view.refine({...group.selected,[field]:e.target.value})}>
        {values.map(option=><option key={option} value={option}>{field==="station" && !option ? "All stations" :
          option ? (field==="reading" ? option : stationName(option)) : "Unstated"}</option>)}
      </select>
    </label>)}
  </>;
}

function GroupKey({group,selected,colours}:{group:Group;selected?:SelectionKey;colours?:Colours}) {
  const {item,array,target,followed}=group;
  const {entries}=array;
  const nonSpatial=item.place==="case" || item.place==="schedule";
  if (!colours && !nonSpatial) return null;
  const linked=followed && drawingPlace(followed,array.names)===selected?.id ? followed : undefined;
  const location=selected && colours && (linked ?? colours.readings.get(selected.id) ??
    entries.find(entry=>drawingPlace(entry,array.names)===selected.id));
  const row=location ?? target ?? (colours?.states ? entries.find(entry=>entry.row.value!==null) : colours?.highest) ?? entries[0];
  if (!row) return <p>No readings of this quantity</p>;
  const {metadata:meta,entity_ref:id}=row.row;
  const state=colours?.states?.get(id);
  const member=drawingPlace(row,array.names);
  const {section,dimension}=group.selected;
  const peakSource=row===colours?.highest || (colours?.scale!=="absolute" && row===colours?.lowest);
  const sign=!item.basis || item.basis.ref_type==="load_case" || !meta ? array.sign : meta.sign_convention;
  const summary=nonSpatial ? "Case sources" : "Reading source";
  return <div className="drawing-key" data-kind={item.kind} data-place={item.place}
    data-ordinal={row.ordinal} data-id={row.row.id}>
    <strong>{item.quantity} · {item.basis ? caseName(item.basis) : "Model input"}</strong>
    {colours && <ColourKey colours={colours} group={group}/>}
    <p className="value-basis">{[dimension,meta?.coordinate_system || item.axes,meta?.component,
      section==="not_applicable" ? "" : section].filter(Boolean).join(" · ").replaceAll("_"," ")}</p>
    {selected && colours && !location && <p>No reading at {selected.id} for this choice</p>}
    <Readout label="Drawing value">{row.shown ?? "Unavailable"}</Readout>
    {state && <Readout label="Drawing state">{state}</Readout>}
    <Readout label="Drawing entity">{id}</Readout>
    {meta && <Readout label="Drawing location">{meta.location}</Readout>}
    {member!==id && <Readout label="Drawing member">{member}</Readout>}
    <p className="value-basis">{sign}</p>
    {nonSpatial || colours?.states || !peakSource ?
      <details><summary>{summary}</summary>
        <ul>{(nonSpatial ? entries : [row]).map(entry=><Source key={entry.ordinal} entry={entry}/>)}</ul>
      </details> : null}
  </div>;
}

function methodName(method?:string) {
  switch (method) {
    case "algebraic": return "Linear combination";
    case "absolute": return "Absolute sum";
    case "srss": return "Square root of the sum of squares (SRSS)";
    default: return "Combination method unavailable";
  }
}

function formation(records:readonly NativeRecord[], root:string) {
  const byId=new Map(records.map(row=>[row.id,row]));
  const terms=new Map<string,NativeRecord[]>();
  for (const row of records) {
    if (row.kind!=="term") continue;
    const owner=field(row,"combination");
    if (!owner) continue;
    if (!terms.has(owner)) terms.set(owner,[]);
    terms.get(owner)!.push(row);
  }
  // Why: Shared operands can have different factors at each use but need only one definition.
  const pending=new Set([root]);
  const groups=[];
  for (const id of pending) {
    const record=byId.get(id);
    if (record?.kind!=="combination" && record?.kind!=="envelope") {
      groups.push(<p key={id}>{id} · Definition unavailable</p>);
      continue;
    }
    const envelope=record.kind==="envelope";
    const operands=record.fields.operands?.entered?.value;
    const inputs=envelope ? (Array.isArray(operands) ? operands : []).map(value=>({
      operand:typeof value==="string" ? value : undefined, factor:undefined,
    })) : (terms.get(id) ?? []).map(row=>({operand:field(row,"operand"),factor:unitless(row,"factor")}));
    for (const {operand} of inputs) {
      if (operand && byId.get(operand)?.kind!=="case") pending.add(operand);
    }
    const method=field(record,"method");
    groups.push(<fieldset key={id}>
      <legend>{id}</legend>
      <strong>{envelope ? "Envelope" : methodName(method)}</strong>
      {envelope && <p>Different cases can govern each component.</p>}
      {method==="algebraic" && <p>Factors multiply signed components before addition.</p>}
      {(method==="absolute" || method==="srss") && <p>Unsigned components have no direction.</p>}
      {!inputs.length && <p>{envelope ? "No operands supplied" : "No terms supplied"}</p>}
      {inputs.map(({operand,factor},i)=><p key={i}>
        {!envelope && <>{factor ?? "Factor unavailable"} × </>}{operand || "Operand unavailable"}
      </p>)}
    </fieldset>);
  }
  return groups;
}

function BasisTerms({source}: {source:Sources}) {
  const {ref_type,ref_id}=source.basis;
  const records=source.view.document.records;
  const groups=useMemo(()=>ref_type==="combination" || ref_type==="envelope" ? formation(records,ref_id) : null,
    [records,ref_type,ref_id]);
  return groups && <>
    <p>Unsigned inputs or different governing sources do not establish a simultaneous load or displaced shape.</p>
    {groups}
  </>;
}

function Readings({source,overlays,selected,select,fitLoads,group}: {
  group?:Group;
  source:Sources;overlays:ResultView["overlays"];selected?:SelectionKey;select:(key:SelectionKey)=>void;
  fitLoads?:FitLoads;
}) {
  const {deformation,reactions,colours,rotations}=overlays;
  const places = new Set(deformation?.readings.keys());
  for (const id of rotations?.readings.keys() ?? []) places.add(id);
  // Why: A row of another quantity can name a node with no displacement or rotation entries.
  if (selected?.kind==="node") places.add(selected.id);
  const nodes = [...places];
  const node = selected?.kind==="node" ? selected.id : nodes.at(-1);
  return <>
    {group ? <GroupKey group={group} selected={selected} colours={colours}/> : colours && <div className="drawing-key">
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

export function ResultOverlayLegend({view,previews,ghost,onGhost,select,selected,fitLoads,missing,reading}: {
  view:ResultView;previews:readonly Preview[];ghost:boolean;onGhost:(on:boolean)=>void;missing?:boolean;
  select:(key:SelectionKey)=>void;selected?:SelectionKey;
  reading?:LinkedReading;
  fitLoads?:FitLoads;
}) {
  const {choice,source,overlays} = view;
  if (!choice) return null;
  const quantity=source?.arrays.get(choice.quantity);
  const chosen=view.group?.array ?? quantity;
  const member=chosen && summarisesMembers(chosen,view.group);
  const current=view.view?.current;
  const recorded=choice.request?.recorded;
  return <div className="view-legend" aria-label="Results on model" aria-busy={view.pending}>
    <Readout label="Drawing results">{view.pending ? "Loading" : view.problem || missing ? "Unavailable"
      : recorded ? "Recorded solve · read only" : current ? "Current revision" : "Earlier revision"}</Readout>
    {reading && <div className="linked-reading"
      title={[selected?.id, reading.quantity, reading.component, reading.station, reading.frame].filter(Boolean).join(" · ")}>
      <Readout label="Table reading">{reading.value}</Readout>
      <strong>{selected?.id} · {reading.quantity}{selected?.kind === "support" && " · " + reading.component}
        {reading.station && reading.station!=="node" && reading.station!==selected?.id && " · " + stationName(reading.station)}</strong>
    </div>}
    {recorded ? <details>
      <summary>Recorded revision {recorded.view.revision}</summary>
      <code>{recorded.view.solve}</code>
      <code>{recorded.view.state}</code>
      {reading && <>
        <p>Row {reading.ordinal} · {reading.frame} · {reading.component}</p>
        <code>{reading.row?.id}</code>
        <p>{reading.sign}</p>
      </>}
    </details> : <label>Solve
      <select aria-label="Drawing solve" value={choice.solve} onChange={e=>view.show(e.target.value)}>
        {!previews.some(p=>p.solve===choice.solve) && <option disabled value={choice.solve}>
          Unavailable · {choice.solve}
        </option>}
        {previews.map(p=><option key={p.solve} value={p.solve}>Revision {p.revision} · {p.name || p.solve}</option>)}
      </select>
    </label>}
    {view.problem && <p role="alert">{view.problem}</p>}
    {source && <>
      <Places label="Drawing case" ids={view.available.map(caseName)} at={caseName(source.basis)} choose={view.selectCase}/>
      <QuantityControls view={view}/>
      {chosen && hasSignedScale(chosen) && overlays.colours && <label>Colour scale
        <select aria-label="Colour scale" value={overlays.colours.scale}
          onChange={event=>view.setScale(event.currentTarget.value as ColourScale)}>
          <option value="absolute">Absolute values</option>
          <option value="maximum">{member ? "Highest per member" :
            source.basis.ref_type==="load_case" ? "Signed values" : "Component values"}</option>
          {member && <option value="minimum">Lowest per member</option>}
        </select>
      </label>}
      {!missing && <Readings source={source} group={view.group} overlays={overlays} selected={selected} select={select} fitLoads={fitLoads}/>}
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
