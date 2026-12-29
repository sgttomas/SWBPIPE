import {useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import {Current} from "../entry/controls.js";
import {identityLabel, identityValue, recordLabel} from "../entry/recordOptions.js";
import {OrderedTargets, orderedTargets} from "../model-data/OrderedTargets.js";

type List = "members" | "pressure_regions";
const names = {members:"region members", pressure_regions:"pressure regions"};
export const regionPrompt = "Add a pressure region to this case";

// Why: The native editor permits U+FEFF, which trim() would silently remove.
const lines = (input:string) => input.split(/\r\n?|\n/).map(line => line.replace(/^\p{White_Space}+|\p{White_Space}+$/gu,""));

export function pressureIds(data:FormData, field:List, options:string[], optional=false) {
  if (data.has("picked-"+field)) {
    if (optional && data.getAll(field).length === 1 && data.get(field) === "") return;
    return orderedTargets(data,field);
  }
  const input = data.get(field);
  if (optional && !input) return;
  if (typeof input !== "string") throw Error("Enter "+names[field]+".");
  const ids = lines(input);
  // Why: Textareas normalize CR and CRLF to LF. A single ID may span any
  // contiguous group of rows, even inside a longer list of ordinary IDs.
  const block = "\n"+ids.join("\n")+"\n";
  const typed = new Set(ids);
  for (const id of options) {
    const label = recordLabel(id,field === "members" ? "Choose…" : regionPrompt);
    if ((label !== id && typed.has(label)) ||
        (/[\r\n]/.test(id) && block.includes("\n"+lines(id).join("\n")+"\n"))) {
      throw Error("Ambiguous ID. Choose "+names[field]+" to select the exact records in order.");
    }
  }
  return ids.map(identityValue);
}

export function PressureList({field,options,optional=false}: {field:List;options:string[];optional?:boolean}) {
  const [picking,setPicking] = useState(false);
  const members = field === "members";
  const label = members ? "Region members" : "Pressure region IDs";
  return <>
    <button type="button" onClick={()=>setPicking(!picking)}>{(picking ? "Type " : "Choose ")+names[field]}</button>
    <div hidden={picking}>
      <label>{label} in order, one ID per line
        <textarea name={field} aria-label={label} required={!optional} disabled={picking}/>
      </label>
    </div>
    <fieldset hidden={!picking} disabled={!picking}>
      <legend>{label} in order</legend>
      <input type="hidden" name={"picked-"+field} value="yes"/>
      <OrderedTargets field={field} label={members?"Region member":"Case region"}
        noun={members?"region member":"case region"} options={options} optional={optional}/>
    </fieldset>
  </>;
}

// Keep attribution and pending marks on the native field. Escape each ID only for display.
export function PressureCurrent({row}: {row?:TableRow}) {
  if (!row) return null;
  const isCase = row.kind === "case";
  const fields = {...row.fields};
  for (const key of isCase ? ["pressure_regions"] : ["members","terminals"]) {
    const cell = fields[key];
    const entry = cell?.entered;
    if (entry && Array.isArray(entry.value)) {
      fields[key] = {...cell,entered:{...entry,value:entry.value.map(identityLabel)}};
    }
  }
  return <Current row={{...row,fields}} recordPrompt={isCase ? "Choose…" : regionPrompt}
    fields={isCase ? ["pressure_regions","pressure_condition"] : undefined}/>;
}
