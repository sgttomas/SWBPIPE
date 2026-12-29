import {useId, useState} from "react";
import {rowName, sourceText, type TableRow} from "@swbpipe/tables";
import {Input} from "../entry/controls.js";
import type {EntryProps} from "../entry/types.js";

const acts = "Acts";
const inactive = "Does not act";
const frictionSupports = (records:readonly TableRow[]) =>
  records.filter(row=>row.kind==="support" && row.fields.family?.entered?.value==="friction");

export function newCaseFriction(data:FormData) {
  const value=data.get("friction");
  if (value===null || value==="") return {};
  if (value!==acts && value!==inactive) throw Error("Choose whether friction acts or leave the choice blank.");
  return {friction_active:value===acts};
}

function SupportSetting({support,preview,children}:{
  support:TableRow;preview?:boolean;children:React.ReactNode;
}) {
  const id=useId();
  const node=support.fields.node?.entered?.value;
  const name=rowName(support);
  return <li>
    <span id={id}>{support.id} · {preview ? "Friction preview" : "Friction in case"}</span>
    <small>{name===support.id ? "" : name+" · "}{typeof node==="string" ? "Node "+node : "Node not entered"}</small>
    <output aria-labelledby={id}>{children}</output>
  </li>;
}

export function NewCaseFriction({records,offered}:Pick<EntryProps,"records"|"offered">) {
  const [choice,setChoice]=useState("");
  const supports=frictionSupports(records);
  const create=offered.get("create_load_case")?.operation as {action?:string;record?:string;fields?:string[]}|undefined;
  if (!supports.length || create?.action!=="create" || create.record!=="case" ||
    (create.fields && !create.fields.includes("friction_active"))) return null;
  return <>
    <Input name="friction" label="Case friction" options={[acts,inactive]} onChoice={(_,next)=>setChoice(next)}/>
    <small>Leave blank to keep friction unanswered. You can set this choice only when creating a case.
      The solver cannot yet solve a model with this setting.</small>
    <ul>{supports.map(support=><SupportSetting key={support.id} support={support} preview>
      {choice || "Not entered"}
    </SupportSetting>)}</ul>
  </>;
}

type Entry = TableRow["fields"][string]["entered"];

function setting(input:Entry) {
  if (!input) return "Not entered";
  const value=input.value===true ? acts : input.value===false ? inactive : "Unrecognised choice";
  return (input.source.pending ? "Pending · " : "")+value+" · "+sourceText(input.source);
}

export function CaseFriction({records,loadCase}:Pick<EntryProps,"records"> & {loadCase:TableRow}) {
  const id=useId();
  const supports=frictionSupports(records);
  const base=loadCase.fields.friction_active?.entered;
  const choices=records.filter(row=>row.kind==="support_choice" && row.fields.case?.entered?.value===loadCase.id);
  const overrides=new Map(choices.map(row=>[row.fields.support?.entered?.value,row.fields.friction_override?.entered]));
  if (!supports.length && !base) return null;
  return <section aria-label="Friction settings">
    <h4>Friction in case {loadCase.id}</h4>
    <span id={id}>Case friction</span>
    <output aria-labelledby={id}>{setting(base)}</output>
    <ul>{supports.map(support=>{
      const change=overrides.get(support.id);
      return <SupportSetting key={support.id} support={support}>
        {change ? "Individual choice · "+setting(change) : base ? "Follows case · "+setting(base) : "No case choice"}
      </SupportSetting>;
    })}</ul>
    <small>These saved choices are read-only here. The solver cannot yet use case friction settings.</small>
  </section>;
}
