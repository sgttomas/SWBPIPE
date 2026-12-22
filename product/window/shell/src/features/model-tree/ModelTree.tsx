import { useEffect, useRef, useState } from "react";
import type { SelectionKey } from "@swbpipe/app";
import { EngineeringTable, keyOf, sameRecord } from "@swbpipe/tables";
import type { Panel, PanelProps } from "../../panels.js";
import { PropertyInspector } from "./PropertyInspector.js";
import { read, type Reading } from "./inspectorActions.js";
import { hasDrawingPlace } from "../workspace/modelSelection.js";
import registration from "./panel.json" with {type:"json"};

export function ModelTree({session,snapshot,selected,onSelect}: PanelProps) {
  const {view,pack} = snapshot;
  const [reading, setReading] = useState<Reading>();
  const [failure, setFailure] = useState<string>();
  const [message, setMessage] = useState<string>();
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

  async function send(command: string, args: string) {
    if (pending.current || !current || session.snapshot().view?.revision !== revision) {
      throw Error("The model changed. Review the current value.");
    }
    setMessage(undefined);
    pending.current = true;
    setBusy(true);
    try {
      const history = command === "undo" || command === "redo";
      await session.send(command,args,history ? {model:revision,pack} : {model:revision});
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }

  const select = (key: SelectionKey) => {
    if (current) onSelect?.(key);
  };

  return <div className="model-browser" aria-busy={busy || !current}>
    <div className="record-tools">
      <button type="button" aria-pressed={row === project} disabled={!current}
        onClick={() => select(keyOf(project))}>Project</button>
      {["undo","redo"].map(command => <button type="button" key={command}
        disabled={!current || busy || !session.offered.has(command)}
        onClick={() => send(command,"{}").catch(reason => setMessage(String(reason)))}>
        {command === "undo" ? "Undo" : "Redo"}
      </button>)}
    </div>
    {message && <div role="alert">{message}</div>}
    {!current && <p role="status">Refreshing records…</p>}
    <div className="record-picker" hidden={!current}>
      <EngineeringTable rows={records} selected={selected} onSelect={select}/>
    </div>
    {current && (row ? <PropertyInspector key={JSON.stringify([revision,row.kind,row.id])}
      row={row} offered={session.offered} send={send} busy={busy}
      show={hasDrawingPlace(reading.geometry,row) ? () => select(keyOf(row)) : undefined}/>
      : <small>Choose a record to inspect its fields.</small>)}
  </div>;
}

export default {...registration,content:ModelTree,selectionAction:"Inspect selection"} satisfies Panel;
