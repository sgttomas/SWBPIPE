import type { ViewReading } from "@swbpipe/app";
import type { GeometryIndex } from "./geometry.js";

const meanings = {
  "Lifted off":[1,"△"], "Resting":[2,"▲"],
  "Open":[3,"□"], "Closed":[4,"■"],
  "Out of contact":[5,"○"], "Holding":[6,"◆"], "Sliding":[7,"▶"],
  "Inactive":[1,"▽"], "Active":[2,"▼"],
} as const;
export type StateName=keyof typeof meanings;
export const stateSymbol=(state:StateName)=>meanings[state][1];
export const stateSlot=(state:StateName)=>meanings[state][0];

export function supportState(family:string,entry:ViewReading):StateName|undefined {
  const {value,metadata}=entry.row;
  if (value===null) return;
  const token=metadata?.basis.match(/(?:^|;)\s*final_state=([^;]+)/)?.[1].trim();
  const code=["inactive","active","sticking","sliding"][value];
  if (code && (!token || token===code)) {
    if (family==="friction") {
      if (value===0) return "Out of contact";
      if (value===2) return "Holding";
      if (value===3) return "Sliding";
    } else if (value===0 || value===1) {
      if (family==="rest") return value ? "Resting" : "Lifted off";
      if (family==="gap") return value ? "Closed" : "Open";
      return value ? "Active" : "Inactive";
    }
  }
  throw Error("Inconsistent support state at "+entry.row.entity_ref);
}

export function statesFor(index:GeometryIndex,entries:readonly ViewReading[]) {
  const families=new Map(index.supports.map(site=>[site.id,site.family]));
  const states=new Map<string,StateName>();
  const seen=new Set<string>();
  for (const entry of entries) {
    const id=entry.row.entity_ref;
    const family=families.get(id);
    if (!family) throw Error("Unknown support in state reading at "+id);
    if (seen.has(id)) throw Error("Ambiguous support state at "+id);
    seen.add(id);
    const name=supportState(family,entry);
    if (name) states.set(id,name);
  }
  return states;
}
