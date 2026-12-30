import {useId} from "react";
import type {EntryProps} from "../entry/types.js";
import {Commit, Current, Input, text} from "../entry/controls.js";
import {identityLabel, listIdentityLabel} from "../entry/recordOptions.js";
import {referencePack, removeReference, REDISTRIBUTION_STATUSES, rulePackReference} from "./modelDataIntents.js";

export function RulePackModelReferences({records}: EntryProps) {
  const summary = useId();
  const references = records.filter(row => row.kind === "rule_pack_ref");
  return (
    <div className="report-list" data-testid="rule-pack-model-references">
      <h3>Used with this model</h3>
      <div id={summary}>Referenced pack identities</div>
      <output aria-labelledby={summary}>{references.map(row => listIdentityLabel(row.id)).join(", ") || "None"}</output>
      <small>A reference records which pack the model uses. It never makes a check pass.</small>
      {references.length === 0 ? <small data-testid="rule-pack-model-references-empty">No rule pack is referenced by this model.</small> : null}
      {references.map(reference => (
        <article className="operation-record" key={reference.id} data-testid={`rule-pack-model-ref-${reference.id}`}>
          <strong>{identityLabel(reference.id)}</strong>
          <Current row={reference} recordPrompt="Choose…" />
          <Commit label={`Remove reference ${identityLabel(reference.id)}`} build={() => removeReference(reference.id)} />
        </article>
      ))}
      <Commit label="Use with this model" build={data => referencePack(text(data, "id"),
        rulePackReference(text(data, "name"), text(data, "version"), text(data, "checksum"), text(data, "status")), records.length)}>
        <Input name="id" label="Pack id" required/>
        <Input name="name" label="Pack name" required/>
        <Input name="version" label="Pack version" required/>
        <Input name="checksum" label="Stamped checksum" required/>
        <Input name="status" label="Redistribution status" required options={REDISTRIBUTION_STATUSES}/>
      </Commit>
    </div>
  );
}
