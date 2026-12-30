import {fieldLabel, type TableRow} from "@swbpipe/tables";
import {identityLabel} from "../entry/recordOptions.js";
import type {EntryProps} from "../entry/types.js";
import {Commit, Current, Input} from "../entry/controls.js";
import {conditionKeys, assignConditionSetIntent, editAssignment, DENSITY, PRESSURE, TEMPERATURE} from "./conditionSetIntents.js";

function ConditionSetFields({prefix = ""}: {prefix?: string}) {
  return <>
    <Input name="temperature" label={prefix + "Temperature"} units={TEMPERATURE}/>
    <Input name="pressure" label={prefix + "Gauge pressure"} units={PRESSURE}/>
    <Input name="contents_name" label={prefix + "Contents name"}/>
    <Input name="contents_density" label={prefix + "Contents density"} units={DENSITY}/>
  </>;
}

function Assignment({row}: {row: TableRow}) {
  const label = identityLabel(row.id);
  return <article>
    <strong>{label}</strong>
    <Current row={row} recordPrompt="Choose…" referenceFields={["condition","element"]} />
    <details>
      <summary>Change values for {label}</summary>
      <Commit label={`Update assignment ${label}`} build={data => editAssignment(row.id, data)}>
        <ConditionSetFields prefix={label + " "}/>
        {["temperature","pressure","contents_name","contents_density"].map(field =>
          row.fields[field]?.entered && <label key={field}>
            <input type="checkbox" name="remove" value={field}/>Remove {fieldLabel(row.kind,field)} from {label}
          </label>)}
      </Commit>
    </details>
    <Commit label={`Clear assignment ${label}`}
      build={() => ({operation:"assign_condition_set", arguments:{target:row.id}})} />
  </article>;
}

export function PipeConditionSetField({records,selected,scope}: EntryProps & {scope?:"selected"}) {
  const sets = conditionKeys(records);
  const pipes = records.filter(row => row.kind === "pipe" && (scope !== "selected" || row.id === selected?.id));
  const assignments = records.filter(row => row.kind === "operating_values" &&
    (scope !== "selected" || row.fields.element?.entered?.value === selected?.id));
  return (
    <section className="editor-intent" aria-label="Pipe condition set" data-testid="pipe-condition-set">
      <h3>Condition set assignments</h3>
      {assignments.map(row => <Assignment key={row.id} row={row}/>)}
      {sets.length === 0 ? <p className="muted">Create a condition set first.</p>
        : !pipes.length ? <p>Add a pipe before assigning a condition set.</p>
        : <Commit label="Assign condition set" build={data => assignConditionSetIntent(data, records.length)}>
          <Input name="assignment" label="Assignment id" required />
          <Input name="condition" label="Condition set" options={sets} recordIds required />
          <Input name="element" label="Assigned pipe" options={pipes.map(row => row.id)} recordIds required />
          <ConditionSetFields />
        </Commit>}
    </section>
  );
}
