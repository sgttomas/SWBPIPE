import {useCallback, useEffect, useMemo, useState} from "react";
import type {PanelProps} from "../../panels.js";
import {read, type Reading} from "../model-tree/inspectorActions.js";
import {CommitContext, Current} from "./controls.js";
import {caseDraft} from "./caseDraft.js";
import {encode} from "./encoding.js";
import type {Entry} from "./types.js";

type Host = Pick<PanelProps,"session"|"snapshot"|"selected">;

export function EntryHost({session,snapshot,selected,entry}: Host & {entry:Entry}) {
  const {view} = snapshot;
  const draft = useMemo(caseDraft,[entry,session,snapshot.openedAt]);
  const [value,setValue] = useState<Reading>();
  const [failure,setFailure] = useState("");
  const [retry,setRetry] = useState(0);
  useEffect(() => {
    if (!view) return;
    let attached = true;
    setFailure("");
    read(session,view).then(result => {
      if (attached) { draft.advance(result); setValue(result); }
    },error => {
      if (attached) setFailure(String(error));
    });
    return () => { attached = false; };
  },[session,view,retry,draft]);
  if (!view) return <p>Open a model to enter values.</p>;
  if (failure) return <p role="alert">{failure} <button onClick={() => setRetry(retry+1)}>Retry</button></p>;
  if (!value || value.revision !== view.revision || value.state !== view.state) {
    return <p aria-busy="true">Reading model records…</p>;
  }
  return <Editor draft={draft} key={value.revision} session={session} value={value} entry={entry} selected={selected}/>;
}

function Editor({session,value,entry,selected,draft}: Omit<Host,"snapshot"> & {value:Reading; entry:Entry; draft:ReturnType<typeof caseDraft>}) {
  const [refusal,setRefusal] = useState("");
  const [expanded,setExpanded] = useState(false);
  const [attempt,setAttempt] = useState(0);
  const {revision,document:{records,project}} = value;
  const selection = selected && (selected.kind === "project" ? project :
    records.find(row => row.kind === selected.kind && row.id === selected.id));
  const query = useCallback((name:string,args:Record<string,unknown>) =>
    session.send(name,encode(args),{model:revision}),[session,revision]);
  return <div className="native-entry">
    {selection && <>
      <button type="button" aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
        Selection · {selection.id}
      </button>
      {expanded && <Current row={selection} prefix="Selected "/>}
    </>}
    {refusal && <div role="alert"><span id="entry-status">Entry status</span>{" "}
      <output aria-labelledby="entry-status">Refused</output> · {refusal}
    </div>}
    <CommitContext.Provider value={{session,revision,selected,refused: reason => {
      draft.clear();
      setRefusal(reason);
      setAttempt(previous => previous+1);
    }}}>
      <entry.content draft={draft} key={attempt} revision={revision} records={records} project={project} selected={selected}
        offered={session.offered} read={query}/>
    </CommitContext.Provider>
  </div>;
}
