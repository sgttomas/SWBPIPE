import { useLayoutEffect, useRef, useState } from "react";
import type { CommandNotice, DirectCommand } from "../../panels.js";
import type { Session } from "../../session.js";
import { checked, display, Reading, RecordDetails, type Library, type Row } from "./LibraryReading.js";
import { instanceId, reader, requireReply, type Copy } from "./openCopies.js";

type Choice = {pending?:boolean; selected?:string; message?:string; rejected?:Library; error?:string};
type WindowCopies = {
  openedAt?:number;
  sequence:number;
  numbers:Map<string,number>;
  names:Map<string,string>;
  choice:Choice;
  notify?:(choice:Choice)=>void;
  notice?:AbortController;
};
// Why: Commands can open a copy while the panel is hidden. Only its window assigns display numbers.
const windows = new WeakMap<Session["snapshot"],WindowCopies>();

function copiesFor(read: Session["snapshot"]) {
  const openedAt = read().openedAt;
  let store = windows.get(read);
  if (!store || store.openedAt!==openedAt) {
    store = {openedAt,sequence:store?.sequence ?? 0,numbers:new Map(),names:new Map(),choice:{}};
    windows.set(read,store);
  }
  return store;
}

function copyNumber(store: WindowCopies, instance: string) {
  if (!store.numbers.has(instance)) store.numbers.set(instance,++store.sequence);
  return store.numbers.get(instance)!;
}

const reason = (error:unknown)=>error instanceof Error ? error.message : String(error);

export const openForUse: DirectCommand = read=>{
  const store = copiesFor(read);
  if (store.choice.pending) throw Error("A library choice is in progress.");
  store.notice?.abort();
  const notice = new AbortController();
  function feedback(message:string, detail?:string):CommandNotice {
    return {message,detail,until:notice.signal,update(snapshot) {
      // Why: Commands observes the session even without a mounted panel. Abort after React renders.
      if (snapshot.openedAt!==store.openedAt) queueMicrotask(()=>notice.abort());
      return {};
    }};
  }
  const revision = read().view?.revision;
  function publish(choice:Choice) {
    // Why: Keep an undelivered result for the next mount, but never replay one the panel has seen.
    store.choice = choice.pending || !store.notify ? choice : {};
    store.notify?.(choice);
    if (!choice.pending) store.notice = notice;
  }
  publish({pending:true});
  return {
    complete(reply) {
      if (read().openedAt!==store.openedAt) {
        notice.abort();
        return feedback("The project changed.");
      }
      if (revision!==read().view?.revision) {
        const message = "The model changed. Refresh open copies.";
        publish({message});
        return feedback(message);
      }
      if (reply===null) {
        const message = "Open for use cancelled";
        publish({message});
        return feedback(message);
      }
      const file = checked(reply);
      const {instance} = reply as {instance:unknown};
      if (!file.records.length) {
        requireReply(instance===null);
        const message = "Nothing opened. No readable records.";
        publish({rejected:file});
        return feedback(message,display(file.unreadable[0].name));
      }
      requireReply(instanceId(instance));
      store.names.set(instance,file.file);
      const message = "Copy #"+copyNumber(store,instance)+" opened";
      publish({selected:instance});
      const counts = file.unreadable.length ? " · "+file.records.length+" readable · "+file.unreadable.length+" unreadable" : "";
      return feedback(message+counts,display(file.file));
    },
    fail(error) {
      if (read().openedAt===store.openedAt) publish({error:reason(error)});
    },
  };
};

function Issues({file}:{file:Library}) {
  return <div role="alert" className="issue">
    <strong>Could not read from <bdi>{display(file.file)}</bdi></strong>
    <ul>{file.unreadable.map(({name,reason},i)=>
      <li key={i}><bdi>{display(name)}</bdi> — {display(reason)}</li>)}</ul>
  </div>;
}

type Selected = {instance:string; file:Library};
type Result = {row:Row; time:string};

export function LibraryAccess({session,revision}:{session:Session;revision:number}) {
  const store = copiesFor(session.snapshot);
  const [copies,setCopies] = useState<Copy[]>();
  const [selected,setSelected] = useState<Selected>();
  const [record,setRecord] = useState("");
  const [result,setResult] = useState<Result>();
  const [choice,setChoice] = useState(store.choice);
  const [busy,setBusy] = useState(false);
  const [error,setError] = useState("");
  const generation = useRef(0);

  // Why: Changing a selection can invalidate a reply even when the native revision stays the same.
  function reset() {
    ++generation.current;
    setResult(undefined);
    setBusy(false);
    setError("");
    setChoice({});
    store.notice?.abort();
    if (!store.choice.pending) store.choice = {};
  }

  function task() {
    reset();
    setBusy(true);
    const ticket = generation.current;
    const current = ()=>ticket===generation.current && session.snapshot().view?.revision===revision
      && session.snapshot().openedAt===store.openedAt;
    return {current,...reader(session,revision,current)};
  }

  async function refresh(prefer="", notice:Choice={}) {
    const work = task();
    setSelected(undefined);
    setRecord("");
    setCopies(undefined);
    setChoice(notice);
    try {
      const found = await work.discover();
      if (!work.current()) return;
      for (const id of store.numbers.keys()) if (!found.has(id)) {
        store.numbers.delete(id);
        store.names.delete(id);
      }
      for (const id of found.keys()) copyNumber(store,id);
      setCopies([...found.values()].sort((a,b)=>copyNumber(store,a.instance)-copyNumber(store,b.instance)));
      if (prefer) {
        const copy = found.get(prefer);
        if (!copy) throw Error("That copy is no longer open. Choose another copy.");
        const file = await work.contents(copy);
        if (work.current()) {
          store.names.set(prefer,file.file);
          setSelected({instance:prefer,file});
        }
      }
    } catch (e) {
      if (!work.current()) return;
      if (prefer) await refresh("",{error:reason(e)});
      else setError(reason(e));
    } finally {
      if (work.current()) setBusy(false);
    }
  }

  useLayoutEffect(()=>{
    store.notify = next=>{
      if (next.pending) {
        reset();
        setChoice(next);
      } else if (!copies || next.selected) {
        // Why: A panel mounted during a chooser still needs its first discovery after cancellation or failure.
        void refresh(next.selected,next);
      } else setChoice(next);
    };
    return ()=>{delete store.notify;};
  },[store,copies]);

  useLayoutEffect(()=>{
    const initial = store.choice;
    if (!initial.pending) void refresh(initial.selected,initial);
    return ()=>{++generation.current;};
  },[store]);

  async function choose() {
    const action = openForUse(session.snapshot);
    try {
      action.complete(await session.send("open_library_for_use","{}",{model:revision}));
    } catch (e) { action.fail(e); }
  }

  async function act(close:boolean) {
    if (!selected) return;
    const {instance,file} = selected;
    const work = task();
    try {
      if (close) {
        setSelected(undefined);
        setCopies(undefined);
        const answer = await session.send("release_library",JSON.stringify({instance}),{model:revision});
        if (!work.current()) return;
        requireReply((answer as {released:boolean})?.released===true);
        await refresh("",{message:"Closed copy #"+copyNumber(store,instance)});
      } else {
        const row = await work.read(instance,file,record);
        if (work.current()) setResult({row,time:new Date().toLocaleTimeString()});
      }
    } catch (e) {
      if (work.current()) await refresh("",{error:reason(e)});
    } finally {
      if (work.current()) setBusy(false);
    }
  }

  const file = selected?.file;
  const waiting = busy || !!choice.pending;
  const problem = error || choice.error;
  return <section className="library-access" aria-label="Open for this project" aria-busy={waiting}>
    <strong>Open for this project</strong>
    <p>Opening a copy lets the assistant read it until you close it or leave the project. Hiding this panel keeps it open.</p>
    <div className="library-actions">
      <button type="button" className="primary" disabled={waiting} onClick={choose}>Open for use…</button>
      <button type="button" disabled={waiting} onClick={()=>refresh(selected?.instance)}>Refresh</button>
    </div>
    {choice.message && <p role="status">{choice.message}</p>}
    {choice.rejected && <><p>Nothing opened. No readable records.</p><Issues file={choice.rejected}/></>}
    {problem && <p role="alert" className="issue">{display(problem)}</p>}
    <Reading label="Copies at last check" value={copies ? String(copies.length) : busy ? "Checking…" : "Unknown"}/>
    <small>Refresh to check for copies closed through Commands.</small>
    <label>Open copy
      <select value={selected?.instance ?? ""} disabled={!copies?.length || !!choice.pending} onChange={e=>refresh(e.currentTarget.value)}>
        <option value="">Choose a copy</option>
        {copies?.map(copy=><option key={copy.instance} value={copy.instance}>
          {"#"+store.numbers.get(copy.instance)+" · "+display(store.names.get(copy.instance) ?? copy.content_sha256.slice(0,12))}
        </option>)}
      </select>
    </label>
    {selected && <div className="library-identity">
      <Reading label="Copy file" value={display(selected.file.file)}/>
      <Reading label="Copy version" value={display(selected.file.version)}/>
      <Reading label="Copy SHA-256" value={selected.file.content_sha256}/>
    </div>}
    {!!file?.unreadable.length && <Issues file={file}/>}
    {file && <>
      <label>Record to read
        <select value={record} disabled={!!choice.pending} onChange={e=>{reset();setRecord(e.currentTarget.value);}}>
          <option value="">Choose a record</option>
          {file.records.map(row=><option key={row.name} value={row.name}>{display(row.name)}</option>)}
        </select>
      </label>
      <div className="library-actions">
        <button type="button" disabled={waiting || !record} onClick={()=>act(false)}>Read record</button>
        <button type="button" disabled={waiting} onClick={()=>act(true)}>Close this copy</button>
      </div>
    </>}
    {result && <div>
      <p>Last read at {result.time} · revision {revision}</p>
      <RecordDetails row={result.row}/>
    </div>}
  </section>;
}
