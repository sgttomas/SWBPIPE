import {useState} from "react";
import {routes, type TableRow} from "@swbpipe/tables";
import type {EntryProps} from "../entry/types.js";
import {Commit, Current, Input, text} from "../entry/controls.js";
import {listIdentityLabel, RecordOptions, recordLabel} from "../entry/recordOptions.js";
import {annotationIntent, parseTags} from "./modelDataIntents.js";

const prompt = "Choose a record…";

// Why: IF-02 projects references and ordinary text to the same string type.
// Only format the reference cells for display, never the source-note target.
const references = new Map([
  ["pipe", ["from_node","to_node","line","material","section","ends"]],
  ["line", ["elements"]],
  ["case", ["loads","resisted_loads"]],
  ["operating_values", ["condition","element"]],
  ["test_values", ["case","element"]]
]);

function annotationDisplay(row: TableRow): TableRow {
  const keys = references.get(row.kind);
  if (!keys) return row;
  const fields = {...row.fields};
  for (const key of keys) {
    const cell = fields[key];
    if (!cell) continue;
    const {entered,offered} = cell;
    fields[key] = {
      ...cell,
      entered: entered && {...entered, value:referenceLabel(entered.value)},
      offered: offered === undefined ? undefined : referenceLabel(offered)
    };
  }
  return {...row,fields};
}

function referenceLabel(value: NonNullable<TableRow["fields"][string]["offered"]>) {
  if (typeof value === "string") return recordLabel(value,prompt);
  return Array.isArray(value) ? value.map(id => listIdentityLabel(id,prompt)) : value;
}

export function ModelDataAnnotations(props: EntryProps) {
  const {records, project, selected} = props;
  const [id, setId] = useState(selected?.id ?? "");
  const target = id === project.id ? project : records.find(row => row.id === id);
  return (
    <section className="model-data-annotations" aria-label="Tags, notes and provenance" data-testid="model-data-annotations">
      <h3>Tags, notes and origin</h3>
      <label>Annotation target
        <select aria-label="Annotation target" value={id} onChange={event => setId(event.target.value)}>
          <RecordOptions ids={[project.id,...records.map(row => row.id)]} prompt={prompt}/>
        </select>
      </label>
      {target && <AnnotationEditor key={target.id} {...props} target={target}/>}
    </section>
  );
}

function AnnotationEditor({target, offered}: EntryProps & {target: TableRow}) {
  const {fields} = routes(offered, target.kind);
  const testId = `annotations-${target.kind}`;
  return (
    <fieldset className="model-data-fieldset" data-testid={testId}>
      <legend>{recordLabel(target.id,prompt)}</legend>
      <Current row={annotationDisplay(target)} recordPrompt={prompt}/>
      {fields.has("tags") && <Commit label="Apply tags"
        build={data => annotationIntent(offered, target, "tags", parseTags(text(data, "tags")))}>
        <label>Tags
          <input
            aria-label="Tags"
            name="tags"
            data-testid={`${testId}-tags`}
            placeholder="Comma-separated, e.g. tie-in, rev-B"
            required
          />
        </label>
      </Commit>}
      {fields.has("notes") && <Commit label="Apply notes"
        build={data => annotationIntent(offered, target, "notes", text(data, "notes"))}>
        <label>Notes
          <textarea
            aria-label="Notes"
            name="notes"
            data-testid={`${testId}-notes`}
            rows={3}
            required
          />
        </label>
      </Commit>}
      {(["tags","notes"] as const).map(key => fields.get(key)?.action === "modify" && target.fields[key]?.entered &&
        <Commit key={key} label={`Clear ${key}`} build={() => annotationIntent(offered, target, key, null)}/>)}
      <ProvenanceRecordEditor target={target}/>
    </fieldset>
  );
}

function ProvenanceRecordEditor({target}: {target: TableRow}) {
  const fields = Object.keys(target.fields).filter(key => target.fields[key].entered);
  const [field,setField] = useState("");
  if (!fields.length) return <small>No entered values to annotate.</small>;
  return <fieldset>
    <legend>Value source</legend>
    <label>Source field
      <select aria-label="Source field" value={field} onChange={event => setField(event.target.value)}>
        <option value="">Choose a field…</option>
        {fields.map(key => <option key={key}>{key}</option>)}
      </select>
    </label>
    {field && <div key={field}>
      <Commit label="Save source note" build={data => ({
        operation:"set_source_note", arguments:{target:target.id,field,note:text(data, "note")}
      })}>
        <Input name="note" label="Source note" required/>
      </Commit>
      {target.fields[field].entered?.source.note !== undefined &&
        <Commit label="Remove source note" build={() => ({
          operation:"remove_source_note", arguments:{target:target.id, field}
        })}/>}
    </div>}
  </fieldset>;
}
