import { useState, useSyncExternalStore } from "react";
import { checked, display, familyLabel, kinds, Reading, RecordDetails, type Library } from "./LibraryReading.js";
import { LibraryAccess, openForUse } from "./LibraryAccess.js";
import type { DirectCommand, Panel, PanelProps } from "../../panels.js";
import type { Session } from "../../session.js";
import registration from "./panel.json" with { type: "json" };

type State = {pending?: boolean; file?: Library; error?: string; cancelled?: boolean};

function inspection() {
  let state: State = {};
  const listeners = new Set<() => void>();
  function publish(next: State) {
    state = next;
    for (const update of listeners) update();
  }
  let notice: AbortController | undefined;
  return {
    read: () => state,
    subscribe(update: () => void) {
      listeners.add(update);
      return () => { listeners.delete(update); };
    },
    begin() {
      if (state.pending) throw Error("A library choice is in progress.");
      const previous = state.file;
      notice?.abort();
      notice = new AbortController();
      const {signal} = notice;
      publish({pending:true});
      return {
        complete(reply: unknown) {
          if (reply === null) {
            publish({file:previous, cancelled:true});
            return {message:"Open library cancelled", until:signal};
          }
          const file = checked(reply);
          publish({file});
          return {
            message:"Library · " + file.records.length + " readable · " + file.unreadable.length + " unreadable",
            detail:display(file.file), until:signal,
          };
        },
        fail(reason: unknown) {
          publish({error:reason instanceof Error ? reason.message : String(reason)});
        },
      };
    },
  };
}

// Why: The Commands menu can open a file while the inspection panel is unmounted.
const windows = new WeakMap<Session["snapshot"], ReturnType<typeof inspection>>();
function forWindow(read: Session["snapshot"]) {
  let result = windows.get(read);
  if (!result) {
    result = inspection();
    windows.set(read, result);
  }
  return result;
}

const open: DirectCommand = read => forWindow(read).begin();

function Contents({file}: {file: Library}) {
  const [filter, setFilter] = useState("");
  const query = filter.replace(/^\p{White_Space}+|\p{White_Space}+$/gu,"").toLowerCase();
  const shown = file.records.filter(row => !query ||
    [row.name,kinds.get(row.kind),row.family].join(" ").toLowerCase().includes(query) ||
    [display(row.name),kinds.get(row.kind),familyLabel(row)].join(" ").toLowerCase().includes(query));
  return <>
    <div className="library-identity">
      <Reading label="Library file" value={display(file.file)}/>
      <Reading label="Library version" value={display(file.version)}/>
      <Reading label="Library SHA-256" value={file.content_sha256}/>
    </div>
    <Reading label="Records" value={file.records.length + " readable · " + file.unreadable.length + " unreadable"}/>
    {!!file.unreadable.length && <div role="alert" className="issue">
      <strong>Could not read</strong>
      <ul>{file.unreadable.map(({name,reason},i) => <li key={i}><bdi>{display(name)}</bdi> — {display(reason)}</li>)}</ul>
    </div>}
    {!!file.records.length && <label>Find a record
      <input type="search" value={filter} onChange={e => setFilter(e.currentTarget.value)}
        placeholder="Name, kind or family" />
    </label>}
    {!!file.records.length && !shown.length && <p>No matching records.</p>}
    {shown.map(row => <RecordDetails key={row.name} row={row}/>)}
  </>;
}

export function LibraryInspection({session,snapshot}: PanelProps) {
  const store = forWindow(session.snapshot);
  const state = useSyncExternalStore(store.subscribe,store.read);
  async function choose() {
    if (store.read().pending || !snapshot.view) return;
    const action = store.begin();
    try {
      action.complete(await session.send("open_library","{}",{model:snapshot.view.revision}));
    } catch (error) {
      action.fail(error);
    }
  }
  if (!session.offered.has("open_library")) return <p>Library inspection is unavailable.</p>;
  const access = ["open_library_for_use","read_open_library","release_library"].every(name=>session.offered.has(name));
  return <div className="library-inspection" aria-busy={!!state.pending}>
    {access && snapshot.view && <LibraryAccess key={[session.windowKey,snapshot.openedAt,snapshot.view.revision].join("-")}
      session={session} revision={snapshot.view.revision}/>}
    <strong>Inspect only</strong>
    <p>This snapshot gives no access to the assistant.</p>
    <div><button type="button" className="primary" disabled={!!state.pending || !snapshot.view}
      onClick={choose}>Open library</button></div>
    {state.pending && <p role="status">Choosing a library…</p>}
    {state.error && <p role="alert" className="issue">{display(state.error)}</p>}
    {state.cancelled && <p role="status">{state.file ? "Open cancelled. Showing the previous snapshot." : "Open cancelled."}</p>}
    {state.file ? <Contents file={state.file} key={state.file.content_sha256}/> :
      !state.pending && <p>Choose a JSON library to inspect its contents. The model stays unchanged.</p>}
  </div>;
}

export default {
  ...registration,
  content: LibraryInspection,
  directCommands: new Map([["open_library", open],["open_library_for_use", openForUse]]),
} satisfies Panel;
