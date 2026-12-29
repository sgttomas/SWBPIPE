import type {TableRow} from "@swbpipe/tables";
import {field} from "../geometry-tools/batchFormSupport.js";
import {sourceKinds} from "../geometry-tools/geometryDraft.js";
import {keptLabel} from "./keptLabel.js";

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
      const key = keptLabel(attribute.key,text,true);
      if (!groups.has(key)) groups.set(key,new Set());
      groups.get(key)!.add(row.id);
    }
  }
  return groups;
}

// Why: A unique adjacent joint determines traversal. At branches the explicit port order takes precedence.
function traversal(parts:string[][]) {
  return [...new Set(parts.flatMap((nodes,i)=>{
    if (nodes.length!==2) return nodes;
    const [a,b]=nodes;
    const previous=parts[i-1], next=parts[i+1];
    if (previous && previous.includes(a)!==previous.includes(b)) return previous.includes(b) ? [b,a] : nodes;
    return next?.includes(a) && !next.includes(b) ? [b,a] : nodes;
  }))];
}

export function nodeRanges(records: readonly TableRow[]) {
  const nodes = records.filter(row=>row.kind==="node");
  const ids = new Set(nodes.map(node=>node.id));
  const byId = new Map(records.map(row=>[row.id,row]));
  const members = new Map<string,string[]>();
  const lines = new Map<string,string[]>();
  const reverse = new Map<string,string[]>();
  for (const end of records) {
    if (end.kind!=="end") continue;
    const owner=field(end,"element");
    if (!owner) continue;
    if (!reverse.has(owner)) reverse.set(owner,[]);
    reverse.get(owner)!.push(end.id);
  }
  function connections(member:TableRow) {
    const direct=["from_node","to_node","run_node","branch_node"].map(key=>field(member,key));
    const ports=member.fields.ends?.entered?.value;
    const ends=[field(member,"closed_end"),...(Array.isArray(ports) ? ports : []),...(reverse.get(member.id) ?? [])];
    for (const id of ends) {
      const end=byId.get(id);
      if (end?.kind==="end") direct.push(field(end,"node"));
    }
    return direct.filter(id=>ids.has(id));
  }
  const kinds = sourceKinds("translate");
  for (const member of records) {
    if (!kinds.includes(member.kind)) continue;
    const replaced = byId.get(field(member,"replaces_span"));
    const named = connections(member);
    if (replaced) named.push(...connections(replaced));
    if (named.length) members.set(member.id,[...new Set(named)]);
  }
  for (const row of records) {
    if (row.kind!=="line") continue;
    const elements = row.fields.elements?.entered?.value;
    if (!Array.isArray(elements) || !elements.length || !elements.every(id=>members.has(id))) continue;
    // Why: A line supplies element order. A joint shared by adjacent elements occurs only once.
    lines.set(row.id,traversal(elements.map(id=>members.get(id)!)));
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
