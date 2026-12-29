import {useId,useMemo,useState} from "react";
import {label,sameRecord,shown,type TableRow} from "@swbpipe/tables";
import type {Panel,PanelProps} from "../../panels.js";
import {EntryHost} from "../entry/EntryHost.js";
import {Commit,Input} from "../entry/controls.js";
import type {EntryProps} from "../entry/types.js";
import {TextField} from "../geometry-tools/batchFormSupport.js";
import {appendRange,moveInRange,nodeRanges} from "../ordered-range/orderedRange.js";
import {keptLabel} from "../ordered-range/keptLabel.js";
import {byAttribute,fieldsFor,replacement,type Choice} from "./selection.js";
import registration from "./panel.json" with {type:"json"};

function Values({field}:{field:Choice}) {
  const flag=field.kind==="flag";
  return <>
    {field.key.startsWith("kept") &&
      <p>Kept attributes can select records. The editor refuses any change to them.</p>}
    {field.kind==="list" && <p>Enter a JSON list of quoted text values in each box.</p>}
    {["find","replace"].map(key=><div key={key} className="entry-field">
      <Input name={key} label={label(key)+" value"} options={flag ? ["Yes","No"] : undefined} required/>
      {field.kind==="quantity" && <Input name={key+"Unit"} label={label(key)+" unit"} required/>}
    </div>)}
  </>;
}

function elementIds(row:TableRow) {
  const value=row.fields.elements?.entered?.value;
  return Array.isArray(value) ? value as string[] : [];
}

export function Find({project,records,selected,offered}:EntryProps) {
  const all=useMemo(()=>[project,...records],[project,records]);
  const index=useMemo(()=>new Map(all.map(row=>[row.id,row])),[all]);
  const attributes=useMemo(()=>byAttribute(records),[records]);
  const {members}=useMemo(()=>nodeRanges(records),[records]);
  const [attribute,setAttribute]=useState("");
  const [explicit,setExplicit]=useState<string[]>([]);
  const [key,setKey]=useState("");
  const selector=attributes.get(attribute);
  const ids=selector?.ids ?? explicit;
  const used=new Set(ids);
  const rows=ids.map(id=>index.get(id)!);
  const fields=fieldsFor(rows);
  const field=fields.get(key);
  const order=useId(), current=useId();
  const choice=selected && sameRecord(selected,index.get(selected.id)) ? selected.id : undefined;
  const lines=records.filter(r=>r.kind==="line" && elementIds(r).length);
  const ends=members.get(ids.at(-1) ?? "");
  const continuation=ends && [...members].filter(([id,nodes])=>!used.has(id) && nodes.some(n=>ends.includes(n)));
  function change(next:string[]) {
    setAttribute("");
    setExplicit(next);
    setKey("");
  }
  const add=(more:string[])=>change(appendRange(ids,more));
  return <Commit label="Find and change" build={data=>{
    const edit=replacement(ids,selector?.kept,field,data);
    const effect=offered.get(edit.operation)?.operation;
    if (!effect || !("action" in effect) || effect.action!=="expand") {
      throw Error("Find and change is unavailable in this session.");
    }
    return edit;
  }}>
    <fieldset>
      <legend>Record range</legend>
      {!!attributes.size && <>
        <label>Choose by kept attribute
          <select aria-label="Choose by kept attribute" value={attribute} onChange={event=>{
            setAttribute(event.currentTarget.value);
            setExplicit([]);
            setKey("");
          }}>
            <option value="">Explicit list</option>
            {[...attributes].map(([value,{kept}])=><option key={value} value={value}>
              {keptLabel(kept.name,kept.text)}
            </option>)}
          </select>
        </label>
        <p>Choosing an attribute replaces the list. Editing the list switches to the displayed record IDs.</p>
      </>}
      <TextField label="Add record" value="" choices={all.filter(r=>!used.has(r.id)).map(r=>r.id)}
        onChange={id=>id && add([id])}/>
      {!!lines.length && <TextField label="Add line and members" value="" choices={lines.map(r=>r.id)}
        onChange={id=>id && add([id,...elementIds(index.get(id)!)])}/>}
      {!!continuation?.length && <TextField label={"Continue from "+ids.at(-1)} value=""
        choices={continuation.map(([id])=>id)} onChange={id=>id && add([id])}/>}
      <button type="button" disabled={!choice || used.has(choice)} onClick={()=>choice && add([choice])}>Add selected record</button>
      <p><span id={order}>Records in range</span>
        <output aria-labelledby={order}>{ids.join(" → ") || "No records selected"}</output>
      </p>
      {rows.map((row,i)=>{
        return <div className="find-record" key={row.id}>
          <span>{label(row.kind)} · {row.id}</span>
          <button type="button" aria-label={"Move "+row.id+" earlier"} disabled={!i} onClick={()=>change(moveInRange(ids,i,-1))}>Earlier</button>
          <button type="button" aria-label={"Move "+row.id+" later"} disabled={i===ids.length-1} onClick={()=>change(moveInRange(ids,i,1))}>Later</button>
          <button type="button" aria-label={"Remove "+row.id} onClick={()=>change(ids.filter(id=>id!==row.id))}>Remove</button>
        </div>;
      })}
      {!!ids.length && <button type="button" onClick={()=>change([])}>Clear range</button>}
    </fieldset>
    <TextField label="Field to change" choices={[...fields.keys()]} value={key} onChange={setKey}/>
    {field && <>
      {!field.key.startsWith("kept") && <>
        <span id={current}>Current field values</span>
        <div aria-labelledby={current}>{rows.map(row=>{
          const entry=row.fields[field.key]?.entered;
          return <div key={row.id}>{row.id} · {entry ? shown(entry.value) : "Not entered"}
            {entry?.source.pending && " · Pending"}</div>;
        })}</div>
      </>}
      <Values field={field} key={key}/>
    </>}
    <p>Review every match before committing. Undo or redo the entire change in Model entry.</p>
  </Commit>;
}

const entry={title:registration.title,content:Find};
function FindPanel({session,snapshot,selected}:PanelProps) {
  return <EntryHost key={session.windowKey+"-"+snapshot.openedAt} session={session}
    snapshot={snapshot} selected={selected} entry={entry}/>;
}

export default {...registration,content:FindPanel} satisfies Panel;
