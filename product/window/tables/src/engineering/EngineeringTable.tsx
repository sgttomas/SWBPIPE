import { memo, useLayoutEffect, useMemo, useState } from "react";
import type { SelectionKey } from "@swbpipe/app";
import { groupName, isLoad, label, sameRecord, type TableRow } from "./tableState.js";
import { sortedGroups, type Entry } from "./quantitySortProjection.js";
import { OverflowRail } from "./OverflowRail.js";

type Props = {
  rows: readonly TableRow[];
  selected?: SelectionKey;
  onSelect: (item: SelectionKey) => void;
};

const Option = memo(function Option({item, active, reachable, onSelect}: {
  item: Entry; active: boolean; reachable: boolean; onSelect: Props["onSelect"];
}) {
  const {row, name, pending} = item;
  const {kind, id, source} = row;
  const origin = label(source.origin.kind);
  return <button type="button" aria-label={"Select " + label(kind).toLowerCase() + " " + id} data-record-kind={kind} data-record-id={id}
    tabIndex={reachable ? 0 : -1} aria-pressed={active} onClick={() => onSelect({kind,id})}
    title={[name,id,origin].join(" · ")}>
    <span className="record-title">{name}</span><small>{origin}</small>
    {name !== id && <small className="record-id">{id}</small>}
    {source.pending && <span className="record-pending">Pending · Assistant record</span>}
    {pending.map(({field,text,origin}) => <span key={field} className="record-pending">
      <span>Pending · {text}</span><span>{origin}</span>
    </span>)}
  </button>;
});

function matches(kind: string, filter: string) {
  return !filter || filter === kind || (filter === "loads" && isLoad(kind));
}

export function EngineeringTable({rows, selected, onSelect}: Props) {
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
    </div>
    {items.length ? <OverflowRail active={current} select={select}>
      {visible.map(({key,found}) => <div key={key} role="group" aria-label={groupName(key)}>
        <div className="record-group">{groupName(key)} <span>{found.length}</span></div>
        {found.map(item => <Option key={item.row.id} item={item} active={current === item}
          reachable={(current ?? items[0]) === item} onSelect={onSelect}/>)}
      </div>)}
    </OverflowRail> : <p role="status">{rows.length ? "No matching records" : "No records yet"}</p>}
  </>;
}
