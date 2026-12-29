import { useLayoutEffect, useRef, useState } from "react";
import { readSources, sameSource, validSource, type Page, type Request, type Source } from "./sourcePage.js";

type Sources = Exclude<Page,{kind:"evaluations"}>;
type Props = {request:Request; page:Sources; index:number};

function sameRow(before:Sources, after:Page, index:number) {
  if (before.kind==="library" && after.kind==="library") {
    const a=before.rows[index], b=after.rows[index];
    return b && a.record===b.record && a.record_kind===b.record_kind && a.field===b.field &&
      a.origin.file===b.origin.file && a.origin.version===b.origin.version &&
      a.origin.record===b.origin.record && a.origin.content_sha256===b.origin.content_sha256;
  }
  if (before.kind!=="runs" || after.kind!=="runs") return false;
  const a=before.rows[index], b=after.rows[index];
  return b && a.run===b.run && a.count===b.count && a.recorded===b.recorded && sameSource(a.source,b.source);
}

const unavailable="Cannot verify the chosen file. The recorded source is unchanged.";
const different="The chosen file did not match this recorded source.";
const unverified="The recorded library entry could not be verified.";

type Quantity={field:string; value:number; unit:string; source:string; dof:string|null};

// Why: The native reader treats U+0085 as whitespace and U+FEFF as nonblank in a quantity’s source note.
function supplied(value:unknown) {
  return typeof value === "string" && /\P{White_Space}/u.test(value);
}

function readable(q:Quantity) {
  return supplied(q.field) && Number.isFinite(q.value) && supplied(q.unit) && supplied(q.source);
}

function compare(page:Sources, index:number, choice:unknown) {
  if (page.kind==="library") {
    const {origin,record_kind,field} = page.rows[index];
    const file = choice as {file:string; version:string; content_sha256:string;
      records:{name:string; kind:string; family:string|null; values:Quantity[]}[];
      unreadable:{name:string}[]};
    if (!file || !Array.isArray(file.records) || !Array.isArray(file.unreadable)) return unavailable;
    if (file.file !== origin.file || file.version !== origin.version ||
        file.content_sha256 !== origin.content_sha256) return different;
    // Why: A diagnostic for a blank key can be called “Record 1”, also a legal readable key.
    const matches = file.records.filter(r => r.name === origin.record);
    const entry = matches[0];
    if (matches.length !== 1 || !Array.isArray(entry.values) || !entry.values.length) return unverified;
    if (entry.kind === "hanger") {
      // Why: The origin names the hardware. Its spring rate also supplies the axis used for placement.
      if ((record_kind !== "support" && record_kind !== "hanger_sizing") || !supplied(entry.family)
          || new Set(entry.values.map(q => q.field)).size !== entry.values.length
          || !entry.values.every(q => readable(q) && (q.field === "spring_stiffness"
            ? q.dof === "UX" || q.dof === "UY" || q.dof === "UZ" : q.dof === null))) return unverified;
      return "The chosen file and record matched at this check. Hanger placement and applied fields were not checked.";
    }
    const direct = entry.kind === "component" ? entry.family :
      entry.kind === "section" || entry.kind === "material" ? entry.kind : undefined;
    const values = entry.values.filter(q => q.field === field);
    return direct === record_kind && (field === null || (values.length === 1 && readable(values[0])))
      ? "The chosen file and record matched at this check. Applied values and units were not compared, nor were source notes."
      : unverified;
  }
  const {source}=page.rows[index];
  const pack=choice as Source;
  if (!validSource(pack) || pack.source!=="saved") return unavailable;
  if (source.source==="draft") {
    return source.opened_from?.[0]===pack.file && source.opened_from?.[1]===pack.content_sha256
      ? "The original file matched at this check. The run still uses the unsaved draft." : different;
  }
  return sameSource(pack,source) ? "The saved pack matched at this check." : different;
}

export function CheckSource({request,page,index}:Props) {
  const {session,revision,offset}=request;
  const [message,show]=useState("");
  const [pending,wait]=useState(false);
  const attempt=useRef(0);
  const command=page.kind==="library" ? "open_library" : "inspect_rule_source";
  const route=session.offered.get(command);
  const personal=route && "handler" in route && route.handler==="choose_open" &&
    route.layers.length===1 && route.layers[0]==="window" && route.arguments &&
    !Object.keys(route.arguments).length;
  useLayoutEffect(()=>{
    function retire() {
      ++attempt.current;
      show("");
      wait(false);
    }
    retire();
    window.addEventListener("pagehide",retire);
    return ()=>{ ++attempt.current; window.removeEventListener("pagehide",retire); };
  },[request,page,index,personal]);
  const pack=page.kind==="runs" ? page.rows[index].source : undefined;
  if (!personal || (pack?.source==="draft" && !pack.opened_from)) return null;
  const label=!pack ? "Check library source " : pack.source==="draft" ?
    "Check original file for run " : "Check pack for run ";

  function stop() {
    ++attempt.current;
    wait(false);
    show("Stopped checking. Source remains unchecked.");
  }
  async function choose() {
    const ticket=++attempt.current;
    const {openedAt}=session.snapshot();
    const current=()=>ticket===attempt.current && session.snapshot().openedAt===openedAt &&
      session.snapshot().view?.revision===revision && session.offered.get(command)===route;
    if (!current()) return;
    wait(true);
    show("");
    try {
      const choice=await session.send(command,"{}",{model:revision});
      if (!current()) return;
      if (choice===null) {
        show("Cancelled. Source remains unchecked.");
        return;
      }
      const result=compare(page,index,choice);
      // Why: The same index can identify a different source after a page size change.
      const fresh=await readSources(request);
      if (current()) show(sameRow(page,fresh,index) ? result : "The recorded source changed. Reopen the list.");
    } catch {
      if (current()) show(unavailable);
    } finally {
      if (ticket===attempt.current) wait(false);
    }
  }
  return <>
    <button type="button" disabled={pending} onClick={choose}>{label}{offset+index+1}</button>
    {pending && <button type="button" onClick={stop}>Stop checking</button>}
    <small role="status">{pending ? "Checking file…" : message}</small>
  </>;
}
