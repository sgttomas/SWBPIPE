import {elementIds} from "../model-data/OrderedTargets.js";
import {PressureCurrent, PressureList, pressureIds} from "./PressureList.js";
import {RecordOptions, identityValue, listIdentityLabel} from "../entry/recordOptions.js";
import {useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import type {Change} from "../entry/types.js";
import {Commit, Current, Input, quantity, text} from "../entry/controls.js";

type RegionProps = {
  records: readonly TableRow[];
  region?: TableRow;
  attach: (id:string) => Change;
};

export function regionChanges({records,region,attach}:RegionProps, data:FormData):Change[] {
  const target = region?.id ?? text(data,"id");
  const values:Record<string,unknown> = {};
  const changes:Change[] = [];
  const members = pressureIds(data,"members",elementIds(records),!!region);
  if (members) values.members = members;
  if (!region || data.get("pressure_basis")) values.pressure_basis = text(data,"pressure_basis");
  if (!region || data.get("pressure") || data.get("pressureUnit")) values.pressure = quantity(data,"pressure");
  if (data.get("notes")) values.notes = text(data,"notes");
  if (!region || data.has("replace_terminals")) {
    values.terminals = ["first","last"].map(key => {
      if (!data.has(key+"New")) return identityValue(data.get(key));
      const id = text(data,key+"Id");
      const fields:Record<string,string> = {
        node:identityValue(data.get(key+"Node")),
        element:identityValue(data.get(key+"Element")),
        kind:text(data,key+"Kind"),
      };
      if (data.get(key+"Notes")) fields.notes = text(data,key+"Notes");
      changes.push({operation:"create_end",arguments:{target:id,position:records.length+changes.length,values:fields}});
      return id;
    });
  }
  if (region) {
    if (!Object.keys(values).length) throw Error("Enter a change to the pressure region.");
    changes.push({operation:"set_field",arguments:{target,record:"pressure_region",values}});
  } else {
    changes.push({operation:"create_pressure_region",arguments:{target,position:records.length+changes.length,values}},attach(target));
  }
  return changes;
}

function Terminal({name,index,records,elements}:{
  name:string;index:number;records:readonly TableRow[];elements:string[];
}) {
  const [create,setCreate] = useState(false);
  const [id,setId] = useState("");
  const ends = records.filter(row => row.kind === "end");
  const label = "Terminal "+index;
  return <fieldset><legend>Ordered terminal {index}</legend>
    <button type="button" aria-pressed={create} onClick={() => setCreate(value => !value)}>
      {create ? "Use existing terminal "+index : "Create terminal "+index}
    </button>
    {create && <input type="hidden" name={name+"New"} value="yes"/>}
    {create ? <>
      <Input name={name+"Id"} label={label+" ID"} required/>
      <Input name={name+"Node"} label={label+" node"} options={records.filter(row => row.kind === "node").map(row => row.id)} recordIds required/>
      <Input name={name+"Element"} label={label+" element"} options={elements} recordIds required/>
      <Input name={name+"Kind"} label={label+" kind"} options={["open","closed","equipment","nozzle","branch_open","connected"]} required/>
      <Input name={name+"Notes"} label={label+" provenance"}/>
    </> : <>
      <label>{label}
        <select aria-label={label} name={name} required value={id} onChange={event => setId(event.target.value)}>
          <RecordOptions ids={ends.map(row => row.id)}/>
        </select>
      </label>
      <Current recordPrompt="Choose…" referenceFields={["node","element"]} row={ends.find(row => row.id === id)}/>
    </>}
  </fieldset>;
}

export function RegionForm(props:RegionProps) {
  const {records,region} = props;
  const [replace,setReplace] = useState(false);
  const elements = records.filter(row => ["pipe","bend","expansion_joint"].includes(row.kind)).map(row => row.id);
  const uses = records.filter(row => {
    const list = row.fields.pressure_regions?.entered?.value;
    return row.kind === "case" && Array.isArray(list) && list.includes(region?.id);
  });
  const terminals = region?.fields.terminals?.entered?.value;
  return <>
    {region && <>
      <p>Changes affect all cases using this region · {uses.map(row => listIdentityLabel(row.id,"none")).join(", ") || "none"}</p>
      <PressureCurrent row={region}/>
      {Array.isArray(terminals) && terminals.map(id => <Current key={id} recordPrompt="Choose…" referenceFields={["node","element"]} row={records.find(row => row.id === id)}/>)}
    </>}
    <Commit label={region ? "Apply pressure region" : "Add pressure region"} build={data => regionChanges(props,data)}>
      {!region && <Input name="id" label="Region ID" required/>}
      <p>Pipes, bends and expansion joints · {elements.map(id => listIdentityLabel(id,"none")).join(", ") || "none"}</p>
      <p>You can record other elements as members. The pressure calculation requires the run described above.</p>
      <PressureList field="members" options={elementIds(records)} optional={!!region}/>
      <Input name="pressure_basis" label="Region pressure basis" options={["gauge","absolute"]} required={!region}/>
      <Input name="pressure" label="Region pressure" units={["Pa","kPa","MPa","bar","psi"]} required={!region}/>
      {region && <label><input type="checkbox" name="replace_terminals" checked={replace}
        onChange={event => setReplace(event.target.checked)}/>Replace terminals</label>}
      {(!region || replace) && <>
        <Terminal index={1} name="first" records={records} elements={elements}/>
        <Terminal index={2} name="last" records={records} elements={elements}/>
      </>}
      <Input name="notes" label="Region provenance"/>
    </Commit>
    {region && !uses.length && <Commit label="Delete unused pressure region"
      build={() => ({operation:"delete_pressure_region",arguments:{target:region.id}})}/>}
  </>;
}
