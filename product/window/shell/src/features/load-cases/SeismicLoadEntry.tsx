import {useId, useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import {Commit, Input, quantity, text} from "../entry/controls.js";
import type {EntryProps} from "../entry/types.js";
import {primitiveUnitField} from "./primitiveLoadVocabulary.js";

// Why: Seismic entry uses the full IF-02 element_list even when a component has no solve mapping.
const memberKinds = new Set(["pipe","bend","tee","branch","reducer","valve","flange",
  "expansion_joint","rigid","olet","instrument","cap","unclassified"]);
const direct = "Acceleration";
const multiples = "Gravity multiples";
const axes = ["x","y","z"];
const units = (field:string)=>primitiveUnitField({kind:"seismic_load",fields:{}},field);

export function canEnterSeismicLoad(offered:EntryProps["offered"]) {
  const operation = offered.get("create_primitive_load")?.operation as
    {action?:string;record?:{alternatives?:string[]}}|undefined;
  return operation?.action==="create" && operation.record?.alternatives?.includes("seismic_load")===true;
}

// Why: An omitted component and a zero have different meanings, even after reopening a model.
export function seismicFields(row:TableRow) {
  return [...new Set([...Object.keys(row.fields),"elements","axes",...axes.map(axis=>"acceleration_"+axis),
    ...axes.map(axis=>"g_"+axis),"gravity"])];
}

export function SeismicSolveStatus({records,adding}:Pick<EntryProps,"records"> & {adding:boolean}) {
  const id = useId();
  const present = records.some(row=>row.kind==="seismic_load");
  if (!present && !adding) return null;
  return <p><strong id={id}>Seismic solve availability</strong>{" "}
    <output aria-labelledby={id}>{present
    ? "This model contains a seismic load. Solve is unavailable. Earlier results do not include this load."
    : "You can save a seismic load. Adding it prevents solving the model."}</output></p>;
}

export function SeismicLoadEntry({records}:Pick<EntryProps,"records">) {
  const [basis,setBasis] = useState("");
  const [count,setCount] = useState(1);
  const members = records.filter(row=>memberKinds.has(row.kind)).map(row=>row.id);
  const useGravity = basis===multiples;
  const fields = axes.map(axis=>(useGravity ? "g_" : "acceleration_")+axis);
  return <Commit label="Add seismic load" build={data=>{
    const selected = Array.from({length:count},(_,i)=>text(data,"member"+i));
    if (new Set(selected).size!==selected.length) throw Error("Choose each member only once.");
    const components = fields.filter(key=>data.get(key) || data.get(key+"Unit"));
    if (!components.length) throw Error("Enter at least one acceleration or gravity multiple.");
    return {operation:"create_primitive_load",arguments:{
      target:text(data,"loadId"),position:records.length,case:text(data,"case"),record:"seismic_load",
      values:{axes:text(data,"axes"),elements:selected,
        ...Object.fromEntries(components.map(key=>[key,quantity(data,key)])),
        ...(useGravity ? {gravity:quantity(data,"gravity")} : {})}
    }};
  }}>
    <Input name="case" label="Load case" options={records.filter(row=>row.kind==="case").map(row=>row.id)} required/>
    <Input name="loadId" label="Load ID" required/>
    {Array.from({length:count},(_,i)=>
      <Input key={i} name={"member"+i} label={"Member "+(i+1)} options={members} required/>)}
    {count<members.length && <button type="button" onClick={()=>setCount(count+1)}>Add member</button>}
    {count>1 && <button type="button" onClick={()=>setCount(count-1)}>Remove last member</button>}
    <Input name="axes" label="Axes" options={["model"]} required/>
    <Input name="basis" label="Seismic input" options={[direct,multiples]} onChoice={(_,value)=>setBasis(value)} required/>
    {basis && <div key={basis}>
      <small>Leave both value and unit blank to omit a component. Enter 0 to specify zero.</small>
      {fields.map((key,i)=><Input key={key} name={key} units={units(key)}
        label={(useGravity ? "g multiple " : "Acceleration ")+axes[i].toUpperCase()}/>)}
      {useGravity && <Input name="gravity" label="Gravity" units={units("gravity")} required/>}
    </div>}
  </Commit>;
}
