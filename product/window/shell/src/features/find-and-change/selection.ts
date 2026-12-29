import type {TableRow} from "@swbpipe/tables";
import {numeric, text} from "../entry/controls.js";
import {keptKey} from "../ordered-range/keptLabel.js";

type Records = readonly TableRow[];
type Kind = "quantity" | "text" | "list" | "flag";
export type Choice = {key:string; kind:Kind};

export function byAttribute(records:Records) {
  const groups = new Map<string,{kept:{name:string;text:string}; ids:string[]}>();
  // Why: Invalid text cannot be represented by a text selector. A leading BOM is part of the bytes.
  const decoder = new TextDecoder("utf-8",{fatal:true,ignoreBOM:true});
  for (const row of records) {
    for (const attribute of row.kept ?? []) {
      let value:string;
      try { value=decoder.decode(Uint8Array.from(attribute.bytes)); }
      catch { continue; }
      const kept={name:attribute.key,text:value};
      const key=JSON.stringify(kept);
      if (!groups.has(key)) groups.set(key,{kept,ids:[]});
      const {ids}=groups.get(key)!;
      if (ids.at(-1)!==row.id) ids.push(row.id);
    }
  }
  return groups;
}

export function fieldsFor(rows:Records) {
  const fields=new Map<string,Choice>();
  function add(key:string,kind:Kind,title=key) {
    fields.set(title+" · "+kind,{key,kind});
  }
  for (const row of rows) {
    for (const [key,cell] of Object.entries(row.fields)) {
      const value=cell.entered?.value;
      if (value!==undefined) add(key,typeof value==="boolean" ? "flag" :
        typeof value==="string" ? "text" : Array.isArray(value) ? "list" : "quantity");
    }
    for (const attribute of row.kept ?? []) {
      add("kept","text");
      add("kept."+attribute.key,"text","kept."+keptKey(attribute.key));
    }
  }
  return fields;
}

function input(data:FormData,name:string,kind:Kind) {
  const raw=text(data,name);
  if (kind==="quantity") return {value:numeric(raw),unit:text(data,name+"Unit")};
  if (kind==="flag") {
    if (raw!=="Yes" && raw!=="No") throw Error("Choose Yes or No.");
    return raw==="Yes";
  }
  if (kind==="list") {
    const list:unknown=JSON.parse(raw);
    if (!Array.isArray(list) || !list.every(item=>typeof item==="string")) {
      throw Error("Enter a list of quoted text values.");
    }
    return list;
  }
  return raw;
}

export function replacement(ids:readonly string[], kept:{name:string;text:string}|undefined,
  field:Choice|undefined, data:FormData) {
  if (!ids.length) throw Error("Choose at least one record.");
  if (!field) throw Error("Choose the field to change.");
  return {operation:"find_and_change",arguments:{target:ids[0],run:{
    range:kept ? {kept} : ids,field:field.key,
    find:input(data,"find",field.kind),replace:input(data,"replace",field.kind),
  }}};
}
