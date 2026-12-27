import { Fragment, memo, useId, useLayoutEffect, useMemo, useState } from "react";
import type { SelectionKey } from "@swbpipe/app";
import { fieldLabel, groupName, isLoad, label, sameRecord, type TableRow } from "./tableState.js";
import { isQuantity, shown, sortedGroups, type Entry } from "./quantitySortProjection.js";
import { fieldEdit, routes, type Route } from "./modelTableAdapter.js";
import { FieldInput } from "./useEnumEditor.js";
import { OverflowRail } from "./OverflowRail.js";

type Props = {
  rows: readonly TableRow[];
  selected?: SelectionKey;
  onSelect: (item: SelectionKey) => void;
  editor?: {
    offered: Parameters<typeof routes>[0];
    revision: number;
    busy: boolean;
    assignConditions?: () => void;
    send: (command:string, args:string) => Promise<void>;
  };
};

function Cell({editor,row,field,route,cancel}: {
  editor:NonNullable<Props["editor"]>; row:TableRow; field:string; route:Route; cancel:()=>void;
}) {
  const [failure,setFailure] = useState("");
  const id = useId();
  const saved = row.fields[field].entered!;
  async function submit(data:FormData) {
    setFailure("");
    try {
      const args = fieldEdit(row,field,route,String(data.get("value")),String(data.get("unit") ?? ""));
      await editor.send(route.command,args);
      cancel();
    } catch (reason) { setFailure(String(reason)); }
  }
  return <form className="record-edit" onSubmit={event=>{
    event.preventDefault();
    void submit(new window.FormData(event.currentTarget));
  }} onKeyDown={event=>{
    if (event.key === "Escape" && !editor.busy && !event.nativeEvent.isComposing) {
      event.stopPropagation();
      cancel();
    }
  }}>
    <fieldset disabled={editor.busy}>
      <legend>{row.id} · {fieldLabel(row.kind,field)}{saved.source.pending && " · Pending"}</legend>
      <small><span id={id}>Stored cell</span> · <span aria-labelledby={id}>{shown(saved.value)}</span></small>
      <FieldInput row={row} field={field} prefix="Cell "/>
      {failure && <div role="alert">{failure}</div>}
      <div className="record-tools">
        <button type="submit" className="primary">Apply cell</button>
        <button type="button" onClick={cancel}>Cancel cell</button>
      </div>
    </fieldset>
  </form>;
}

function pendingMark({field,text,origin}: Entry["pending"][number]) {
  return <span key={field} className="record-pending">
    <span>Pending · {text}</span><span>{origin}</span>
  </span>;
}

const Option = memo(function Option({item, active, reachable, onSelect}: {
  item: Entry; active: boolean; reachable: boolean; onSelect: Props["onSelect"];
}) {
  const {row, name, pending, choice} = item;
  const {kind, id, source} = row;
  const origin = label(source.origin.kind);
  const pendingAnswer = choice && pending.find(mark=>mark.field === "behaviour");
  const description = useId();
  const nameId = choice ? description+"-name" : undefined;
  const originId = choice ? description+"-origin" : undefined;
  return <button type="button" aria-label={"Select " + label(kind).toLowerCase() + " " + id} data-record-kind={kind} data-record-id={id}
    aria-describedby={choice ? [nameId,originId,description].join(" ") : undefined}
    tabIndex={reachable ? 0 : -1} aria-pressed={active} onClick={() => onSelect({kind,id})}
    title={[name,id,origin].join(" · ")}>
    <span className="record-title" id={nameId}>{name}</span><small id={originId}>{origin}</small>
    {name !== id && <small className="record-id">{id}</small>}
    {item.quantities.length > 0 && <small className="record-quantities">{item.quantities.join(" · ")}</small>}
    {choice && <small className="record-quantities" id={description}>
      {choice.pair && <span>{choice.pair}<br/></span>}
      {pendingAnswer ? pendingMark(pendingAnswer) : <span>{choice.answer}</span>}
      {choice.offer && <span>{!pendingAnswer && <br/>}{choice.offer}</span>}
    </small>}
    {source.pending && <span className="record-pending">Pending · Assistant record</span>}
    {pending.map(mark=>mark !== pendingAnswer && pendingMark(mark))}
  </button>;
});

function matches(kind: string, filter: string) {
  return !filter || filter === kind || (filter === "loads" && isLoad(kind));
}

export function EngineeringTable({rows, selected, onSelect, editor}: Props) {
  const [kind, setKind] = useState("");
  const [filter, setFilter] = useState("");
  const groups = useMemo(() => sortedGroups(rows), [rows]);
  const loads = groups.reduce((sum,[key, items]) => sum + (isLoad(key) ? items.length : 0), 0);
  const query = filter.trim().toLowerCase();
  const visible = useMemo(() => groups.flatMap(([key, items]) => {
    if (!matches(key,kind)) return [];
    const found = query ? items.filter(item => item.search.includes(query)) : items;
    return found.length ? [{key, found}] : [];
  }), [groups, kind, query]);
  const items = visible.flatMap(group => group.found);
  const current = items.find(item => sameRecord(item.row,selected));
  const [edit,setEdit] = useState<{target:SelectionKey; field:string; revision:number}>();
  const field = edit && sameRecord(edit.target,current?.row) && edit.revision === editor?.revision ? edit.field : "";
  useLayoutEffect(() => {
    if (!field && edit) setEdit(undefined);
  }, [field,edit]);
  const cells = editor && current ? [...routes(editor.offered,current.row.kind).fields].filter(([key]) => {
    const value = current.row.fields[key]?.entered?.value;
    return isQuantity(value) || (value !== undefined && ["number","name","tags"].includes(key));
  }) : [];
  const route = cells.find(([name])=>name===field)?.[1];
  const selection = JSON.stringify([selected?.kind, selected?.id]);
  useLayoutEffect(() => {
    if (selected && !current) {
      if (!matches(selected.kind,kind)) setKind("");
      setFilter("");
    }
  }, [selection]);
  useLayoutEffect(() => {
    if (kind && !groups.some(([key]) => matches(key,kind))) setKind("");
  }, [kind,groups]);

  function select(index: number) {
    const {kind,id} = items[index].row;
    onSelect({kind,id});
  }

  return <>
    <div className="record-filter">
      <select aria-label="Kind" value={kind} onChange={event => setKind(event.target.value)}>
        <option value="">All kinds ({rows.length})</option>
        {loads > 0 && <option value="loads">Loads ({loads})</option>}
        {groups.map(([key, group]) =>
          <option key={key} value={key}>{groupName(key)} ({group.length})</option>)}
      </select>
      <input type="search" aria-label="Find records" placeholder="Find records" value={filter}
        onChange={event => setFilter(event.target.value)} onKeyDown={event => {
          if (event.key === "Enter" && items.length && !event.nativeEvent.isComposing) select(0);
        }}/>
      {current?.row.kind === "pipe" && editor?.assignConditions &&
        <button type="button" onClick={editor.assignConditions} disabled={editor.busy}>
          Conditions for {current.row.id}
        </button>}
      {editor && current && cells.length > 0 && <select aria-label="Table field" value={field} disabled={editor.busy}
        onChange={event=>setEdit({target:{kind:current.row.kind,id:current.row.id},field:event.target.value,revision:editor.revision})}>
        <option value="">Edit cell…</option>
        {cells.map(([key])=><option key={key} value={key}>{fieldLabel(current.row.kind,key)}</option>)}
      </select>}
    </div>
    {items.length ? <OverflowRail active={current} select={select}>
      {visible.map(({key,found}) => <div key={key} role="group" aria-label={groupName(key)}>
        <div className="record-group">{groupName(key)} <span>{found.length}</span></div>
        {found.map(item => <Fragment key={item.row.id}>
          <Option item={item} active={current === item} reachable={(current ?? items[0]) === item} onSelect={onSelect}/>
          {editor && route && current === item && <Cell key={field} row={item.row} field={field} editor={editor}
            route={route} cancel={()=>setEdit(undefined)}/>}
        </Fragment>)}
      </div>)}
    </OverflowRail> : <p role="status">{rows.length ? "No matching records" : "No records yet"}</p>}
  </>;
}
