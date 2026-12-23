import type { ResultBasis, SolvedView, ViewQuantity, ViewArray, ViewReading } from "@swbpipe/app";
import { drawingPlace, stationFraction } from "./resultColourOverlay.js";

export type Publication=ViewQuantity;

// Why: The same kind can occur both in the model and in the case being displayed.
export function quantityKey(kind:string,model:boolean) {
  if (model) return "model:"+kind;
  return kind.includes(":") ? "case:"+kind : kind;
}

export const publicationKey=(item:Publication)=>quantityKey(item.kind,item.basis===null);

export function availableFor(view:SolvedView,basis:ResultBasis) {
  return view.quantities?.filter(item=>!item.basis ||
    (item.basis.ref_type===basis.ref_type && item.basis.ref_id===basis.ref_id));
}

export function verifyPublication(array:ViewArray,item:Publication) {
  if (item.count!==array.entries.length || item.place!==array.place || item.combine!==array.combine ||
      item.quantity!==array.quantity || item.sign!==array.sign) {
    throw Error("The published quantity and its readings disagree for "+item.kind);
  }
}

const fields=["dimension","unit","frame","component","axis","section","station"] as const;
type Field=typeof fields[number] | "reading";
export type Refinement=Partial<Record<Field,string>>;
type Option=Readonly<{field:Field;values:string[];value:string}>;
export type Group=Readonly<{
  item:Publication;
  array:ViewArray;
  options:Option[];
  selected:Refinement;
  target?:ViewReading;
  followed?:ViewReading;
}>;
/** The solver row behind a reading keeps its unit, component, section and station known before any array arrives. */
export type Origin=Pick<ViewReading,"ordinal"|"row">;

function attributes(item:Publication,{row}:Pick<ViewReading,"row">):Record<typeof fields[number],string> {
  const {metadata:meta,unit}=row;
  if (!item.units || !Object.hasOwn(item.units,unit) || !item.units[unit].dimension) throw Error("Undeclared unit for "+row.id);
  const location=meta?.location ?? "";
  const section=meta?.basis.match(/(?:^|;)\s*section_basis=([^;]+)/)?.[1].trim();
  return {
    dimension:item.units[unit].dimension,unit,
    frame:meta?.coordinate_system ?? "",
    component:meta?.component ?? "",
    axis:item.place==="support" ? location.match(/(?:^|:)([ur][xyz])(?: stiffness)?$/i)?.[1] ?? "" : "",
    section:section ?? (item.section==="published_basis" ? "" : item.section),
    station:item.basis && (item.place==="member" || item.place==="connector") ? location : "",
  };
}

/** Several stations are drawn as one value for the member only while no single station is chosen. */
export function summarisesMembers(array:ViewArray,group?:Group) {
  return (array.place==="member" || array.place==="connector") &&
    (!group || group.options.some(option=>option.field==="station" && !option.value && option.values.includes("")));
}

function largest(rows:readonly ViewReading[]) {
  let best=rows[0];
  for (const entry of rows) {
    const value=entry.row.value;
    if (value!==null && (best.row.value===null || Math.abs(value)>Math.abs(best.row.value))) best=entry;
  }
  return best;
}

/** Each choice narrows the next menu to combinations which actually occur in this publication. */
export function refine(array:ViewArray,item:Publication,chosen?:Refinement,ordinal?:number,origin?:Origin):Group {
  verifyPublication(array,item);
  const wanted:Refinement=chosen ?? (origin ? {...attributes(item,origin),reading:origin.row.id} : {});
  const target=ordinal===undefined ? undefined : array.entries.find(row=>row.ordinal===ordinal);
  if (ordinal!==undefined && !target) throw Error("The chosen table row is missing from the drawing array.");
  const options:Option[]=[];
  const selected:Refinement={};
  const facets=new Map(array.entries.map(entry=>[entry,attributes(item,entry)]));
  let entries=array.entries;
  for (const field of fields) {
    const values=[...new Set(entries.map(row=>facets.get(row)![field]))];
    if (!values.length) break;
    const span=field==="station" && values.length>1 && values.every(name=>stationFraction(name)!==null);
    if (span) values.unshift("");
    const requested=wanted[field];
    let value=values[0];
    // Why: Pick the initial face from a single unit and section, never by comparing different dimensions.
    if (target) value=facets.get(target)![field];
    else if (requested!==undefined && values.includes(requested)) value=requested;
    else if (field==="component" && values.every(name=>name==="sigma_plus" || name==="sigma_minus")) {
      const section=wanted.section ?? facets.get(entries[0])!.section;
      const same=entries.filter(row=>facets.get(row)!.section===section);
      if (same.length) value=facets.get(largest(same))!.component;
    }
    selected[field]=value;
    if (values.length>1) {
      options.push({field,values,value});
      if (!(span && !value)) entries=entries.filter(row=>facets.get(row)![field]===value);
    }
  }
  // Why: Several rods can publish the same component at the same connector and station.
  if (item.place==="connector") {
    const places=new Set<string>();
    const repeated=entries.some(entry=>{
      const key=JSON.stringify([drawingPlace(entry,array.names),entry.row.metadata?.location]);
      if (places.has(key)) return true;
      places.add(key);
      return false;
    });
    if (repeated) {
      const values=entries.map(entry=>entry.row.id);
      const value=target?.row.id ?? (wanted.reading && values.includes(wanted.reading) ? wanted.reading : values[0]);
      selected.reading=value;
      options.push({field:"reading",values,value});
      entries=entries.filter(entry=>entry.row.id===value);
    }
  }
  const followed=target ?? entries.find(entry=>entry.ordinal===origin?.ordinal && entry.row.id===origin.row.id);
  return {item,options,selected,target,followed,array:{...array,entries}};
}
