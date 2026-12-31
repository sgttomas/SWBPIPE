import { useId, useState, useSyncExternalStore } from "react";
import { escapedText } from "../../escapedText.js";
import type { DirectCommand, Panel, PanelProps } from "../../panels.js";
import type { Session } from "../../session.js";
import registration from "./panel.json" with { type: "json" };

type Quantity = {field: string; value: number; unit: string; source: string; dof: string | null};
type Row = {name: string; kind: string; family: string | null; values: Quantity[]};
type Library = {
  file: string;
  version: string;
  content_sha256: string;
  records: Row[];
  unreadable: {name: string; reason: string}[];
};
type State = {pending?: boolean; file?: Library; error?: string; cancelled?: boolean};
const kinds = new Map([
  ["material", "Material"], ["section", "Pipe section"], ["component", "Component"], ["hanger", "Hanger hardware"],
]);
// Why: The reader follows Unicode White_Space, which includes U+0085 and excludes U+FEFF.
const text = (s: unknown): s is string => typeof s === "string" && /\P{White_Space}/u.test(s);
const identity = (s: unknown): s is string => text(s) && !s.includes("\0");

function fileName(value: unknown) {
  if (!identity(value) || /[/\\]/.test(value)) return false;
  // Why: The model's file name rule also treats U+FEFF as blank around dot names.
  return !/^[\p{White_Space}\uFEFF]*(?:\.{1,2}[\p{White_Space}\uFEFF]*)?$/u.test(value);
}

function display(value: string) {
  // Why: A literal marker could otherwise impersonate an escaped label.
  if (!value.startsWith('(escaped) "') && !/[\p{Default_Ignorable_Code_Point}\p{Cc}]/u.test(value)) return value;
  return escapedText(value);
}

const familyLabel = (row: Row) => row.family?.replaceAll("_"," ");

function checked(raw: unknown) {
  const file = raw as Library;
  if (!file || !fileName(file.file) || !identity(file.version) ||
      typeof file.content_sha256 !== "string" || !/^[a-f0-9]{64}$/.test(file.content_sha256) ||
      !Array.isArray(file.records) || !Array.isArray(file.unreadable) ||
      !(file.records.length + file.unreadable.length) ||
      file.unreadable.some(issue => !text(issue?.name) || !text(issue.reason)) ||
      file.records.some(row => !identity(row?.name) || /^\p{White_Space}|\p{White_Space}$/u.test(row.name) ||
        !kinds.has(row.kind) ||
        !(row.family === null || text(row.family)) || !Array.isArray(row.values) || !row.values.length ||
        row.values.some(q => !text(q?.field) || !Number.isFinite(q.value) || !text(q.unit) ||
          !text(q.source) || !(q.dof === null || text(q.dof))))) {
    throw Error("Incomplete library response. Choose the file again.");
  }
  return file;
}

function inspection(read: Session["snapshot"]) {
  const {openedAt} = read();
  let state: State = {};
  const listeners = new Set<() => void>();
  function publish(next: State) {
    state = next;
    for (const update of listeners) update();
  }
  let notice: AbortController | undefined;
  return {
    openedAt,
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
        projectOnly: true,
        complete(reply: unknown) {
          if (read().openedAt !== openedAt) return {message:"The project changed."};
          if (reply === null) {
            publish({file:previous, cancelled:true});
            return {message:"Open library cancelled", until:signal};
          }
          const file = checked(reply);
          publish({file});
          return {
            message:"Library · " + file.records.length + " readable · " + file.unreadable.length + " unreadable",
            detail:display(file.file) + " · " + display(file.version), until:signal,
          };
        },
        fail(reason: unknown) {
          if (read().openedAt !== openedAt) return;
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
  if (!result || result.openedAt !== read().openedAt) {
    result = inspection(read);
    windows.set(read, result);
  }
  return result;
}

const open: DirectCommand = read => forWindow(read).begin();

function Reading({label, value}: {label: string; value: string}) {
  const id = useId();
  return <div className="library-reading">
    <span id={id}>{label}</span>
    <output aria-labelledby={id}>{value}</output>
  </div>;
}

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
    {shown.map(row => <section className="library-record" key={row.name}>
      <h3><bdi>{display(row.name)}</bdi></h3>
      <span>{kinds.get(row.kind)}{row.family && " · " + familyLabel(row)}</span>
      {row.values.map(q => <div className="library-property" key={q.field}>
        <Reading label={q.field.replaceAll("_"," ")}
          value={(Object.is(q.value,-0) ? "-0" : String(q.value)) + " " + q.unit + (q.dof ? " · " + q.dof : "")}/>
        <small>Source <bdi>{display(q.source)}</bdi></small>
      </div>)}
    </section>)}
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
  return <div className="library-inspection" aria-busy={!!state.pending}>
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
  directCommands: new Map([["open_library", open]]),
} satisfies Panel;
