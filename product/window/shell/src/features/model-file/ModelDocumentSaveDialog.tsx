import { useEffect, useId, useState, useSyncExternalStore } from "react";
import type { Panel, PanelProps } from "../../panels.js";
import { diagnosticList } from "./diagnosticList.js";
import { overview, type Overview } from "./modelDocumentShape.js";
import { chooseModel, fileActions, fileCommand, fileUpdate, saveAsHint } from "./modelDocumentSave.js";
import { declaredSolves } from "./recordedSolves.js";
import registration from "./panel.json" with { type: "json" };

function Reading({label, text}: {label:string; text:string}) {
  const id = useId();
  return <div className="file-reading"><span id={id}>{label}</span><output aria-labelledby={id}>{text}</output></div>;
}

function Errors({items}: {items:string[]}) {
  return <ul role="alert" className="issue">{items.map((message,index) => <li key={index}>{message}</li>)}</ul>;
}

export function ModelDocumentSaveDialog({session, snapshot}: PanelProps) {
  const hint = useId();
  const issue = useId();
  const view = snapshot.view;
  const [data, setData] = useState<Overview>();
  const [loadError, setLoadError] = useState<string[]>();
  const actions = fileActions(session.snapshot);
  const {pending, last:note, cancelled, problem} = useSyncExternalStore(actions.subscribe, actions.snapshot);
  useEffect(() => {
    if (!view) return;
    let obsolete = false;
    setLoadError(undefined);
    async function read(current: NonNullable<typeof view>) {
      try {
        const lines = await overview(session,current);
        if (!obsolete) setData(lines);
      } catch (error) {
        if (!obsolete) setLoadError(diagnosticList(error));
      }
    }
    void read(view);
    return () => { obsolete = true; };
  }, [session,view]);
  if (!view) return <p>Waiting for the native model.</p>;
  const waiting = !!note && view.revision < note.revision;
  const busy = !!pending || waiting;
  const selected = !waiting && data?.state === view.state ? data : undefined;
  const update = note && fileUpdate(note, snapshot);
  const choose = async (opening:boolean) => {
    const action = actions.begin(view, opening);
    if (typeof action === "string") return;
    try {
      action.finish(await chooseModel(session, view, opening));
    } catch (error) {
      action.fail(error);
    }
  };
  return <div className="model-file-panel" aria-busy={busy || (!selected && !loadError)}>
    {session.offered.has("save_model") && <p id={hint}>{saveAsHint} If the name is taken, your edits stay open.</p>}
    <div className="file-actions">
      {session.offered.has("open_model") && <button type="button" disabled={busy} onClick={()=>choose(true)}>
        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M2 15V4h6l2 2h7v3M2 16l3-7h13l-3 7z"/></svg>Open model
      </button>}
      {session.offered.has("save_model") && <button type="button" className="primary" aria-describedby={hint} disabled={busy} onClick={()=>choose(false)}>
        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3 3h11l3 3v11H3zM6 3v5h7V3M6 17v-6h8v6"/></svg>Save model as…
      </button>}
    </div>
    {pending && <p role="status">{pending}</p>}
    {cancelled && <Reading label="File action" text={cancelled}/>}
    {problem && <div><strong id={issue}>File problem</strong>
      <div aria-labelledby={issue}><Errors items={problem}/></div>
    </div>}
    {note && <div className="file-result">
      <Reading label={cancelled || problem ? "Last successful action" : "File action"} text={note.summary}/>
      <Reading label="File name" text={note.file.name}/>
      {update?.note && (waiting ? <p role="status">{update.note}</p>
        : <Reading label="File comparison" text={update.note}/>)}
      {!!note.project?.solves && <Reading label="Recorded solves" text={declaredSolves(note.project.solves)}/>}
      {update?.warning && <p role="alert">{update.warning}</p>}
    </div>}
    {!waiting && loadError && <Errors items={loadError}/>}
    {selected?.groups.map(group => <div key={group.title} className="file-properties">
      <h3>{group.title}</h3>
      {group.readings.map(([label,text])=><Reading key={label} label={label} text={text}/>)}
    </div>)}
    {note && <details className="file-identity">
      <summary>File details</summary>
      <Reading label="File version" text={note.file.schema_version}/>
      <Reading label="Bytes" text={String(note.file.bytes)}/>
      {note.file.sha256 && <Reading label="File SHA-256" text={note.file.sha256}/>}
      <Reading label="Model state" text={note.file.state}/>
    </details>}
  </div>;
}

export default {
  ...registration,
  content: ModelDocumentSaveDialog,
  directCommands: new Map([
    ["open_model", fileCommand(true)], ["save_model", fileCommand(false)],
    ["open_project", fileCommand(true, true)], ["save_project", fileCommand(false, true)],
  ]),
} satisfies Panel;
