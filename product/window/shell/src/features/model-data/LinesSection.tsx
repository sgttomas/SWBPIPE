// The Lines section. Group existing elements, rename or remove a line.
// Every commit names the native identity, never the label.
import {useId, useState} from "react";
import {rowName, type TableRow} from "@swbpipe/tables";
import type {EntryProps, Entry} from "../entry/types.js";
import {Commit, Current, Input, text} from "../entry/controls.js";
import {EngineFeedback} from "../condition-sets/engineCheckedQueue.js";
import {RECORD_FAMILIES, lineOfPipe, orderedElements, recordIntent} from "./modelDataIntents.js";
import {useModelDataCheck} from "./useModelDataQueue.js";
import {ModelDataAnnotations} from "./ModelDataAnnotations.js";
import {RulePackModelReferences} from "./RulePackModelReferences.js";

export function LinesSection(props: EntryProps) {
  const {records, selected} = props;
  const summary = useId();
  const lines = records.filter(row => row.kind === "line");
  const [elements,setElements] = useState("");
  const user = selected && lineOfPipe(lines, selected.id);
  const {busy,error,diagnostics,check} = useModelDataCheck(props);

  return (
    <section className="model-tree-lines" aria-label="Lines" data-testid="lines-section">
      <h3>Lines and annotations</h3>
      <div id={summary}>Line identities</div>
      <output aria-labelledby={summary}>{lines.map(row => row.id).join(", ") || "None"}</output>
      <p className="model-data-note">A line groups elements by identity. Renaming the line leaves those elements in place.</p>
      {lines.length === 0 ? <p data-testid="lines-empty">No lines in this model.</p> : (
        <ul className="model-data-list">
          {lines.map(line => <LineRow key={line.id} line={line} />)}
        </ul>
      )}
      <div className="model-data-create">
        <Commit label="Create line" build={data => {
          const values = {
            elements: orderedElements(text(data, "elements")),
            ...(data.get("label") && {name: text(data, "label")})
          };
          return recordIntent(RECORD_FAMILIES.line, "create", text(data, "id"), values, records.length);
        }}>
          <Input name="id" label="Line id" required/>
          <Input name="label" label="New line label"/>
          <label>Ordered elements
            <input aria-label="Ordered elements" name="elements" required placeholder="Comma-separated identities"
              value={elements} onChange={event => setElements(event.target.value)}/>
          </label>
          {selected?.kind === "pipe" && <button type="button"
            onClick={() => setElements(elements ? elements + ", " + selected.id : selected.id)}>
            Add selected pipe {selected.id}
          </button>}
          {user && <p role="note" data-testid="line-create-conflict">{selected?.id} belongs to {rowName(user)}.</p>}
        </Commit>
      </div>
      <ModelDataAnnotations key={selected?.id} {...props}/>
      <RulePackModelReferences {...props}/>
      {props.offered.has("check_document") && <>
        <button type="button" disabled={busy} onClick={() => void check()}>Check model records</button>
        <EngineFeedback testId="model-data-findings" diagnostics={diagnostics ?? []} error={error}
          notice={busy ? "Checking model records…" : diagnostics?.length === 0 ? "No record findings." : ""}/>
      </>}
    </section>
  );
}

function LineRow({line}: {line: TableRow}) {
  const family = RECORD_FAMILIES.line;
  return (
    <li data-testid={`line-row-${line.id}`}>
      <strong>{rowName(line)}</strong> <code>{line.id}</code>
      <Current row={line}/>
      <div className="model-data-actions">
        <Commit label={`Rename line ${line.id}`} build={data => {
          const name = text(data, "name");
          if (name === line.fields.name?.entered?.value) throw Error("Enter a different label to rename the line.");
          return recordIntent(family, "update", line.id, {name});
        }}>
          <Input name="name" label={`Rename ${line.id}`} required/>
        </Commit>
        <Commit label={`Remove line ${line.id}`} build={() => recordIntent(family, "delete", line.id)}/>
      </div>
    </li>
  );
}

export default {title: "Lines and annotations", content: LinesSection} satisfies Entry;
