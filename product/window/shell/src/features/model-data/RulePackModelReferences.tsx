import {useId} from "react";
// A reference carries the stored pack's identity and stamped checksum.
// It never makes a check pass.
import type {EntryProps} from "../entry/types.js";
import {Commit, Current, Input, text} from "../entry/controls.js";
import {RECORD_FAMILIES, REDISTRIBUTION_STATUSES, recordIntent, rulePackReference} from "./modelDataIntents.js";

export function RulePackModelReferences({records}: EntryProps) {
  const summary = useId();
  const references = records.filter(row => row.kind === "rule_pack_ref");
  const family = RECORD_FAMILIES.rulePackRef;
  return (
    <div className="report-list" data-testid="rule-pack-model-references">
      <h3>Used with this model</h3>
      <div id={summary}>Referenced pack identities</div>
      <output aria-labelledby={summary}>{references.map(row => row.id).join(", ") || "None"}</output>
      <small>A reference records which pack the model uses. It never makes a check pass.</small>
      {references.length === 0 ? <small data-testid="rule-pack-model-references-empty">No rule pack is referenced by this model.</small> : null}
      {references.map(reference => (
        <article className="operation-record" key={reference.id} data-testid={`rule-pack-model-ref-${reference.id}`}>
          <strong>{reference.id}</strong>
          <Current row={reference} />
          <Commit label={`Remove reference ${reference.id}`} build={() => recordIntent(family, "delete", reference.id)} />
        </article>
      ))}
      <Commit label="Use with this model" build={data => recordIntent(family, "create", text(data, "id"),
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
