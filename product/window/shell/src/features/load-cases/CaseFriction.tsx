import {useId, useState} from "react";
import {routes, rowName, sourceText, type TableRow} from "@swbpipe/tables";
import {Commit, Input} from "../entry/controls.js";
import type {Change, EntryProps} from "../entry/types.js";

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

function SupportSetting({support,preview,children,edit}:{
  support:TableRow;preview?:boolean;children:React.ReactNode;edit?:React.ReactNode;
}) {
  const id=useId();
  const node=support.fields.node?.entered?.value;
  const name=rowName(support);
  return <li>
    <span id={id}>{support.id} · {preview ? "Friction preview" : "Friction in case"}</span>
    <small>{name===support.id ? "" : name+" · "}{typeof node==="string" ? "Node "+node : "Node not entered"}</small>
    <output aria-labelledby={id}>{children}</output>
    {edit}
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
    <small>Leave blank to keep friction unanswered.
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

const clearCase="Leave unanswered";
const inherit="Follow case";
type Pair = {support:TableRow; choice?:TableRow};
type Props = EntryProps & {loadCase:TableRow};

function commands(offered:Props["offered"]) {
  function edit(kind:string,field:string) {
    const route=routes(offered,kind).fields.get(field);
    return route?.action==="modify" ? route.command : undefined;
  }
  let create:string|undefined;
  for (const [command,info] of offered) {
    const op=info.operation as {action:string;record?:string;fields?:string[]}|undefined;
    if (op?.action==="create" && op.record==="support_choice" &&
      ["case","support","friction_override"].every(key=>op.fields?.includes(key))) create=command;
  }
  return {create,base:edit("case","friction_active"),override:edit("support_choice","friction_override")};
}

function options(current:Entry,clear:string) {
  if (!current) return [acts,inactive];
  return [current.value===true ? inactive : acts,clear];
}

function effective(base:string|undefined,override:string|undefined) {
  if (override) return "Individual choice · "+override;
  return base ? "Follows case · "+base : "No case choice";
}

function prepare({records,project,loadCase,offered}:Props,pairs:Pair[],data:FormData) {
  const available=commands(offered);
  const changes:Change[]=[];
  const used=new Set<string>();
  for (const row of [project,...records]) {
    used.add(row.id);
    for (const attribute of row.kept ?? []) used.add(attribute.id);
  }
  let position=records.length;
  function edit(row:TableRow,field:string,operation:string|undefined,value:string,clear:string) {
    const current=row.fields[field]?.entered;
    if (!value) return current && setting(current);
    if (!operation || !options(current,clear).includes(value)) throw Error("Check the choice for "+row.id+".");
    const patch=value===clear ? {values:{},remove:[field]} : {values:{[field]:value===acts}};
    changes.push({operation,arguments:{record:row.kind,target:row.id,...patch}});
    return value===clear ? undefined : value;
  }
  const base=edit(loadCase,"friction_active",available.base,String(data.get("base") ?? ""),clearCase);
  const previews=pairs.map(({support,choice},index)=>{
    const value=String(data.get("pick"+index) ?? "");
    if (choice) {
      const override=edit(choice,"friction_override",available.override,value,inherit);
      return {support,result:effective(base,override)};
    }
    if (!value) return {support,result:effective(base,undefined)};
    if (!available.create || ![acts,inactive].includes(value)) throw Error("Check the choice for "+support.id+".");
    const target=String(data.get("id"+index) ?? "");
    if (!target || target!==target.trim() || used.has(target)) throw Error("Enter a unique choice ID for "+support.id+".");
    used.add(target);
    changes.push({operation:available.create,arguments:{target,position:position++,
      values:{case:loadCase.id,support:support.id,friction_override:value===acts}}});
    return {support,result:effective(base,value)};
  });
  if (!changes.length) throw Error("Choose a change to case or support friction.");
  return {changes,base,previews};
}

function OverrideInput({support,choice,index}:Pair & {index:number}) {
  const [picked,setPicked]=useState(false);
  return <>
    <Input name={"pick"+index} label={"Friction for "+support.id}
      options={options(choice?.fields.friction_override?.entered,inherit)} onChoice={(_,value)=>setPicked(!!value)}/>
    {picked && !choice && <Input name={"id"+index} label={"Override ID for "+support.id} required/>}
  </>;
}

export function CaseFriction(props:Props) {
  const {records,loadCase,offered}=props;
  const id=useId();
  const [review,setReview]=useState<ReturnType<typeof prepare>>();
  const [failure,setFailure]=useState("");
  const supports=frictionSupports(records);
  const base=loadCase.fields.friction_active?.entered;
  if (!supports.length && !base) return null;
  const choices=records.filter(row=>row.kind==="support_choice" && row.fields.case?.entered?.value===loadCase.id);
  const bySupport=new Map(choices.map(row=>[row.fields.support?.entered?.value,row]));
  const pairs=supports.map(support=>({support,choice:bySupport.get(support.id)}));
  const name=rowName(loadCase);
  const available=commands(offered);
  const editable=available.base || pairs.some(({choice})=>choice ? available.override : available.create);
  return <section aria-label="Friction settings">
    <h4>Friction in case {name===loadCase.id ? name : name+" ("+loadCase.id+")"}</h4>
    <small>The solver cannot yet use case friction settings.</small>
    <form className="entry-edit" onChange={()=>{setReview(undefined);setFailure("");}} onSubmit={event=>{
      event.preventDefault();
      try {setReview(prepare(props,pairs,new window.FormData(event.currentTarget)));}
      catch (error) {setReview(undefined);setFailure(String(error));}
    }}>
      <span id={id}>Case friction</span>
      <output aria-labelledby={id}>{setting(base)}</output>
      {editable && <small>Leave a field blank to keep its setting. Follow case clears only the individual choice.</small>}
      {available.base && <Input name="base" label="New case friction" options={options(base,clearCase)}/>}
      <ul>{pairs.map(({support,choice},index)=>{
        const override=choice?.fields.friction_override?.entered;
        const edit=(choice ? available.override : available.create) && <OverrideInput support={support} choice={choice} index={index}/>;
        return <SupportSetting key={support.id} support={support} edit={edit}>
          {effective(base && setting(base),override && setting(override))}
        </SupportSetting>;
      })}</ul>
      {failure && <p role="alert">{failure}</p>}
      {editable && <button type="submit">Review friction</button>}
    </form>
    {review && <Commit label="Confirm friction" build={()=>review.changes}>
      <span id={id+"-preview"}>Case friction preview</span>
      <output aria-labelledby={id+"-preview"}>{review.base ?? "Not entered"}</output>
      <ul>{review.previews.map(({support,result})=>
        <SupportSetting key={support.id} support={support} preview>{result}</SupportSetting>)}</ul>
    </Commit>}
  </section>;
}
