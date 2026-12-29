import {useId, useState} from "react";
import {sourceText, type TableRow} from "@swbpipe/tables";
import type {EntryProps} from "../entry/types.js";

// Why: The weight load takes IF-02 element references, including components.
const kinds=new Set(["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint",
  "rigid","olet","instrument","cap","unclassified"]);

// Why: Option text collapses whitespace. Escape invisible separators and literal lookalikes only for display.
export function targetLabel(id: string) {
  if (!["Choose…","Choose a load…","Not supplied","None","Empty list","Not entered"].includes(id) &&
      !/["\\]|^ | $|  |[^\S ]|[\p{Cc}\p{Default_Ignorable_Code_Point}]/u.test(id)) return id;
  return JSON.stringify(id).replace(/[\p{Z}\p{Cc}\p{Default_Ignorable_Code_Point}]/gu, char =>
    char.split("").map(unit => "\\u" + unit.charCodeAt(0).toString(16).padStart(4,"0")).join(""));
}

// Why: IF-02 rejects outer Unicode White_Space. JavaScript trim also strips legal U+FEFF identities.
export function weightIdentity(id: FormDataEntryValue | null, message: string) {
  if (typeof id !== "string" || !id || /^\p{White_Space}|\p{White_Space}$/u.test(id)) {
    throw Error(message);
  }
  return id;
}

export function weightTargets(data:FormData,create:boolean) {
  const rows=data.getAll("elements");
  if (!create && (!rows.length || (rows.length===1 && rows[0]===""))) return undefined;
  if (!rows.length) throw Error("Choose each weight member.");
  const ids=rows.map(id=>weightIdentity(id,"Choose each weight member."));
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
  const label=targetLabel(row.id);
  return <dl className="entry-values">
    <div><dt id={key}>{label} · Member count</dt><dd><output aria-labelledby={key}>{ids.length}</output></dd></div>
    {ids.map((id,i)=><div key={id}>
      <dt id={key+i}>{label} · {ids.length===1 ? "Elements" : "Member "+(i+1)}</dt>
      <dd><output aria-labelledby={key+i}>{targetLabel(id)}</output></dd>
    </div>)}
    <div><dt id={key+"-source"}>{label} · Elements source</dt>
      <dd><output aria-labelledby={key+"-source"}>{entry.source.pending && <strong>Pending · </strong>}{sourceText(entry.source)}</output></dd></div>
  </dl>;
}
