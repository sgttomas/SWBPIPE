import type {TableRow} from "@swbpipe/tables";
import {decimal} from "@swbpipe/tables";
import {RecordOptions} from "../entry/recordOptions.js";
import type {Change} from "../entry/types.js";

export type Records = readonly TableRow[];

export function text(value: string, label: string): string {
  if (!value.trim()) throw new Error(`${label} is required.`);
  return value;
}
export function number(value: string, label: string): number {
  try { return Number(decimal(value)); }
  catch { throw new Error(`${label} requires a finite number.`); }
}
export function issue(check: () => unknown): string {
  try { check(); return ""; } catch (error) { return error instanceof Error ? error.message : String(error); }
}
export function TextField({label, value, choices, recordIds, onChange}: {
  label: string; value: string; choices?: readonly string[]; recordIds?: boolean; onChange: (value: string) => void;
}) {
  return <label>{label}
    {choices ? <select aria-label={label} value={value} onChange={event => onChange(event.target.value)}>
      {recordIds ? <RecordOptions ids={choices}/> : <>
        <option value="">Choose…</option>
        {choices.map(item => <option key={item} value={item}>{item}</option>)}
      </>}
    </select> : <input aria-label={label} value={value} onChange={event => onChange(event.target.value)}/>}
  </label>;
}

export function field(row: TableRow, key: string): string {
  const value = row.fields[key]?.entered?.value;
  return typeof value === "string" ? value : "";
}

export function describeIdentity(changes: Change[], record: "node" | "pipe",
  {id, label, provenance}: {id: string; label: string; provenance: string}) {
  if (provenance && !label.trim()) throw Error("Enter a label to attach its source note.");
  if (label) changes.push({operation:"set_field",arguments:{target:id,record,values:{name:label}}});
  if (provenance) changes.push({operation:"set_source_note",arguments:{
    target:id, field:"name", note:provenance,
  }});
}
