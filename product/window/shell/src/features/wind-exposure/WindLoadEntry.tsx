import {useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import {Current, Input, quantity, text} from "../entry/controls.js";
import type {Change, EntryProps} from "../entry/types.js";
import {primitiveUnitField} from "../load-cases/primitiveLoadVocabulary.js";

const uniform = "Uniform pressure";
const profile = "Existing profile";
const units = (field:string)=>primitiveUnitField({kind:"wind_load",fields:{}},field);

export function canCreateWind(offered:EntryProps["offered"]) {
  const op = offered.get("create_primitive_load")?.operation as
    {action?:string; record?:{default?:string;alternatives?:string[]}}|undefined;
  return op?.action==="create" && (op.record?.default==="wind_load" || op.record?.alternatives?.includes("wind_load")===true);
}

export function windLoad(data:FormData, position:number, exposure:Record<string,string[]>):Change {
  const source = text(data,"pressureSource");
  if (source!==uniform && source!==profile) throw Error("Choose a wind pressure source.");
  const pressure = source===uniform ? {uniform_pressure:quantity(data,"uniform_pressure")} : {profile:text(data,"profile")};
  return {operation:"create_primitive_load",arguments:{
    target:text(data,"loadId"),position,record:"wind_load",case:text(data,"case"),
    values:{...exposure,...pressure,axes:text(data,"axes"),shape_factor:quantity(data,"shape_factor"),
      direction_x:quantity(data,"direction_x"),direction_y:quantity(data,"direction_y"),direction_z:quantity(data,"direction_z")}
  }};
}

export function ProfileReadings({records,id}:{records:readonly TableRow[];id:unknown}) {
  const source = records.find(row=>row.kind==="wind_profile" && row.id===id);
  if (!source) return null;
  const levels = records.filter(row=>row.kind==="wind_level" && row.fields.profile?.entered?.value===id);
  return <>
    <Current row={source} fields={[...new Set([...Object.keys(source.fields),"datum_elevation","reference_density","drag_coefficient"])]}/>
    <small>Each level can specify pressure or speed. Elevations follow the signed project up direction.</small>
    {levels.length ? levels.map(row=><Current key={row.id} row={row}
      fields={[...new Set([...Object.keys(row.fields),"profile","elevation","pressure","speed"])]}/>) :
      <p>No levels recorded for this profile.</p>}
  </>;
}

export function WindLoadEntry({records}:Pick<EntryProps,"records">) {
  const [source,setSource] = useState("");
  const [chosen,setChosen] = useState("");
  const ids = (kind:string)=>records.filter(row=>row.kind===kind).map(row=>row.id);
  const profiles = ids("wind_profile");
  return <>
    <Input name="case" label="Load case" options={ids("case")} required/>
    <Input name="loadId" label="Wind load ID" required/>
    <Input name="pressureSource" label="Wind pressure source" options={profiles.length ? [uniform,profile] : [uniform]}
      required onChoice={(_,value)=>{setSource(value);setChosen("");}}/>
    {!profiles.length && <small>No wind profile is stored in this model.</small>}
    {source===uniform && <Input name="uniform_pressure" label="Uniform wind pressure" units={units("uniform_pressure")} required/>}
    {source===profile && <>
      <Input name="profile" label="Wind profile" options={profiles} onChoice={(_,value)=>setChosen(value)} required/>
      <small>This links the load to a stored profile. Its levels stay unchanged.</small>
      <ProfileReadings records={records} id={chosen}/>
    </>}
    <Input name="shape_factor" label="Shape factor" units={units("shape_factor")} required/>
    <Input name="axes" label="Axes" options={["model"]} required/>
    <small>Enter all three direction components, including zeros. At least one must be nonzero.</small>
    {["x","y","z"].map(axis=><Input key={axis} name={"direction_"+axis} label={"Wind direction "+axis.toUpperCase()}
      units={units("direction_"+axis)} required/>)}
  </>;
}
