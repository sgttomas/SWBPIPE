import {useState} from "react";
import {label} from "@swbpipe/tables";
import type {Panel,PanelProps} from "../../panels.js";
import {EntryHost} from "../entry/EntryHost.js";
import {Commit} from "../entry/controls.js";
import type {EntryProps} from "../entry/types.js";
import {TextField} from "../geometry-tools/batchFormSupport.js";
import {axes,blank,extra,generate,leg,modes,quantities,resolveLegs,type Leg} from "./leg.js";
import registration from "./panel.json" with {type:"json"};

type LegProps={value:Leg;index:number;options:(kind:string)=>string[];set:(leg:Leg)=>void;remove:()=>void};
function LegForm({value,index,options,set,remove}:LegProps) {
  const {inputs,properties,parts}=value;
  const title="Leg "+(index+1);
  const change=(key:string,text:string)=>set({...value,inputs:{...inputs,[key]:text}});
  const field=(key:string,name=key,choices?:string[])=><TextField key={key}
    label={title+" "+name} choices={choices} value={inputs[key]??""} onChange={text=>change(key,text)}/>;
  const vector=(name:string)=>axes.map(a=>field(name+" "+a));
  function drop(key:string) {
    const next={...inputs};
    delete next[key];
    delete next[key+" unit"];
    set({...value,inputs:next,properties:properties.filter(p=>p!==key)});
  }
  return <fieldset>
    <legend>{title}</legend>
    {field("geometry","geometry",modes)}
    {inputs.geometry===modes[0] && vector("End")}
    {inputs.geometry===modes[1] && <>{field("Length")}{vector("Direction")}</>}
    {field("unit","length unit")}
    <p>Enter the section, material and local Y, or copy from a pipe. Entered values override the source.</p>
    {field("source","source pipe",options("pipe"))}
    {field("section","section",options("section"))}
    {field("material","material",options("material"))}
    {vector("Local Y")}
    <p>Each pair adds one equal part. New pipes follow this order.</p>
    {parts.map((part,i)=>{
      const prefix=title+" part "+(i+1);
      return <div key={i}>
        {(["node","pipe"] as const).map(key=><TextField key={key} label={prefix+" "+key+" ID"}
          value={part[key]} onChange={text=>set({...value,parts:parts.map((p,j)=>i===j?{...p,[key]:text}:p)})}/>)}
        <button type="button" disabled={parts.length===1} onClick={()=>set({...value,parts:parts.filter((_,j)=>i!==j)})}>Remove {prefix}</button>
      </div>;
    })}
    <button type="button" onClick={()=>set({...value,parts:[...parts,blank()]})}>Divide {title} further</button>
    <p>Component weight and its centre of gravity go on the first pipe. Offsets and rates apply to each part.</p>
    <TextField label={title+" add property"} choices={extra.filter(k=>!properties.includes(k)).map(label)}
      value="" onChange={name=>{
        const key=extra.find(k=>label(k)===name);
        if (key) set({...value,properties:[...properties,key]});
      }}/>
    {properties.map(key=><div key={key}>
      {field(key,label(key),key==="exposed_to_wind"?["Yes","No"]:undefined)}
      {quantities.includes(key)&&field(key+" unit",label(key)+" unit")}
      {key==="tags"&&<small>Enter a JSON list of quoted text values.</small>}
      <button type="button" onClick={()=>drop(key)}>Remove {title} {label(key)}</button>
    </div>)}
    <button type="button" onClick={remove}>Remove {title}</button>
  </fieldset>;
}

export function Generate({records,offered}:EntryProps) {
  const [start,setStart]=useState("");
  const [legs,setLegs]=useState(()=>[leg()]);
  const options=(kind:string)=>records.filter(r=>r.kind===kind).map(r=>r.id);
  const intent=()=>generate(start,resolveLegs(start,legs));
  const op=offered.get(generate(start,[]).operation)?.operation;
  if (!op || !("action" in op) || op.action!=="expand" || !offered.has("check_changes") || !offered.has("apply_changes")) {
    return <p>Run generation is unavailable in this session.</p>;
  }
  if (!options("node").length) return <p>Add a starting node before generating a run.</p>;
  return <Commit label="Generate run" build={intent}>
    <TextField label="Start at node" choices={options("node")} value={start} onChange={setStart}/>
    {legs.map((value,i)=><LegForm key={i} value={value} index={i} options={options}
      set={next=>setLegs(legs.map((row,j)=>i===j?next:row))} remove={()=>setLegs(legs.filter((_,j)=>i!==j))}/>)}
    <button type="button" onClick={()=>setLegs([...legs,leg()])}>Add leg</button>
    <p>Preview all new nodes and pipes before committing. Use Model entry to undo or redo the run.</p>
  </Commit>;
}

const entry={title:registration.title,content:Generate};
function GenerateRunPanel({session,snapshot,selected}:PanelProps) {
  return <EntryHost key={session.windowKey+"-"+snapshot.openedAt} session={session}
    snapshot={snapshot} selected={selected} entry={entry}/>;
}
export default {...registration,content:GenerateRunPanel} satisfies Panel;
