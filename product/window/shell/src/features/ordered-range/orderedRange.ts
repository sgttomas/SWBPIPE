import type {TableRow} from "@swbpipe/tables";
import {field} from "../geometry-tools/batchFormSupport.js";
import {sourceKinds} from "../geometry-tools/geometryDraft.js";

export function appendRange(ids: readonly string[], added: readonly string[]) {
  return [...new Set([...ids,...added])];
}

export function moveInRange(ids: readonly string[], index: number, by: -1 | 1) {
  const next = [...ids];
  if (index >= 0 && index < ids.length && index+by >= 0 && index+by < ids.length) {
    [next[index],next[index+by]] = [next[index+by],next[index]];
  }
  return next;
}

// Why: A name and its exact text choose the records. Whitespace and leading zeros matter.
export function keptRanges(records: readonly TableRow[]) {
  const groups = new Map<string,Set<string>>();
  const decoder = new TextDecoder("utf-8",{fatal:true,ignoreBOM:true});
  for (const row of records) {
    for (const attribute of row.kept ?? []) {
      let text: string;
      try { text = decoder.decode(Uint8Array.from(attribute.bytes)); }
      catch { continue; }
      const key = JSON.stringify(attribute.key)+" = "+JSON.stringify(text);
      if (!groups.has(key)) groups.set(key,new Set());
      groups.get(key)!.add(row.id);
    }
  }
  return groups;
}

export function nodeRanges(records: readonly TableRow[]) {
  const nodes = records.filter(row=>row.kind==="node");
  const ids = new Set(nodes.map(node=>node.id));
  const byId = new Map(records.map(row=>[row.id,row]));
  const members = new Map<string,string[]>();
  const lines = new Map<string,string[]>();
  const kinds = sourceKinds("translate");
  for (const member of records) {
    if (!kinds.includes(member.kind)) continue;
    const replaced = byId.get(field(member,"replaces_span"));
    const ends = ["from_node","to_node","run_node","branch_node"].map(key=>
      field(member,key) || (replaced && field(replaced,key)));
    const named = ends.filter((id):id is string=>!!id && ids.has(id));
    if (named.length) members.set(member.id,[...new Set(named)]);
  }
  for (const row of records) {
    if (row.kind!=="line") continue;
    const elements = row.fields.elements?.entered?.value;
    if (!Array.isArray(elements) || !elements.length || !elements.every(id=>members.has(id))) continue;
    // Why: A line supplies element order. A joint shared by adjacent elements occurs only once.
    lines.set(row.id,[...new Set(elements.flatMap(id=>members.get(id)!))]);
  }
  function attached(id:string) {
    const record = byId.get(id);
    if (!record) return [];
    if (record.kind==="node") return [id];
    if (record.kind==="support") {
      const node = field(record,"node");
      return ids.has(node) ? [node] : [];
    }
    return lines.get(id) ?? members.get(id) ?? [];
  }
  return {nodes,lines,members,attached};
}
