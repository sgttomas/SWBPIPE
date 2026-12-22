import { useEffect, useRef, useState } from "react";
import type { SelectionKey } from "@swbpipe/app";
import { EngineeringTable, keyOf, label, sameRecord } from "@swbpipe/tables";
import type { Panel, PanelProps } from "../../panels.js";
import { PropertyInspector } from "./PropertyInspector.js";
import { NewProperty } from "./NewProperty.js";
import { RecordEntry } from "../entry/RecordEntry.js";
import { read, type Reading } from "./inspectorActions.js";
import { hasDrawingPlace } from "../workspace/modelSelection.js";
import registration from "./panel.json" with {type:"json"};

export function ModelTree({session,snapshot,selected,onSelect}: PanelProps) {
  const {view,pack} = snapshot;
  const [reading, setReading] = useState<Reading>();
  const [failure, setFailure] = useState<string>();
  const [message, setMessage] = useState<string>();
  const [affected, setAffected] = useState<{revision:number; loads:string[]}>();
  const [creation, setCreation] = useState<{revision:number; kind:string}>();
  const [retry, setRetry] = useState(0);
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);

  useEffect(() => {
    if (!view) return;
    let active = true;
    setFailure(undefined);
    read(session,view).then(result => {
      if (active) setReading(result);
    }, reason => {
      if (active) setFailure(String(reason));
    });
    return () => { active = false; };
  }, [session,view,retry]);

  if (!view) return <p>Open a model to browse its records.</p>;
  if (failure) return <div role="alert">{failure} <button onClick={() => setRetry(retry+1)}>Retry</button></div>;
  if (!reading) return <p role="status" aria-busy="true">Reading model records…</p>;
  const current = reading.revision === view.revision && reading.state === view.state;
  const {records,project} = reading.document;
  const row = sameRecord(project,selected) ? project : records.find(item => sameRecord(item,selected));
  const revision = reading.revision;
  const add = creation?.revision === revision ? creation.kind : "";
  const assign = row?.kind === "pipe" && records.some(item => item.kind === "condition") &&
    [...session.offered.values()].some(({operation}) => {
      const spec = operation as {action?:string;record?:unknown} | undefined;
      return spec?.action === "assign" && spec.record === "operating_values";
    });
  const choices = new Map<string,string>();
  for (const [command,info] of session.offered) {
    const spec = info.operation as {action?:string;record?:unknown} | undefined;
    if (spec?.action !== "create") continue;
    if (spec.record === "section" || spec.record === "material" || spec.record === "support") {
      choices.set(spec.record,command);
    } else if (Array.isArray(spec.record) && spec.record.includes("bend")) {
      choices.set("component",command);
    }
  }

  async function send(command: string, args: string) {
    if (pending.current || !current || session.snapshot().view?.revision !== revision) {
      throw Error("The model changed. Review the current value.");
    }
    setMessage(undefined);
    pending.current = true;
    setBusy(true);
    try {
      const history = command === "undo" || command === "redo";
      const reply = await session.send(command,args,history ? {model:revision,pack} : {model:revision}) as
        {model:number; changes?:{affected_loads?:string[]}[]} | undefined;
      const loads = reply?.changes?.flatMap(change => change.affected_loads ?? []);
      if (reply && loads?.length) setAffected({revision:reply.model,loads});
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  const select = (key: SelectionKey) => {
    if (current) {
      setCreation(undefined);
      onSelect?.(key);
    }
  };

  return <div className="model-browser" aria-busy={busy || !current}>
    <div className="record-tools">
      <button type="button" aria-pressed={row === project} disabled={!current}
        onClick={() => select(keyOf(project))}>Project</button>
      {choices.size > 0 && <select aria-label="New record" value={add === "conditions" ? "" : add} disabled={!current || busy}
        onChange={event=>setCreation({kind:event.target.value,revision})}>
        <option value="">New…</option>
        {[...choices.keys()].map(kind=><option key={kind} value={kind}>{label(kind)}</option>)}
      </select>}
      {["undo","redo"].map(command => <button type="button" key={command}
        disabled={!current || busy || !session.offered.has(command)}
        onClick={() => send(command,"{}").catch(reason => setMessage(String(reason)))}>
        {command === "undo" ? "Undo" : "Redo"}
      </button>)}
    </div>
    {message && <div role="alert">{message}</div>}
    {current && affected?.revision === revision && <div role="status">Affected loads · {affected.loads.join(", ")}</div>}
    {!current && <p role="status">Refreshing records…</p>}
    <div className="record-picker" hidden={!current}>
      <EngineeringTable rows={records} selected={selected} onSelect={select}
        editor={current && !add ? {offered:session.offered,revision,busy,send,
          assignConditions: assign ? () => setCreation({kind:"conditions",revision}) : undefined} : undefined}/>
    </div>
    {current && (add ? <div className="record-inspector" key={JSON.stringify([revision,add])}>
      {(add === "support" || add === "component" || add === "conditions") ? <>
        <button type="button" onClick={()=>setCreation(undefined)}>Back to properties</button>
        <RecordEntry session={session} snapshot={snapshot} selected={selected} kind={add}/>
      </> : (add === "material" || add === "section") &&
        <NewProperty kind={add} command={choices.get(add)!} position={records.length} busy={busy}
          send={send} close={()=>setCreation(undefined)}/>}
    </div> : row ? <PropertyInspector key={JSON.stringify([revision,row.kind,row.id])}
      row={row} offered={session.offered} send={send} busy={busy}
      show={hasDrawingPlace(reading.geometry,row) ? () => select(keyOf(row)) : undefined}/>
      : <small>Choose a record to inspect its fields.</small>)}
  </div>;
}

export default {...registration,content:ModelTree,selectionAction:"Inspect selection"} satisfies Panel;
