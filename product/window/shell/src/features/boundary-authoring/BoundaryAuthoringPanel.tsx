import {RecordOptions} from "../entry/recordOptions.js";
import { useId, useState } from "react";
import type { Entry, EntryProps } from "../entry/types.js";
import { Commit, Current } from "../entry/controls.js";
import { boundaryMembers, buildBoundaryBatch, DOFS, emptyBoundaryDraft, memberNotes, type BoundaryDraft } from "./boundaryDraft.js";

function TextField({label,value,choices,identities,onChange}:{
  label:string; value:string; choices?:string[]; identities?:boolean; onChange:(value:string)=>void;
}) {
  return <label>{label}{choices ?
    <select aria-label={label} value={value} onChange={event => onChange(event.target.value)}>
      {identities ? <RecordOptions ids={choices}/> : <>
        <option value="">Choose…</option>
        {choices.map(choice => <option key={choice}>{choice}</option>)}
      </>}
    </select> :
    <input aria-label={label} value={value} onChange={event => onChange(event.target.value)}/>}</label>;
}

export function BoundaryAuthoringPanel({records}: EntryProps) {
  const inventory = useId();
  const [showMembers, setShowMembers] = useState(false);
  const [draft, setDraft] = useState(emptyBoundaryDraft);
  const set = <K extends keyof BoundaryDraft>(key: K, value: BoundaryDraft[K]) => setDraft(previous => ({ ...previous, [key]: value }));
  const members = records.filter(row => row.kind === "support" && /:(rigid|spring:[UR][XYZ])$/.test(row.id));
  const nodes = records.filter(row => row.kind === "node");
  const node = nodes.find(row => row.id === draft.node);
  let proposed;
  let invalid;
  try {
    proposed = boundaryMembers(records,draft);
  } catch (reason) {
    invalid = String(reason);
  }
  return <section id="boundary-authoring" tabIndex={-1} aria-labelledby="boundary-authoring-title">
    <h2 id="boundary-authoring-title">Equipment and nozzle boundaries</h2>
    <span id={inventory}>Boundary member count</span>{" "}<output aria-labelledby={inventory}>{members.length}</output>
    <p>Enter an equipment reference and explicit global DOF mechanics at an existing node. A single batch creates ordinary rigid and spring support members. No equipment flexibility or nozzle allowable checks are implied.</p>
    <Commit label="Create boundary" build={() => buildBoundaryBatch(records,draft)}>
    <fieldset>
      <legend>Boundary draft</legend>
      <TextField label="Boundary ID" value={draft.boundaryId} onChange={value => set("boundaryId", value)} />
      <TextField label="Boundary label" value={draft.label} onChange={value => set("label", value)} />
      <TextField label="Boundary kind" value={draft.kind} choices={["equipment", "equipment_nozzle"]} onChange={value => set("kind", value as BoundaryDraft["kind"])} />
      <TextField label="Equipment reference" value={draft.equipmentReference} onChange={value => set("equipmentReference", value)} />
      {draft.kind === "equipment_nozzle" && <TextField label="Nozzle reference" value={draft.nozzleReference} onChange={value => set("nozzleReference", value)} />}
      <TextField identities label="Boundary node" value={draft.node} choices={nodes.map(row => row.id)} onChange={value => set("node",value)}/>
      <Current recordPrompt="Choose…" row={node} fields={["x","y","z"]}/>
      <TextField label="Boundary provenance" value={draft.provenance} onChange={value => set("provenance", value)} />
      <TextField label="Boundary coordinate system" value={draft.coordinateSystem} choices={["global"]} onChange={value => set("coordinateSystem", value)} />
      {DOFS.map(dof => {
        const row = draft.dofs[dof];
        const update = (key: string, value: string) => set("dofs", { ...draft.dofs, [dof]: { ...row, [key]: value } });
        return <fieldset key={dof}>
          <legend>{dof}</legend>
          <TextField label={`${dof} mode`} value={row.mode} choices={["free", "rigid", "spring"]} onChange={value => update("mode", value)} />
          {row.mode === "spring" && <>
            <p>Positive {dof.startsWith("U") ? "linear" : "rotational"} stiffness with an explicit compatible unit is required.</p>
            <TextField label={`${dof} stiffness value`} value={row.value} onChange={value => update("value", value)} />
            <TextField label={`${dof} stiffness unit`} value={row.unit} onChange={value => update("unit", value)} />
          </>}
        </fieldset>;
      })}
    </fieldset>
    {proposed && <div aria-label="Boundary member draft">
      <p>Support names and notes to be entered, in order. Each member uses the chosen node and global DOFs.</p>
      <ol>{proposed.map(member => <li key={member.id}>{member.id} · {member.label} · {memberNotes(member)}</li>)}</ol>
    </div>}
    {invalid && <p id="boundary-draft-reason" role="status">{invalid}</p>}
    <button type="button" onClick={() => setDraft(emptyBoundaryDraft())}>Clear / cancel boundary draft</button>
    </Commit>
    <button type="button" aria-expanded={showMembers} onClick={() => setShowMembers(!showMembers)}>
      Supports with boundary member IDs ({members.length})
    </button>
    {showMembers && <>
      <p>Equipment and nozzle references are recorded in support notes. Deletion may leave a partial group.</p>
      {members.map(member => <Current key={member.id} row={member}/>)}
    </>}
  </section>;
}

export default {title:"Equipment boundaries",content:BoundaryAuthoringPanel} satisfies Entry;
