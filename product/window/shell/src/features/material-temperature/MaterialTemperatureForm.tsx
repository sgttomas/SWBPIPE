import {RecordOptions, identityLabel, identityValue} from "../entry/recordOptions.js";
import { MaterialConstitutiveForm, expansionUnits, optionalQuantities, stressUnits } from "../pressure-authoring/PressureAuthoringPanel.js";
import { ExpansionLawsEditor } from "./ExpansionLawsEditor.js";
import { useId, useState } from "react";
import type { TableRow } from "@swbpipe/tables";
import { Commit, Current, Input, text } from "../entry/controls.js";
import type { Change, EntryProps, Entry } from "../entry/types.js";

const temperatureUnits = ["K","C","degC","degF","degR"];

export function MaterialTemperatureForm(props: EntryProps) {
  const inventory = useId();
  const [id,setId] = useState("");
  const materials = props.records.filter(row => row.kind === "material");
  const material = materials.find(row => row.id === id);
  const bases = props.records.filter(row => row.kind === "material_basis");
  return <section aria-label="Material properties">
    <span id={inventory}>Temperature point count</span>{" "}<output aria-labelledby={inventory}>
      {props.records.filter(row => row.kind === "material_point").length}
    </output>
    <label>Material
      <select aria-label="Material" value={id} onChange={event => setId(event.target.value)}>
        <RecordOptions ids={materials.map(row => row.id)}/>
      </select>
    </label>
    {material && <div key={material.id}>
      <MaterialConstitutiveForm read={props.read} material={material}/>
      <TemperatureEditor records={props.records} material={material} bases={bases}/>
      <ExpansionLawsEditor material={material}/>
    </div>}
    <details open><summary>Material bases</summary>
      {bases.map(row => <div key={row.id}>
        <h4>{identityLabel(row.id)}</h4>
        <Current row={row} recordPrompt="Choose…"/>
        <Commit label={"Delete material basis "+identityLabel(row.id)}
          build={() => ({operation:"delete_material_basis",arguments:{target:row.id}})}/>
      </div>)}
      <Commit label="Create material basis" build={data => ({
        operation:"create_material_basis",arguments:{target:text(data,"id"),position:props.records.length,
          values:{name:text(data,"name")}},
      })}>
        <Input label="Material basis ID" name="id" required/>
        <Input label="Material basis name" name="name" required/>
      </Commit>
    </details>
  </section>;
}

const properties = [
  ["temperature", "Temperature", temperatureUnits],
  ["elastic_modulus", "Elastic modulus", stressUnits],
  ["shear_modulus", "Shear modulus", stressUnits],
  ["poisson_ratio", "Poisson ratio", ["1"]],
  ["density", "Density", ["kg/m^3","lb/in^3"]],
  ["expansion_coefficient", "Thermal expansion coefficient", expansionUnits],
  ["engineering_strain", "Engineering strain", ["1"]],
] as const;

export function temperaturePoint(data:FormData, records:readonly TableRow[], material:TableRow, row?:TableRow):Change {
  const target = row?.id ?? text(data,"id");
  const values = optionalQuantities(data,properties.map(([key]) => key));
  if (data.get("basis")) values.basis = identityValue(data.get("basis"));
  if (data.get("notes")) values.notes = text(data,"notes");
  if (row) {
    const remove = data.getAll("remove").map(String);
    if (remove.some(key => key in values)) throw Error("Choose either removal or a replacement for each field.");
    if (!remove.length && !Object.keys(values).length) throw Error("Enter a temperature point change.");
    return {operation:"set_field",arguments:{target,record:row.kind,values,...(remove.length ? {remove} : {})}};
  }
  if (records.some(record => record.id === target)) throw Error("Temperature point IDs must be unique.");
  if (!values.temperature && !values.basis) throw Error("Enter a temperature, choose a basis or supply both.");
  return {operation:"create_material_point",arguments:{target,position:records.length,values:{material:material.id,...values}}};
}

function TemperatureEditor({records,material,bases}:{
  records:readonly TableRow[]; material:TableRow; bases:readonly TableRow[];
}) {
  const rows = records.filter(row => row.kind === "material_point" && row.fields.material?.entered?.value === material.id);
  const [id,setId] = useState("");
  const row = rows.find(item => item.id === id);
  return <section id="temperature-table" tabIndex={-1} aria-label="Material temperature table">
    <h3>Temperature-dependent properties</h3>
    <p>Enter values with their units and provenance. Blank controls keep stored values. Removing a referenced point may be blocked.</p>
    {rows.length === 0 && <p>No temperature points. Add a point to enter temperature-dependent properties.</p>}
    <label>Temperature point
      <select aria-label="Temperature point" value={id} onChange={event => setId(event.target.value)}>
        <RecordOptions ids={rows.map(point => point.id)} prompt="Add a temperature point"/>
      </select>
    </label>
    <Current recordPrompt="Add a temperature point" row={row} referenceFields={["basis"]}/>
    <Commit key={id} label={row ? "Apply temperature point" : "Add temperature point"}
      build={data => temperaturePoint(data,records,material,row)}>
      {!row && <Input name="id" label="Temperature point ID" required/>}
      <Input recordIds name="basis" label="Point basis" options={bases.map(item => item.id)}/>
      {properties.map(([key,label,units]) => <Input key={key} name={key} label={"Point "+label} units={units}/>)}
      <Input name="notes" label="Point provenance"/>
      {row && <details><summary>Clear individual fields</summary>
        {["basis",...properties.map(([key]) => key),"notes"].filter(key => row.fields[key]?.entered).map(key =>
          <label key={key}><input type="checkbox" name="remove" value={key}/>Remove {key.replaceAll("_"," ")}</label>)}
      </details>}
    </Commit>
    {row && <Commit label="Remove temperature point" build={() => ({
      operation:"delete_material_point",arguments:{target:row.id},
    })}/>}
  </section>;
}

export default {title:"Material temperature",content:MaterialTemperatureForm} satisfies Entry;
