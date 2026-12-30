import {useId} from "react";
import type {TableRow} from "@swbpipe/tables";
import {Commit, Current, Input} from "../entry/controls.js";
import {identityLabel, listIdentityLabel} from "../entry/recordOptions.js";
import type {Entry, EntryProps} from "../entry/types.js";
import {ConditionUseControl} from "./ConditionUseControl.js";
import {PipeConditionSetField} from "./PipeConditionSetField.js";
import {createConditionSetIntent, deleteConditionSetIntent, pipesUsingSet, updateConditionSetIntent} from "./conditionSetIntents.js";

export function ConditionSetsSection(props: EntryProps) {
  const summary = useId();
  const sets = props.records.filter(row => row.kind === "condition");
  return (
    <section className="model-tree-condition-sets" aria-label="Condition sets" data-testid="condition-sets-section">
      <h3>Condition sets ({sets.length})</h3>
      <div id={summary}>Condition identities</div>
      <output aria-labelledby={summary}>{sets.map(row => listIdentityLabel(row.id)).join(", ") || "None"}</output>
      <div id={summary+"-assignments"}>Assignment identities</div>
      <output aria-labelledby={summary+"-assignments"}>{props.records.filter(row => row.kind === "operating_values")
        .map(row => listIdentityLabel(row.id)).join(", ") || "None"}</output>
      <p className="model-data-note">
        Name the condition, enter each pipe’s operating values and choose which conditions a case uses.
      </p>
      {sets.length === 0 ? <p data-testid="condition-sets-empty">No condition sets in this model.</p> : (
        <ul className="model-data-list">
          {sets.map(set => <ConditionSetRow key={set.id} set={set} {...props} />)}
        </ul>
      )}
      <CreateConditionSet {...props} />
      <PipeConditionSetField {...props} />
      <ConditionUseControl {...props} />
    </section>
  );
}

function CreateConditionSet(props: EntryProps) {
  return (
    <div data-testid="condition-set-create-form">
      <Commit label="Create condition set" build={data => createConditionSetIntent(data, props.records.length)}>
        <fieldset className="condition-set-fields">
          <legend>New condition set</legend>
          <Input name="id" label="Condition set id" required />
          <Input name="name" label="Condition set label" required />
        </fieldset>
      </Commit>
    </div>
  );
}

function ConditionSetRow({set, records}: EntryProps & {set: TableRow}) {
  const label = identityLabel(set.id);
  const users = pipesUsingSet(records, set.id);
  const cases = records.filter(row => row.kind === "case" &&
    ["pressure_condition", "temperature_condition", "contents_condition"].some(key => row.fields[key]?.entered?.value === set.id));
  return (
    <li data-testid={`condition-set-row-${set.id}`}>
      <strong>{label}</strong>
      <Current row={set} recordPrompt="Choose…" />
      <div className="model-data-actions">
        <Commit label={`Rename condition ${label}`} build={data => updateConditionSetIntent(set, data)}>
          <Input name="name" label={`Rename ${label}`} required />
        </Commit>
        <Commit label={`Remove condition ${label}`} build={() => deleteConditionSetIntent(set)} />
      </div>
      {users.length || cases.length ? (
        <p role="note" data-testid={`condition-set-in-use-${set.id}`}>
          In use by {[...users,...cases.map(row => row.id)].map(id => listIdentityLabel(id)).join(", ")}. Clear assignments and case selections before removal.
        </p>
      ) : null}
    </li>
  );
}

export default {title: "Operating conditions", content: ConditionSetsSection} satisfies Entry;
