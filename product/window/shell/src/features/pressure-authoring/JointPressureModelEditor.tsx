import {RecordOptions} from "../entry/recordOptions.js";
import { useState } from "react";
import type { TableRow } from "@swbpipe/tables";
import { Commit, Current, Input, quantity, text } from "../entry/controls.js";
import type { EntryProps, Change } from "../entry/types.js";
import { isPressureV3 } from "./pressureContract.js";

export function JointPressureModelEditor({project,records}: EntryProps) {
  const [id,setId] = useState("");
  const components = records.filter(row => row.kind === "expansion_joint");
  const component = components.find(row => row.id === id);
  if (!isPressureV3(project) || !components.length) return null;
  return <details open className="inspector-details" data-testid="joint-pressure-model-details">
    <summary>Joint pressure model</summary>
    <label>Expansion joint
      <select aria-label="Expansion joint" value={id} onChange={event => setId(event.target.value)}>
        <RecordOptions ids={components.map(row => row.id)}/>
      </select>
    </label>
    {component && <Editor key={component.id} component={component}/>}
  </details>;
}

const pressureFields = ["effective_area","thrust_basis","pressure_thrust_reference"];
export function jointEdit(component:TableRow,kind:string,data:FormData):Change {
  const values: Record<string,unknown> = {pressure_model:kind};
  const remove:string[] = [];
  if (kind === "constant_effective_area_reference_v1") {
    values.effective_area = quantity(data,"effective_area");
    if (!(Number(data.get("effective_area")) > 0)) throw Error("Enter a positive joint effective area.");
    values.thrust_basis = text(data,"thrust_basis");
    values.pressure_thrust_reference = text(data,"pressure_thrust_reference");
  } else if (kind === "unpressurized") {
    remove.push(...pressureFields.filter(key => component.fields[key]?.entered));
  } else throw Error("Select a supported joint pressure model.");
  return {operation:"set_field",arguments:{target:component.id,record:component.kind,values,...(remove.length ? {remove} : {})}};
}

function Editor({component}:{component:TableRow}) {
  const [kind,setKind] = useState("");
  return <section aria-label="Joint pressure model"><h3>Joint pressure model</h3>
    <p>The effective area is explicit user data. Pressure magnitude comes from the case region that lists this connector.</p>
    <Current recordPrompt="Choose…" row={component} fields={["pressure_model",...pressureFields]}/>
    <Commit label="Apply joint pressure model" build={data => jointEdit(component,kind,data)}>
      <label>Joint pressure model kind
        <select aria-label="Joint pressure model kind" value={kind} onChange={event => setKind(event.target.value)}>
          <option value="">Choose…</option>
          <option>unpressurized</option><option>constant_effective_area_reference_v1</option>
        </select>
      </label>
      {kind === "unpressurized" && <p>This removes any stored effective area, thrust basis and area source.</p>}
      {kind === "constant_effective_area_reference_v1" && <>
        <Input name="effective_area" label="Joint effective area" units={["m^2","mm^2","in^2"]} required/>
        <Input name="thrust_basis" label="Joint pressure basis" options={["internal_differential_zero_external_v1"]} required/>
        <Input name="pressure_thrust_reference" label="Joint area source reference" required/>
      </>}
    </Commit>
  </section>;
}
