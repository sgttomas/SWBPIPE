import { useState } from "react";
import { fieldType, label } from "@swbpipe/tables";
import { encode, numeric } from "../entry/encoding.js";
import type { SendEdit } from "./inspectorActions.js";

type Kind = "material" | "section";
type Props = {
  kind:Kind; command:string; position:number; busy:boolean; send:SendEdit; close:()=>void;
};

function measurement(kind:Kind,field:string,required:boolean) {
  const spec = fieldType({kind,fields:{}},field);
  if (spec.type !== "quantity") throw Error("Expected units for " + field);
  return <div key={field} className="record-quantity">
    <label>{label(field)}<input name={field} required={required}/></label>
    <label>{label(field)} unit
      <select name={field+"-unit"} required={required}>
        <option value="">Unit…</option>
        {spec.units.map(unit => <option key={unit}>{unit}</option>)}
      </select>
    </label>
  </div>;
}

export function NewProperty({kind,command,position,busy,send,close}:Props) {
  const [failure,setFailure] = useState<string>();
  const [basis,setBasis] = useState("");
  const required = kind === "section" ? ["outside_diameter","wall_thickness"] :
    ["elastic_modulus", ...(basis ? [basis] : [])];
  const optional = kind === "section" ? ["corrosion_allowance","mill_tolerance"] :
    ["density","expansion_coefficient"];
  async function create(data:FormData) {
    try {
      const target = String(data.get("target"));
      const values: Record<string,unknown> = {};
      if (data.get("name")) values.name = data.get("name");
      if (basis === "poisson_ratio") values.constitutive_basis = "homogeneous_isotropic_E_nu_v1";
      for (const field of [...required,...optional]) {
        const value = String(data.get(field));
        const unit = String(data.get(field+"-unit"));
        if (!value && !unit && optional.includes(field)) continue;
        if (!value.trim() || !unit) throw Error("Enter " + label(field) + " and its unit.");
        values[field] = {value:numeric(value),unit};
      }
      await send(command,encode({target,position,values}));
      close();
    } catch (reason) { setFailure(String(reason)); }
  }
  return <form className="record-edit" onSubmit={event => {
    event.preventDefault();
    void create(new window.FormData(event.currentTarget));
  }}>
    <fieldset disabled={busy}>
      <legend>New {kind}</legend>
      <label>{label(kind)} ID<input name="target" autoFocus required/></label>
      {kind === "material" && <label>Elastic properties
        <select value={basis} onChange={event=>setBasis(event.target.value)} required>
          <option value="">Choose…</option>
          <option value="poisson_ratio">Isotropic · E and Poisson ratio</option>
          <option value="shear_modulus">E and shear modulus</option>
        </select>
      </label>}
      {required.map(field=>measurement(kind,field,true))}
      <strong>Optional</strong>
      <label>{label(kind)} name<input name="name"/></label>
      {optional.map(field=>measurement(kind,field,false))}
      {failure && <div role="alert">{failure}</div>}
      <div className="record-tools">
        <button type="submit" className="primary">Create {kind}</button>
        <button type="button" onClick={close}>Cancel</button>
      </div>
    </fieldset>
  </form>;
}
