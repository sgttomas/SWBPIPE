import {useId, useState} from "react";
import {sourceText, type TableRow} from "@swbpipe/tables";
import type {EntryProps} from "../entry/types.js";

// Why: The weight load takes IF-02 element references, including components.
const kinds=new Set(["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint",
  "rigid","olet","instrument","cap","unclassified"]);

// Why: Native option labels collapse whitespace. Keep potentially identical labels distinguishable.
export function targetLabel(id:string) {
  if (id==="Choose…" || /[\\"]|[^\S ]|  /.test(id)) return JSON.stringify(id).replaceAll(" ","\\u0020");
  return id;
}

export function weightTargets(data:FormData,create:boolean) {
  const ids=data.getAll("elements");
  if (!create && (!ids.length || (ids.length===1 && ids[0]===""))) return undefined;
  if (!ids.length || ids.some(id=>typeof id!=="string" || !id.trim())) throw Error("Choose each weight member.");
  if (new Set(ids).size!==ids.length) throw Error("Choose each weight member only once.");
  return ids;
}

type TargetProps=
  | {mode:"plan"; pipes:string[]; resetPlan:()=>void; selected?:never}
  | {mode:"create"|"refresh"; resetPlan?:never} & Pick<EntryProps,"records"|"selected">;

export function SelfWeightTargets(props:TargetProps) {
  const {selected,mode,resetPlan}=props;
  const [ids,setIds]=useState([""]);
  const count=useId();
  const plan=mode==="plan";
  const members=props.mode==="plan" ? props.pipes : props.records.filter(row=>kinds.has(row.kind)).map(row=>row.id);
  const title=plan ? "Plan pipe" : "Weight member";
  const pipe=props.mode!=="plan" && selected?.kind==="pipe" &&
    props.records.find(row=>row.kind==="pipe" && row.id===selected.id);
  const chosen=ids.filter(Boolean);
  function change(index:number,value:string) {
    setIds(ids.map((id,i)=>index===i ? value : id));
  }
  function remove(index:number) {
    resetPlan?.();
    setIds(ids.length===1 ? [""] : ids.filter((_,i)=>i!==index));
  }
  return <fieldset>
    <legend>{plan ? "Pipes to plan" : "Members to include"}</legend>
    {mode==="refresh" && <small>Leave the selection empty to keep the stored members. A selection replaces the entire list.</small>}
    <span id={count}>{plan ? "Selected plan pipes" : "Selected members"}</span>{" "}<output aria-labelledby={count}>{chosen.length}</output>
    {ids.map((id,index)=><div key={index} className="entry-field">
      <label>{title} {index+1}
        <select aria-label={title+" "+(index+1)} name="elements" value={id} required={mode!=="refresh" || ids.length>1}
          onChange={event=>change(index,event.currentTarget.value)}>
          <option value="">Choose…</option>
          {members.filter(member=>member===id || !chosen.includes(member)).map(member=>
            <option key={member} value={member}>{targetLabel(member)}</option>)}
        </select>
      </label>
      {(id || ids.length>1) && <button type="button" onClick={()=>remove(index)}>
        {plan ? "Remove plan pipe " : "Remove member "}{index+1}</button>}
    </div>)}
    {chosen.length===ids.length && ids.length<members.length &&
      <button type="button" onClick={()=>{resetPlan?.();setIds([...ids,""]);}}>{plan ? "Add plan pipe" : "Add member"}</button>}
    {pipe && !chosen.includes(pipe.id) && <button type="button" onClick={()=>{
      const blank=ids.indexOf("");
      if (blank<0) setIds([...ids,pipe.id]);
      else change(blank,pipe.id);
    }}>Use selected pipe {targetLabel(pipe.id)}</button>}
  </fieldset>;
}

export function StoredWeightTargets({row}:{row:TableRow}) {
  const key=useId();
  const entry=row.fields.elements?.entered;
  if (!entry || !Array.isArray(entry.value)) return null;
  const ids=entry.value;
  return <dl className="entry-values">
    <div><dt id={key}>{row.id} · Member count</dt><dd><output aria-labelledby={key}>{ids.length}</output></dd></div>
    {ids.map((id,i)=><div key={id}>
      <dt id={key+i}>{row.id} · {ids.length===1 ? "Elements" : "Member "+(i+1)}</dt>
      <dd><output aria-labelledby={key+i}>{targetLabel(id)}</output></dd>
    </div>)}
    <div><dt id={key+"-source"}>{row.id} · Elements source</dt>
      <dd><output aria-labelledby={key+"-source"}>{entry.source.pending && <strong>Pending · </strong>}{sourceText(entry.source)}</output></dd></div>
  </dl>;
}
