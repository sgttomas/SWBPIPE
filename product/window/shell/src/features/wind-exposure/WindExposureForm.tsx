import {useId, useMemo, useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import type {Change, Entry, EntryProps} from "../entry/types.js";
import {Commit, Current, Input, numeric, text} from "../entry/controls.js";
import {orderedElements} from "../model-data/modelDataIntents.js";
import {canCreateWind, ProfileReadings, windLoad, WindLoadEntry} from "./WindLoadEntry.js";

export function WindExposureForm(props: EntryProps) {
  const [creating, setCreating] = useState(false);
  const status = useId();
  const [loadId, setLoadId] = useState("");
  const loads = props.records.filter(row => row.kind === "wind_load");
  const load = loads.find(row => row.id === loadId);
  return <section id="wind-exposure-form" tabIndex={-1} aria-label="Wind exposure">
    <h3>Wind exposure</h3>
    {(creating || loads.length>0) && <p><strong id={status}>Wind solve availability</strong>{" "}
      <output aria-labelledby={status}>{loads.length
        ? "This model contains a wind load. Solve is unavailable. Earlier results do not include this load."
        : "You can save a wind load. Adding it prevents solving the model."}</output></p>}
    {canCreateWind(props.offered) && <button type="button" onClick={()=>setCreating(!creating)}>
      {creating ? "Cancel new wind load" : "New wind load"}
    </button>}
    {creating ? <ExposureEditor {...props}/> : <>
      <label>Wind load
        <select aria-label="Wind load" value={loadId} onChange={event => setLoadId(event.target.value)}>
          <option value="">Choose a wind load…</option>
          {loads.map(row => <option key={row.id}>{row.id}</option>)}
        </select>
      </label>
      {load ? <ExposureEditor key={load.id} {...props} wind={load}/> : <p>Select a wind load to change its exposure.</p>}
    </>}
    {props.records.filter(row => row.kind === "wind_span").map(row =>
      <article key={row.id}>
        <strong>{row.id}</strong>
        <Current row={row}/>
        <Commit label={"Remove unused span " + row.id}
          build={() => ({operation:"delete_wind_span", arguments:{target:row.id}})}/>
      </article>)}
  </section>;
}

export function exposureChanges(wind: TableRow | undefined, records: readonly TableRow[], data: FormData, keys: readonly number[]): Change[] {
  const changes: Change[] = [];
  const values: Record<string, string[]> = {};
  for (const field of ["elements","spans"]) {
    if (data.has("clear-" + field)) {
      if (data.get(field)) throw Error("Enter a replacement or clear the list, not both.");
      values[field] = [];
    } else if (data.get(field)) values[field] = orderedElements(text(data, field));
  }
  function existing(field: string) {
    const list = wind?.fields[field]?.entered?.value;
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
    const element = text(data, "pipe" + key);
    const start = text(data, "start" + key);
    const end = text(data, "end" + key);
    const target = text(data, "id" + key);
    check(element, Number(start), Number(end));
    changes.push({operation:"create_wind_span", arguments:{target, position:records.length + changes.length, values:{
      element, start_fraction:{value:numeric(start), unit:"1"}, end_fraction:{value:numeric(end), unit:"1"}
    }}});
    values.spans = [...(values.spans ?? partial), target];
  }
  if (!wind) {
    if (!values.elements?.length && !values.spans?.length) throw Error("Enter whole members or partial spans.");
    // Why: The new spans and the load that uses them must be accepted and undone together.
    return [...changes, windLoad(data, records.length + changes.length, values)];
  }
  if (!Object.keys(values).length) throw Error("Choose an exposure change.");
  changes.push({operation:"update_load", arguments:{record:"wind_load", target:wind.id, values}});
  return changes;
}

function ExposureEditor({wind, records, offered}: EntryProps & {wind?:TableRow}) {
  const [keys, setKeys] = useState<number[]>([]);
  const [nextKey, setNextKey] = useState(0);
  const pipeIds = useMemo(() => records.filter(row => row.kind === "pipe").map(row => row.id), [records]);
  return <>
    {wind && <>
      <Current row={wind} fields={[...new Set([...Object.keys(wind.fields),"uniform_pressure","profile","elements","spans"])]}/>
      <ProfileReadings records={records} id={wind.fields.profile?.entered?.value}/>
    </>}
    <Commit label={wind ? "Apply wind exposure" : "Create wind load"} build={data => exposureChanges(wind, records, data, keys)}>
      {!wind && <WindLoadEntry records={records}/>}
      <fieldset>
        <legend>Exposed pipes and spans</legend>
        <p>Measure partial spans from the start node. {wind && "Leave a list blank to keep its members."}</p>
        <small>Pipe identities · {pipeIds.join(", ")}</small>
        <Input name="elements" label="Whole exposed pipes"/>
        {wind && <label><input type="checkbox" name="clear-elements"/>Clear whole pipes</label>}
        <Input name="spans" label="Existing span identities"/>
        {wind && <label><input type="checkbox" name="clear-spans"/>Remove existing spans from this load</label>}
        <small>Enter comma-separated identities in each list.</small>
        {keys.map((key, index) => <fieldset key={key}>
          <legend>Span {index + 1}</legend>
          <Input name={"id"+key} label={`Span ${index+1} id`} required/>
          <Input name={"pipe"+key} label={`Span ${index+1} pipe`} options={pipeIds} required/>
          <Input name={"start"+key} label={`Span ${index+1} start fraction (1)`} required/>
          <Input name={"end"+key} label={`Span ${index+1} end fraction (1)`} required/>
          <button type="button" onClick={() => setKeys(keys.filter((_, i) => i !== index))}>
            Remove span {index + 1}
          </button>
        </fieldset>)}
        {offered.has("create_wind_span") && <button type="button" onClick={() => {
          setKeys([...keys, nextKey]);
          setNextKey(nextKey + 1);
        }}>Add exposure span</button>}
      </fieldset>
    </Commit>
  </>;
}

export default {title:"Wind exposure", content:WindExposureForm} satisfies Entry;
