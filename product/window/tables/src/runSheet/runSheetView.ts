import {axes,display,entered,idsForNumber,elements,numberText,supportIdFor,value,
  type Key,type Row,type RunSheetNumbering,type Sheet,type Source} from "./runSheetModel.js";
import {fieldLabel,sourceText} from "../engineering/tableState.js";
import {supportKinds} from "./runSheetComponents.js";
import {cell,columns,owner,visibleRows,type Column,type Offers,type Typed} from "./runSheetLedger.js";

function credit(source:Source,compact=false) {
  const {origin,author,pending,confirmation,note}=source;
  let text=sourceText(source);
  if (!confirmation && note===undefined) {
    if (origin.kind==="carried") text="Carried from "+origin.record;
    if (origin.kind==="entered") text=compact ? author : "Entered by "+author;
  }
  return text+(pending ? " · pending" : "");
}

export function pendingValues(rows:readonly Row[]) {
  const entries=new Map<string, Map<string,string>>();
  for (const row of rows) {
    const pending = new Map<string,string>();
    for (const [field,{entered}] of Object.entries(row.fields ?? {})) {
      if (entered?.source?.pending) {
        pending.set(field,row.id+" · "+fieldLabel(row.kind,field)+" "+display(entered.value)+" · "+sourceText(entered.source));
      }
    }
    if (pending.size) entries.set(row.id,pending);
  }
  return entries;
}

export function rowsOf(sheet: Sheet) {
  const rows=sheet.document.records;
  const byId=new Map<string,Row>(rows.map(row=>[row.id,row]));
  const points=new Map<string,readonly (number|null)[]>(sheet.geometry.points.map(point=>[point.id,point.metres]));
  const supports=new Map<string, {id: string; text: string}[]>();
  for (const row of rows.filter(item=>item.kind==="support")) {
    const key=String(value(row,"node"));
    const group=supports.get(key) || [];
    const family=String(value(row,"family"));
    group.push({id: row.id, text: row.id+" · "+(supportKinds.get(family) || family)});
    supports.set(key,group);
  }
  const lines=visibleRows(sheet).map(row=>{
    const start=display(value(row,"from_node")), end=display(value(row,"to_node"));
    const a=points.get(start), b=points.get(end);
    const delta=axes.map((_,i)=>{
      const first=a?.[i],last=b?.[i];
      if (first==null) return "—";
      if (last==null) return "—";
      return String(last-first);
    });
    const node=byId.get(end);
    const label=node && display(value(node,"number"));
    const section=value(row,"use_pipe_section")===false ? "Without section" : display(value(row,"section"));
    return {row,start,end,delta,label:label || "",section,material:display(value(row,"material")),
      name:display(value(row,"name")), title:elements.get(row.kind)!, loads:[] as (Key & {node:string})[],
      startSupports:supports.get(start) || [],endSupports:supports.get(end) || []};
  });
  // Why: All three branches can share an attachment. Show the load once, on the same row navigation uses.
  const at=new Map<string,typeof lines[number]>();
  for (const line of lines) if (!at.has(line.end)) at.set(line.end,line);
  for (const line of lines) if (!at.has(line.start)) at.set(line.start,line);
  for (const row of rows) {
    if (row.kind!=="point_load" && row.kind!=="occasional_load") continue;
    const node=value(row,"node");
    if (typeof node==="string") at.get(node)?.loads.push({id:row.id,kind:row.kind,node});
  }
  return lines;
}

/** Select the element ending at the site. At the start of a run only an outgoing row may exist. */
export function layoutPlace(sheet: Sheet, rows: ReturnType<typeof rowsOf>, key?: Key) {
  if (!key) return;
  const match = rows.find(line => line.row.kind === key.kind && line.row.id === key.id);
  if (match) return match.row;
  const record = sheet.document.records.find(row => row.kind === key.kind && row.id === key.id);
  if (!record) return;
  const node = record.kind === "node" ? record.id : value(record, "node");
  if (typeof node !== "string" || !node) return;
  return (rows.find(line => line.end === node) ?? rows.find(line => line.start === node))?.row;
}

export function details(sheet:Sheet,row:Row) {
  const rows=sheet.document.records;
  const data:{label:string;text:string;origin:string;column?:Column}[]=[];
  const shown=new Set<string>();
  for (const column of columns(rows)) {
    const record=owner(rows,row,column);
    if (!record) continue;
    const entry=entered(record,column.field);
    if (!entry) continue;
    data.push({label:column.label,text:display(entry.value),origin:credit(entry.source),column});
    if (record===row) shown.add(column.field);
  }
  for (const [name,field] of Object.entries(row.fields ?? {})) {
    if (!field.entered) continue;
    if (shown.has(name)) continue;
    const {source,value:amount}=field.entered;
    const label=name==="branch_node" ? "Stored branch node" : name.replaceAll("_"," ");
    data.push({label,text:display(amount),origin:credit(source,true)});
  }
  return data;
}

export function newRow(sheet:Sheet,n: number,numbering:RunSheetNumbering) {
  const last=visibleRows(sheet).at(-1);
  const from=last ? display(value(last,"to_node")) : "";
  const ids=idsForNumber(numbering,n);
  return {
    from,number:numberText(numbering,n),nodeId:ids.node,pipeId:ids.pipe,
  };
}

export function newSupport(selected:Key | undefined) {
  const node=selected && selected.kind==="node" ? selected.id : "";
  return {node,id:node ? supportIdFor(node) : ""};
}

export function carryCell(input:Typed, proposed:Offers, column:Column) {
  return cell(input,proposed,column.key);
}
