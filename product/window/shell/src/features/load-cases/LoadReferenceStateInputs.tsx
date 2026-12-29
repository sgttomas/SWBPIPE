import {useId, useState} from "react";
import {rowName, type TableRow} from "@swbpipe/tables";
import type {Change, EntryProps} from "../entry/types.js";
import {Commit, Current, Input, quantity, text} from "../entry/controls.js";
import {CopyFromCase, TemplateFill} from "./BulkFillControls.js";
import {member, Quantity, replaceAt, Text, toPayload, type DraftRecord} from "./loadStateAuthoring.js";
import {reuseChoices, reuseOptions} from "./hydrostaticSources.js";

type Props = EntryProps & {loadCase: TableRow};
const pipeOptions = (records: readonly TableRow[]) => records.filter(r=>r.kind==="pipe")
  .map(p=>({value:p.id,label:rowName(p)===p.id ? p.id : rowName(p)+" ("+p.id+")"}));
const ownFields = ["temperature","pressure","contents_name","contents_density"] as const;
const links = reuseOptions.map(option=>option.link);

function assignments(records: readonly TableRow[],caseId: string) {
  return records.filter(row=>row.kind==="test_values" && row.fields.case?.entered?.value===caseId);
}

export function copyTestValues(records: readonly TableRow[],source: string) {
  return assignments(records,source).map(({fields})=>{
    const draft: DraftRecord = {};
    for (const key of ["element",...ownFields,...links]) {
      const entered = fields[key]?.entered;
      if (!entered) continue;
      const value = entered.value;
      draft[key] = value && typeof value === "object" && "unit" in value ?
        {value:Object.is(value.value,-0) ? "-0" : String(value.value),unit:value.unit} : value;
    }
    return draft;
  });
}

export function testValueChanges(records: readonly TableRow[],caseId: string,list: DraftRecord[]): Change[] {
  if (!list.length) throw Error("Add a test input.");
  return list.map((row,i)=>{
    const {id,element,...input} = row;
    if (typeof id!=="string" || !id.trim() || typeof element!=="string" || !element) throw Error("Identify test input "+(i+1)+" and its pipe.");
    if (!Object.keys(input).length) throw Error("Enter a value or select an operating input for "+element+".");
    const values: DraftRecord = {case:caseId,element};
    for (const {link,fields,name} of reuseOptions) {
      if (input[link] && fields.some(key=>key in input)) {
        throw Error("Enter separate "+name+" or choose reuse for "+element+".");
      }
    }
    for (const [key,value] of Object.entries(input)) {
      if (key==="contents_name" || links.includes(key)) {
        if (typeof value!=="string" || !value.trim()) throw Error("Choose or enter "+key+".");
        values[key]=value;
      } else if (key==="temperature" || key==="pressure" || key==="contents_density") {
        const q = toPayload(value) as DraftRecord|undefined;
        if (q?.value===undefined || !q.unit) throw Error("Enter a value and unit for "+key+".");
        values[key]=q;
      } else throw Error("Unknown test input "+key+".");
    }
    return {operation:"assign_test_values",arguments:{target:id,position:records.length+i,values}};
  });
}

function assignmentOptions(sources:readonly {id:string;label:string}[]) {
  return sources.map(source=><option key={source.id} value={source.id}>{source.label}</option>);
}

function ElementStates({records,list,onChange}: {records:readonly TableRow[];list:DraftRecord[];onChange:(list:DraftRecord[])=>void}) {
  const targets=pipeOptions(records);
  return <>
    {list.map((row,i)=>{
      const k = "Test input "+(i+1);
      const set = (key:string,value:unknown)=>onChange(replaceAt(list,i,member(row,key,value)));
      const choices = reuseChoices(records,row.element);
      return <fieldset key={i}><legend>{k}</legend>
        <Text label={k+" ID"} value={row.id} onChange={v=>set("id",v)}/>
        <Text label={k+" pipe"} value={row.element} choices={targets.map(t=>t.value)} onChange={v=>{
          // Why: Reuse references belong only to the original element.
          const next=member(row,"element",v);
          for (const field of links) delete next[field];
          onChange(replaceAt(list,i,next));
        }}/>
        <Quantity label={k+" temperature"} dimension="temperature" value={row.temperature} onChange={v=>set("temperature",v)}/>
        <Quantity label={k+" gauge pressure"} dimension="pressure" value={row.pressure} onChange={v=>set("pressure",v)}/>
        <Text label={k+" contents"} value={row.contents_name} onChange={v=>set("contents_name",v)}/>
        <Quantity label={k+" contents density"} dimension="density" value={row.contents_density} onChange={v=>set("contents_density",v)}/>
        {choices.map(({link,name,sources})=>{
          const selected = typeof row[link]==="string" ? row[link] : "";
          if (!sources.length && !selected) return null;
          const label = k+" reuse "+name;
          return <label key={link}>{label}
            <select aria-label={label} value={selected} onChange={event=>set(link,event.currentTarget.value)}>
              <option value="">Not provided</option>
              {assignmentOptions(sources)}
              {selected && !sources.some(source=>source.id===selected) &&
                <option value={selected}>{selected} · Incomplete assignment</option>}
            </select>
          </label>;
        })}
        <button type="button" onClick={()=>onChange(list.filter((_,n)=>n!==i))}>Remove {k}</button>
      </fieldset>;
    })}
    <button type="button" onClick={()=>onChange([...list,{}])}>Add test input</button>
    <TemplateFill name="Test input" noun="pipe" list={list} keyName="element" targets={targets}
      onChange={onChange} omit={["id",...links]}/>
  </>;
}

const pair = "Contents and density";

function StoredInput({row,records}: {row:TableRow;records:readonly TableRow[]}) {
  const [field,setField] = useState("");
  const options = reuseChoices(records,row.fields.element?.entered?.value).filter(option=>option.sources.length);
  const reuse = options.find(option=>option.label===field);
  const separate = ownFields.filter(key=>!row.fields.reuse_contents?.entered || !key.startsWith("contents_"));
  const prior = reuseOptions.find(option=>option.fields.includes(field===pair ? "contents_name" : field));
  const units = field==="temperature" ? ["degC","degF","K","degR"] :
    field==="pressure" ? ["Pa","kPa","MPa","bar","psi"] : ["kg/m^3","lb/in^3"];
  function change(data:FormData):Change {
    const values = reuse ? {[reuse.link]:text(data,"assignment")} : field===pair ?
      {contents_name:text(data,"contents"),contents_density:quantity(data,"replacement")} :
      {[field]:field==="contents_name" ? text(data,"replacement") : quantity(data,"replacement")};
    const remove = (reuse ? reuse.fields : prior ? [prior.link] : []).filter(key=>row.fields[key]?.entered);
    return {operation:"set_field",arguments:{target:row.id,record:row.kind,values,...(remove.length ? {remove} : {})}};
  }
  return <>
    <Current row={row}/>
    <Text label="Test field" value={field} choices={[...separate,pair,...options.map(option=>option.label)]} onChange={setField}/>
    {field && <Commit key={field} label="Change test value" build={change}>
      {reuse ? <>
        <label>Operating assignment
          <select aria-label="Operating assignment" name="assignment" required defaultValue="">
            <option value="">Choose…</option>
            {assignmentOptions(reuse.sources)}
          </select>
        </label>
        <small>Use this assignment instead of the separate test {reuse.name}.
          {reuse.link==="reuse_contents" && " This replaces both the name and density."}</small>
      </> : <>
        {prior && row.fields[prior.link]?.entered && <small>Entering a separate value stops reuse for this quantity.</small>}
        {field===pair && <Input name="contents" label="New test contents" required/>}
        <Input name="replacement" label={field==="pressure" ? "New gauge pressure" :
          field===pair ? "New test density" : "New test value"} required units={field==="contents_name" ? undefined : units}/>
      </>}
    </Commit>}
    <Commit label="Remove test input" build={()=>({operation:"assign_test_values",arguments:{target:row.id}})}/>
  </>;
}

export function LoadReferenceStateInputs({records,loadCase}:Props) {
  const [list,setList] = useState<DraftRecord[]>([]);
  const [selected,setSelected] = useState<string>();
  const inventory = useId();
  const stored = assignments(records,loadCase.id);
  const cases = records.filter(row=>row.kind==="case" && row.id!==loadCase.id && assignments(records,row.id).length);
  return <section aria-label="Test inputs">
    <span id={inventory}>Stored test inputs</span>
    <output aria-labelledby={inventory}>{stored.map(row=>row.id).join(", ") || "None"}</output>
    {stored.map(row=><div key={row.id}>
      <button type="button" aria-expanded={selected===row.id}
        onClick={()=>setSelected(selected===row.id ? undefined : row.id)}>Test input {row.id}</button>
      {selected===row.id && <StoredInput row={row} records={records}/>}
    </div>)}
    <Commit label="Apply test inputs" build={()=>testValueChanges(records,loadCase.id,list)}>
      <p>Use separate test values, or choose operating inputs on the same pipe.</p>
      <ElementStates records={records} list={list} onChange={setList}/>
      {cases.length>0 && <CopyFromCase what="test inputs" cases={cases.map(row=>({value:row.id,label:row.id}))}
        note="Copy replaces this draft. Enter new IDs for the copied values."
        onCopy={id=>{setList(copyTestValues(records,id));return "Test inputs copied from "+id+".";}}/>}
    </Commit>
  </section>;
}

const behaviour = ["as_designed","locked","left_out"];
function participation(data:FormData) {
  return {behaviour:text(data,"behaviour")};
}

function ParticipationFields({suffix}: {suffix:string}) {
  return <>
    <Input name="behaviour" label={"Behaviour"+suffix} options={behaviour} required/>
    <small>Offered · as designed. Select it to enter this choice.</small>
  </>;
}

export function CaseSupportChoices({records,loadCase,offered}: Props) {
  const choices=records.filter(row=>row.kind==="support_choice" && row.fields.case?.entered?.value===loadCase.id);
  const supports=records.filter(row=>row.kind==="support" && !choices.some(c=>c.fields.support?.entered?.value===row.id));
  return <section aria-label="Case support choices">
    {choices.map(row=><article key={row.id}>
      <h4>Support choice {row.id}</h4>
      <Current row={row}/>
      <Commit label={"Change support choice "+row.id} build={data=>({
        operation:"set_field",arguments:{record:"support_choice",target:row.id,values:participation(data)}
      })}>
        <ParticipationFields suffix={" for "+row.id}/>
      </Commit>
      <Commit label={"Remove support choice "+row.id} build={()=>({operation:"delete_support_choice",arguments:{target:row.id}})}/>
    </article>)}
    {offered.has("create_support_choice") && <Commit label="Add support choice" build={data=>({
      operation:"create_support_choice",arguments:{target:text(data,"choiceId"),position:records.length,
        values:{case:loadCase.id,support:text(data,"support"),...participation(data)}}
    })}>
      <Input name="choiceId" label="Support choice ID" required/>
      <Input name="support" label="Case support" options={supports.map(row=>row.id)} required/>
      <ParticipationFields suffix=""/>
    </Commit>}
  </section>;
}
