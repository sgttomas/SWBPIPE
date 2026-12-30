import {useId} from "react";
import {rowName, type TableRow} from "@swbpipe/tables";
import type {EntryProps, Entry} from "../entry/types.js";
import {Commit, Current, Input, text} from "../entry/controls.js";
import {EngineFeedback} from "../condition-sets/engineCheckedQueue.js";
import {createLine, changeLine, removeLine, lineOfPipe} from "./modelDataIntents.js";
import {elementIds, identityLabel, identityValue, OrderedTargets, orderedTargets, StoredTargets} from "./OrderedTargets.js";
import {useModelDataCheck} from "./useModelDataQueue.js";
import {ModelDataAnnotations} from "./ModelDataAnnotations.js";
import {RulePackModelReferences} from "./RulePackModelReferences.js";

export function LinesSection(props: EntryProps) {
  const {records, selected} = props;
  const summary = useId();
  const lines = records.filter(row => row.kind === "line");
  const pipe = selected?.kind === "pipe" && records.find(row => row.kind === "pipe" && row.id === selected.id);
  const user = pipe && lineOfPipe(lines, pipe.id);
  const {busy,error,diagnostics,check} = useModelDataCheck(props);

  return (
    <section className="model-tree-lines" aria-label="Lines" data-testid="lines-section">
      <h3>Lines and annotations</h3>
      <div id={summary}>{lines.length ? "Line count" : "Line identities"}</div>
      <output aria-labelledby={summary}>{lines.length || "None"}</output>
      <p className="model-data-note">A line groups elements by identity. Renaming the line leaves those elements in place.</p>
      {lines.length === 0 ? <p data-testid="lines-empty">No lines in this model.</p> : (
        <ul className="model-data-list">
          {lines.map(line => <LineRow key={line.id} line={line} />)}
        </ul>
      )}
      <div className="model-data-create">
        <Commit label="Create line" build={data => {
          const values = {
            elements: orderedTargets(data,"elements"),
            ...(data.get("label") && {name: text(data, "label")})
          };
          return createLine(identityValue(data.get("id")), values, records.length);
        }}>
          <Input name="id" label="Line id" required/>
          <Input name="label" label="New line label"/>
          <OrderedTargets field="elements" label="Ordered elements" noun="line element" options={elementIds(records)}
            selected={pipe ? pipe.id : undefined}/>
          {pipe && user && <p role="note" data-testid="line-create-conflict">{identityLabel(pipe.id)} belongs to {identityLabel(rowName(user))}.</p>}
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
  const id = identityLabel(line.id);
  return (
    <li data-testid={`line-row-${line.id}`}>
      <strong>{identityLabel(rowName(line))}</strong> <code>{id}</code>
      <Current row={{...line,id}} fields={Object.keys(line.fields).filter(field => field !== "elements")}/>
      <StoredTargets row={line} field="elements"/>
      <div className="model-data-actions">
        <Commit label={`Rename line ${id}`} build={data => {
          const name = text(data, "name");
          if (name === line.fields.name?.entered?.value) throw Error("Enter a different label to rename the line.");
          return changeLine(line.id, {name});
        }}>
          <Input name="name" label={`Rename ${id}`} required/>
        </Commit>
        <Commit label={`Remove line ${id}`} build={() => removeLine(line.id)}/>
      </div>
    </li>
  );
}

export default {title: "Lines and annotations", content: LinesSection} satisfies Entry;
