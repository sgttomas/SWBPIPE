import {useState} from "react";
import type {Panel,PanelProps} from "../../panels.js";
import {EntryHost} from "../entry/EntryHost.js";
import {Commit} from "../entry/controls.js";
import type {EntryProps} from "../entry/types.js";
import {TextField} from "../geometry-tools/batchFormSupport.js";
import {selectedGeometry} from "../geometry-tools/geometryDraft.js";
import {axes,blank,kinds,patternEdit,repeat,type Copy} from "./pattern.js";
import registration from "./panel.json" with {type:"json"};

type FormProps={ids:string[];index:number;row:Copy;set:(next:Copy)=>void;remove:()=>void};
function CopyForm({ids,index,row,set,remove}:FormProps) {
  const {inputs,names}=row;
  const title="Copy "+(index+1);
  const field=(key:string,label=key,choices?:string[])=> <TextField key={key}
    label={title+" "+label} choices={choices} value={inputs[key]??""}
    onChange={value=>set({...row,inputs:{...inputs,[key]:value}})}/>;
  const vector=(key:string)=>axes.map(axis=>field(key+" "+axis));
  const {action}=inputs;
  return <fieldset>
    <legend>{title}</legend>
    {field("action","transform",["translate","rotate","mirror"])}
    {action && <>
      {vector(action==="translate"?"Shift":"Origin")}
      {field("unit","length unit")}
      {action==="rotate" && <>{vector("Axis")}{field("angle")}{field("angleUnit","angle unit")}</>}
      {action==="mirror" && vector("Normal")}
    </>}
    {ids.map(id=><TextField key={id} label={title+" new ID for "+id} value={names.get(id)??""}
      onChange={value=>set({...row,names:new Map(names).set(id,value)})}/>)}
    <button type="button" onClick={remove}>Remove {title}</button>
  </fieldset>;
}

export function Repeat({records,offered}:EntryProps) {
  const [range,setRange]=useState<string[]>([]);
  const [mode,setMode]=useState("");
  const [start,setStart]=useState("");
  const [end,setEnd]=useState("");
  const [rows,setRows]=useState(()=>[blank()]);
  const op=offered.get(patternEdit(range,{mode},[]).operation)?.operation;
  if (!op || !("action" in op) || op.action!=="expand" || !offered.has("check_changes") || !offered.has("apply_changes")) {
    return <p>Pattern repetition is unavailable in this session.</p>;
  }
  const members=records.filter(r=>kinds.includes(r.kind)).map(r=>r.id);
  if (!members.length) return <p>Add a pipe or component to repeat.</p>;
  const choose=(ids:string[])=>{setRange(ids);setStart("");setEnd("");};
  const joined=mode==="joined";
  let ends:string[]=[],ids:string[]=[],error="";
  if (range.length) {
    try {
      const model=selectedGeometry(records,range,kinds);
      ends=[...model.joinable];
      ids=[...model.nodes.map(r=>r.id).filter(id=>!joined||id!==start),...range];
    } catch (reason) {error=String(reason);}
  }
  return <Commit label="Repeat pattern" build={()=>repeat(records,range,mode,start,end,rows)}>
    <TextField label="Add pattern member" choices={members.filter(id=>!range.includes(id))} value=""
      onChange={id=>id && choose([...range,id])}/>
    {range.map(id=><button key={id} type="button" onClick={()=>choose(range.filter(other=>id!==other))}>Remove member {id}</button>)}
    {error && <p>{error}</p>}
    <TextField label="Placement" choices={["joined","apart"]} value={mode} onChange={setMode}/>
    {joined && <>
      <p>Each start joins the previous end. A shared start needs no new ID.</p>
      <TextField label="Pattern start" choices={ends} value={start} onChange={setStart}/>
      <TextField label="Pattern end" choices={ends} value={end} onChange={setEnd}/>
    </>}
    <p>Use global axes. Give each transform relative to the original pattern.</p>
    {rows.map((row,i)=><CopyForm key={i} row={row} index={i} ids={ids}
      set={next=>setRows(rows.map((old,j)=>i===j?next:old))} remove={()=>setRows(rows.filter((_,j)=>i!==j))}/>)}
    <button type="button" onClick={()=>setRows([...rows,blank()])}>Add copy</button>
    <p>Check each join before committing. Use Model entry to undo or redo all copies together.</p>
  </Commit>;
}

const entry={title:registration.title,content:Repeat};
function RepeatPatternPanel({session,snapshot,selected}:PanelProps) {
  return <EntryHost key={session.windowKey+"-"+snapshot.openedAt} session={session}
    snapshot={snapshot} selected={selected} entry={entry}/>;
}
export default {...registration,content:RepeatPatternPanel} satisfies Panel;
