import type { ResultBasis, SolveIdentity, SolvedView, ViewArray, ViewQuantity, ViewReading } from "@swbpipe/app";
import { sameSolve, verifyArray, type ViewHost } from "./arraySource.js";
import { field } from "./geometry.js";
import { verifyPublication } from "./resultGroups.js";

type Label = {kind:string; name:string|null; number?:string; member?:string};
type Anchor = Readonly<{windowKey:number; openedAt?:number; projectRevision:number; ordinal:number; id:string}>;
type Reply = {identity:SolveIdentity; current:false; project_revision:number; ordinal:number; id:string};
type Page = {
  kind:string; basis:ResultBasis|{model:true}; offset:number; limit:number; total:number; next:number|null;
  names:Record<string,Label>; array:Omit<ViewArray,"current"|"names">;
};
type Read = (query:object, signal:AbortSignal)=>Promise<Reply>;
export type RecordedDrawing = Anchor & Readonly<{
  view:SolvedView;
  initial:ViewArray;
  group:(kind:string,basis:ResultBasis|null,signal:AbortSignal)=>Promise<ViewArray>;
}>;

function freeze(value:unknown) {
  if (!value || typeof value!=="object") return;
  Object.freeze(value);
  for (const child of Object.values(value)) freeze(child);
}

function matches(actual:ResultBasis|null, basis:ResultBasis|null) {
  return basis ? actual?.ref_type===basis.ref_type && actual.ref_id===basis.ref_id : actual===null;
}

async function collect(read:Read,view:SolvedView,item:ViewQuantity,rows:number,signal:AbortSignal):Promise<ViewArray> {
  const {kind,basis,count}=item;
  const names:Record<string,Label>=Object.create(null);
  const records=new Map([view.document.project,...view.document.records].map(record=>[record.id,record]));
  const entries:ViewReading[]=[];
  // Why: Native reply limits apply to a single page. Keep the complete group bounded too.
  let budget=32*1024*1024;
  const encoder=new TextEncoder();
  let limit=1000;
  while (entries.length<count) {
    const offset=entries.length;
    const query={view:"group",kind,basis:basis ?? {model:true},page:{offset,limit}};
    let page:Page;
    try {
      page=(await read(query,signal) as Reply & {page:Page}).page;
    } catch (error) {
      // Why: A page of long source lists can exceed the native reply budget even at the row limit.
      if (limit===1 || !String(error).includes("The recorded drawing exceeds the reply size limit.")) throw error;
      limit=Math.floor(limit/2);
      continue;
    }
    const end=Math.min(count,offset+limit);
    const array=page?.array;
    if (!array?.identity || !page.basis || typeof page.basis!=="object"
        || page.offset!==offset || page.limit!==limit || page.total!==count || page.next!==(end<count ? end : null)
        || page.kind!==kind || !("model" in page.basis ? !basis && page.basis.model===true : matches(page.basis,basis))
        || !sameSolve(array.identity,view) || !Array.isArray(array.entries) || array.entries.length!==end-offset
        || array.entries.some(entry=>entry.ordinal>=rows)
        || !page.names || typeof page.names!=="object" || Array.isArray(page.names)) {
      throw Error("The recorded drawing page does not continue the selected group.");
    }
    budget-=encoder.encode(JSON.stringify(page)).length;
    if (budget<0) throw Error("This quantity exceeds the 32 MiB drawing limit. Its recorded table remains available.");
    verifyPublication({...array,current:false},{...item,count:end-offset});
    for (const [id,label] of Object.entries(page.names)) {
      // Why: Native solved_record prefers a real ID, and only these fittings have component aliases.
      const member=label?.member;
      const record=records.get(member ?? id);
      const invalidAlias=member!==undefined && (records.has(id) || !["bend","valve","flange"].includes(label.kind)
        || id!=="component:"+encoder.encode(member).length+":"+member);
      if (!record || !label || invalidAlias || record.kind!==label.kind || (field(record,"name") ?? null)!==label.name
          || field(record,"number")!==label.number || (names[id] && names[id].member!==label.member)) {
        throw Error("A drawing label disagrees with the recorded model.");
      }
      names[id]=label;
    }
    entries.push(...array.entries);
  }
  const {solve,state,revision}=view;
  const result={identity:{solve,state,revision},current:false,names,entries,quantity:item.quantity,
    sign:item.sign,place:item.place,combine:item.combine};
  verifyArray(result,kind,view,basis);
  freeze(result);
  return result;
}

/** One recorded row anchors geometry, its whole quantity and every additional overlay. */
export async function openRecordedDrawing(host:ViewHost,anchor:Anchor,source:SolveIdentity,rows:number,
  kind:string,basis:ResultBasis|null,isOpen:()=>boolean,signal:AbortSignal):Promise<RecordedDrawing|undefined> {
  const {ordinal,id,projectRevision}=anchor;
  const {solve,state,revision}=source;
  if (!Number.isSafeInteger(ordinal) || ordinal<0 || ordinal>=rows || !id) throw Error("Invalid recorded row.");
  function check(active:AbortSignal) {
    if (active.aborted || !isOpen()) throw Error("The recorded selection is no longer open.");
  }
  const read:Read=async(query,active)=>{
    check(active);
    const reply=await host.send("read_project_drawing",JSON.stringify({solve,state,revision,ordinal,id,query}),
      {model:projectRevision}) as Reply;
    check(active);
    if (!reply?.identity || reply.current!==false || reply.project_revision!==projectRevision || !sameSolve(reply.identity,source)
        || reply.ordinal!==ordinal || reply.id!==id) throw Error("The drawing belongs to another recorded row.");
    return reply;
  };
  const view=await read({view:"geometry"},signal) as Reply & SolvedView;
  if (!sameSolve(view,source) || view.geometry?.revision!==revision || !Array.isArray(view.document?.records)
      || !Array.isArray(view.quantities) || view.quantities.some(q=>!Number.isSafeInteger(q.count) || q.count<=0)
      || view.quantities.reduce((total,q)=>total+q.count,0)!==rows) {
    throw Error("The drawing and recorded solve disagree.");
  }
  freeze(view);
  function publication(kind:string,basis:ResultBasis|null) {
    const list=view.quantities!.filter(item=>item.kind===kind && matches(item.basis,basis));
    if (list.length!==1) throw Error("The recorded quantity is missing or ambiguous.");
    return list[0];
  }
  const selected=publication(kind,basis);
  if (selected.place==="case" || selected.place==="schedule") return;
  const initial=await collect(read,view,selected,rows,signal);
  if (!initial.entries.some(entry=>entry.ordinal===ordinal && entry.row.id===id)) {
    throw Error("The selected row is absent from the recorded quantity.");
  }
  return Object.freeze({...anchor,view,initial,async group(kind:string,basis:ResultBasis|null,active:AbortSignal) {
    check(active);
    const item=publication(kind,basis);
    return item===selected ? initial : collect(read,view,item,rows,active);
  }});
}
