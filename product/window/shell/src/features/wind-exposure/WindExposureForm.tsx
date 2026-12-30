import {useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import type {Change, Entry, EntryProps} from "../entry/types.js";
import {Commit, Current, Input, numeric, text} from "../entry/controls.js";
import {elementIds, identityLabel, identityValue, OrderedTargets, orderedTargets, StoredTargets} from "../model-data/OrderedTargets.js";

export function WindExposureForm(props: EntryProps) {
  const [loadId, setLoadId] = useState("");
  const loads = props.records.filter(row => row.kind === "wind_load");
  const load = loads.find(row => row.id === loadId);
  return <section id="wind-exposure-form" tabIndex={-1} aria-label="Wind exposure">
    <h3>Wind exposure</h3>
    <label>Wind load
      <select aria-label="Wind load" value={loadId} onChange={event => setLoadId(event.target.value)}>
        <option value="">Choose a wind load…</option>
        {loads.map(row => <option key={row.id} value={row.id}>{identityLabel(row.id)}</option>)}
      </select>
    </label>
    {load ? <ExposureEditor key={load.id} {...props} wind={load}/> : <p>Select a wind load to change its exposure.</p>}
    {props.records.filter(row => row.kind === "wind_span").map(row =>
      <article key={row.id}>
        <strong>{identityLabel(row.id)}</strong>
        <Current row={spanDisplay(row)}/>
        <Commit label={"Remove unused span " + identityLabel(row.id)}
          build={() => ({operation:"delete_wind_span", arguments:{target:row.id}})}/>
      </article>)}
  </section>;
}

function spanDisplay(row: TableRow) {
  const cell = row.fields.element;
  const entry = cell?.entered;
  const element = entry && typeof entry.value === "string"
    ? {...cell,entered:{...entry,value:identityLabel(entry.value)}} : cell;
  return {...row,id:identityLabel(row.id),fields:{...row.fields,element}};
}

export function exposureChanges(wind: TableRow, records: readonly TableRow[], data: FormData, keys: readonly number[]): Change[] {
  const changes: Change[] = [];
  const values: Record<string, string[]> = {};
  for (const field of ["elements","spans"]) {
    const rows = data.getAll(field);
    const replace = rows.length > 1 || Boolean(rows[0]);
    if (data.has("clear-" + field)) {
      if (replace) throw Error("Enter a replacement or clear the list, not both.");
      values[field] = [];
    } else if (replace) values[field] = orderedTargets(data,field);
  }
  function existing(field: string) {
    const list = wind.fields[field]?.entered?.value;
    return Array.isArray(list) ? list as string[] : [];
  }
  const whole = values.elements ?? existing("elements");
  const partial = values.spans ?? existing("spans");
  const ranges = new Map<string, Array<[number, number]>>();
  function check(element: string, start: number, end: number) {
    if (whole.includes(element)) throw new Error("Choose either whole-pipe or partial exposure for each pipe.");
    if (!(start >= 0 && start < end && end <= 1)) throw new Error("Fractions require 0 ≤ start < end ≤ 1.");
    const previous = ranges.get(element) ?? [];
    if (previous.some(([a,b]) => start < b && a < end)) throw new Error("Partial exposure spans on the same pipe must not overlap.");
    ranges.set(element, [...previous, [start, end]]);
  }
  for (const id of partial) {
    const span = records.find(row => row.kind === "wind_span" && row.id === id);
    if (!span) throw Error("Unknown wind span " + id + ".");
    const a = span.fields.start_fraction?.entered?.value;
    const b = span.fields.end_fraction?.entered?.value;
    if (!a || !b || typeof a !== "object" || typeof b !== "object" || !("value" in a) || !("value" in b)) {
      throw Error("Enter both start and end fractions with units.");
    }
    check(String(span.fields.element?.entered?.value), a.value, b.value);
  }
  for (const key of keys) {
    const element = identityValue(data.get("pipe" + key));
    const start = text(data, "start" + key);
    const end = text(data, "end" + key);
    const target = identityValue(data.get("id" + key));
    check(element, Number(start), Number(end));
    changes.push({operation:"create_wind_span", arguments:{target, position:records.length + changes.length, values:{
      element, start_fraction:{value:numeric(start), unit:"1"}, end_fraction:{value:numeric(end), unit:"1"}
    }}});
    values.spans = [...(values.spans ?? partial), target];
  }
  if (!Object.keys(values).length) throw Error("Choose an exposure change.");
  changes.push({operation:"update_load", arguments:{record:"wind_load", target:wind.id, values}});
  return changes;
}

function ExposureEditor({wind, records}: EntryProps & {wind:TableRow}) {
  const [keys, setKeys] = useState<number[]>([]);
  const [nextKey, setNextKey] = useState(0);
  const members = elementIds(records);
  const spans = records.filter(row => row.kind === "wind_span").map(row => row.id);
  const pipes = records.filter(row => row.kind === "pipe");
  return <>
    <Current row={{...wind,id:identityLabel(wind.id)}}
      fields={Object.keys(wind.fields).filter(field => field !== "elements" && field !== "spans")}/>
    <StoredTargets row={wind} field="elements"/>
    <StoredTargets row={wind} field="spans"/>
    <p>Choose one member or span per row. Leave a list blank to keep it. A selection replaces that list.</p>
    <p>Measure partial spans from the pipe’s start node.</p>
    <Commit label="Apply wind exposure" build={data => exposureChanges(wind, records, data, keys)}>
      <fieldset>
        <legend>Exposed pipes and spans</legend>
        <OrderedTargets field="elements" label="Whole exposed pipes" noun="whole member" options={members} optional allowTyping/>
        <label><input type="checkbox" name="clear-elements"/>Clear whole pipes</label>
        <OrderedTargets field="spans" label="Existing span identities" noun="existing span" options={spans} optional/>
        <label><input type="checkbox" name="clear-spans"/>Remove existing spans from this load</label>
        {keys.map((key, index) => <fieldset key={key}>
          <legend>Span {index + 1}</legend>
          <Input name={"id"+key} label={`Span ${index+1} id`} required/>
          <label>Span {index+1} pipe
            <select name={"pipe"+key} aria-label={"Span "+(index+1)+" pipe"} defaultValue="" required>
              <option value="">Choose…</option>
              {pipes.map(pipe => <option key={pipe.id} value={pipe.id}>{identityLabel(pipe.id)}</option>)}
            </select>
          </label>
          <Input name={"start"+key} label={`Span ${index+1} start fraction (1)`} required/>
          <Input name={"end"+key} label={`Span ${index+1} end fraction (1)`} required/>
          <button type="button" onClick={() => setKeys(keys.filter((_, i) => i !== index))}>
            Remove span {index + 1}
          </button>
        </fieldset>)}
        <button type="button" onClick={() => {
          setKeys([...keys, nextKey]);
          setNextKey(nextKey + 1);
        }}>Add exposure span</button>
      </fieldset>
    </Commit>
  </>;
}

export default {title:"Wind exposure", content:WindExposureForm} satisfies Entry;
