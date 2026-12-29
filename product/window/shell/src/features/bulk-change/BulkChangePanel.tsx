import {RecordOptions, recordLabel} from "../entry/recordOptions.js";
import { useId, useMemo, useState } from "react";
import { Commit, Current, Input } from "../entry/controls.js";
import type { Entry, EntryProps } from "../entry/types.js";
import { TEMPERATURE, PRESSURE, DENSITY } from "../condition-sets/conditionSetIntents.js";
import {
  BULK_CHANGE_LABELS,
  DOFS,
  SUPPORT_FAMILIES,
  TARGET_SUPPORT_FAMILIES,
  buildBulkChangeBatch,
  familyLabel,
  planBlockedReason,
  planBulkChange,
  type BulkChangeKind,
  type BulkChangeRequest,
  type Dof,
  type ReasonEntry
} from "./bulkChange.js";

const KINDS = Object.keys(BULK_CHANGE_LABELS) as BulkChangeKind[];

export function BulkChangePanel(props: EntryProps) {
  const {records,selected,offered} = props;
  const [ids,setIds] = useState<string[]>([]);
  const scope = useMemo(() => ids.flatMap(id => records.filter(row => row.id === id)),[records,ids]);
  function add(id:string) {
    if (id && !ids.includes(id)) setIds([...ids,id]);
  }
  const [clear,setClear] = useState(false);
  const [kind, setKind] = useState<BulkChangeKind | "">("");
  const [sectionId, setSectionId] = useState("");
  const [materialId, setMaterialId] = useState("");
  const [fromFamily, setFromFamily] = useState("");
  const [sense,setSense] = useState("");
  const [toFamily, setToFamily] = useState("");
  const [restraintMode, setRestraintMode] = useState<"keep" | "enter">("enter");
  const [restraints, setRestraints] = useState<readonly Dof[]>([]);
  const [removeFamily, setRemoveFamily] = useState("");
  const [radius, setRadius] = useState("");
  const [radiusUnit, setRadiusUnit] = useState("");
  const [tag, setTag] = useState("");
  const [conditionSetId, setConditionSetId] = useState("");
  const request: BulkChangeRequest | undefined = useMemo(() => {
    switch (kind) {
      case "": return undefined;
      case "section": return { kind, sectionId };
      case "material": return { kind, materialId };
      case "support-kind": return { kind, fromFamily, toFamily, sense, restraints: restraintMode === "keep" ? "keep" : restraints };
      case "support-remove": return { kind, family: removeFamily };
      case "bend-radius": return { kind, value: radius, unit: radiusUnit };
      case "tag": return { kind, tag };
      case "condition-set": return { kind, setId: conditionSetId, clear };
    }
  }, [kind, sectionId, materialId, fromFamily, toFamily, sense, restraintMode, restraints, removeFamily, radius, radiusUnit, tag, conditionSetId, clear]);
  const plan = useMemo(() => request ? planBulkChange(records,scope,request,offered) :
    {requestError:"Choose a change.",affected:[],unchanged:[],refused:[],notMatched:[]}, [records, scope, request, offered]);
  const blocked = scope.length === 0 ? "Select the entities to change first." : planBlockedReason(plan);
  const familyOptions = [<option key="" value="">Choose a kind</option>,
    ...SUPPORT_FAMILIES.map(family => <option key={family} value={family}>{familyLabel(family)}</option>)];
  return (
    <Commit label="Apply bulk change" build={data => {
      if (!request) throw Error("Choose a change.");
      return buildBulkChangeBatch(props,scope,request,data);
    }}>
      <label>Add target
        <select aria-label="Add target" value="" onChange={event => add(event.target.value)}>
          <RecordOptions ids={records.filter(row => !ids.includes(row.id)).map(row => row.id)} prompt="Choose a record"/>
        </select>
      </label>
      <button type="button" disabled={!selected || !records.some(row => row.id === selected.id)}
        onClick={() => selected && add(selected.id)}>Add selected record</button>
      {scope.map(row => <details key={row.id} open>
        <summary>{row.kind} · {recordLabel(row.id,"Choose a record")}</summary>
        <button type="button" onClick={() => setIds(ids.filter(id => id !== row.id))}>Remove {recordLabel(row.id,"Choose a record")} from selection</button>
        <Current recordPrompt="Choose a record" row={row} fields={row.kind === "bend" && !row.fields.radius
          ? [...Object.keys(row.fields), "radius"] : undefined}/>
      </details>)}
      <p data-testid="bulk-change-scope">{scope.length} selected {scope.length === 1 ? "entity" : "entities"}.</p>
      <label>Change
        <select aria-label="Change" data-testid="bulk-change-kind" value={kind} onChange={(event) => { setKind(event.target.value as BulkChangeKind); }}>
          <option value="">Choose a change</option>
          {KINDS.map((item) => <option key={item} value={item}>{BULK_CHANGE_LABELS[item]}</option>)}
        </select>
      </label>
      {kind === "section" ? (
        <label>Shared section
          <select aria-label="Shared section" data-testid="bulk-change-section" value={sectionId} onChange={(event) => setSectionId(event.target.value)}>
            <option value="">Choose a section</option>
            {records.filter(row => row.kind === "section").map((section) => <option key={section.id} value={section.id}>{section.id}</option>)}
          </select>
        </label>
      ) : null}
      {kind === "material" ? (
        <label>Material
          <select aria-label="Material" data-testid="bulk-change-material" value={materialId} onChange={(event) => setMaterialId(event.target.value)}>
            <option value="">Choose a material</option>
            {records.filter(row => row.kind === "material").map((material) => <option key={material.id} value={material.id}>{material.id}</option>)}
          </select>
        </label>
      ) : null}
      {kind === "support-kind" ? (
        <fieldset>
          <legend>Replace a support kind</legend>
          <label>Replace
            <select aria-label="Replace kind" data-testid="bulk-change-from-family" value={fromFamily} onChange={(event) => setFromFamily(event.target.value)}>{familyOptions}</select>
          </label>
          <label>With
            <select aria-label="With kind" data-testid="bulk-change-to-family" value={toFamily} onChange={(event) => setToFamily(event.target.value)}>
              <option value="">Choose a kind</option>
              {TARGET_SUPPORT_FAMILIES.map((family) => <option key={family} value={family}>{familyLabel(family)}</option>)}
            </select>
          </label>
          {toFamily === "rest" && <label>Rest sense
            <select aria-label="Rest sense" value={sense} onChange={event => setSense(event.target.value)}>
              <option value="">Choose a sense</option>
              {["positive","negative","both"].map(value => <option key={value}>{value}</option>)}
            </select>
          </label>}
          <fieldset>
            <legend>Restraints written</legend>
            <label>Restraint action
              <select aria-label="Restraint action" value={restraintMode}
                onChange={event => setRestraintMode(event.target.value === "keep" ? "keep" : "enter")}>
                <option value="enter">Write these restraints</option>
                <option value="keep">Keep each support’s restraints</option>
              </select>
            </label>
            {restraintMode === "enter" ? <p>Tick each restrained degree of freedom. None is filled in from the kind.</p> : null}
            {restraintMode === "enter" ? DOFS.map((dof) => (
              <label key={dof}><input type="checkbox" data-testid={`bulk-change-dof-${dof}`} checked={restraints.includes(dof)}
                onChange={(event) => setRestraints(DOFS.filter((item) => item === dof ? event.target.checked : restraints.includes(item)))} /> {dof}</label>
            )) : null}
          </fieldset>
        </fieldset>
      ) : null}
      {kind === "support-remove" ? (
        <label>Remove supports of kind
          <select aria-label="Remove kind" data-testid="bulk-change-remove-family" value={removeFamily} onChange={(event) => setRemoveFamily(event.target.value)}>{familyOptions}</select>
        </label>
      ) : null}
      {kind === "bend-radius" ? (
        <fieldset>
          <legend>Bend radius</legend>
          <label>Value<input aria-label="Bend radius value" data-testid="bulk-change-radius" inputMode="decimal" value={radius} onChange={(event) => setRadius(event.target.value)} /></label>
          <label>Unit<input aria-label="Bend radius unit" data-testid="bulk-change-radius-unit" value={radiusUnit} onChange={(event) => setRadiusUnit(event.target.value)} /></label>
          <p>Applies to bends and elbows that are not realized. A realized bend's radius forms its arc and is changed in the inspector.</p>
        </fieldset>
      ) : null}
      {kind === "condition-set" ? (
        <fieldset><label>Condition set
          <select aria-label="Condition set" data-testid="bulk-change-condition-set" value={conditionSetId} onChange={(event) => setConditionSetId(event.target.value)}>
            <option value="">Choose a condition set</option>
            {records.filter(row => row.kind === "condition").map((set) => <option key={set.id} value={set.id}>{set.id}</option>)}

          </select>
        </label>
        <label><input type="checkbox" checked={clear} onChange={event => setClear(event.target.checked)}/> Remove matching assignments</label>
        {!clear && <>
          {plan.affected.map(({ref},index) => <Input key={ref.id} name={"assignment-"+index} label={"Assignment ID for "+recordLabel(ref.id,"Choose a record")} required/>)}
          <Input name="temperature" units={TEMPERATURE}/>
          <Input name="pressure" label="Gauge pressure" units={PRESSURE}/>
          <Input name="contents_name"/>
          <Input name="contents_density" units={DENSITY}/>
        </>}
        </fieldset>
      ) : null}
      {kind === "tag" ? (
        <label>Tag<input aria-label="Tag" data-testid="bulk-change-tag" value={tag} onChange={(event) => setTag(event.target.value)} /></label>
      ) : null}
      <p data-testid="bulk-change-count" aria-live="polite">
        {plan.affected.length} {plan.affected.length === 1 ? "entity" : "entities"} affected; {plan.unchanged.length} unchanged; {plan.notMatched.length} not matched; {plan.refused.length} refused.
      </p>
      {plan.affected.length ? (
        <table data-testid="bulk-change-affected">
          <caption>Affected entities</caption>
          <thead><tr><th scope="col">Entity</th><th scope="col">Before</th><th scope="col">After</th></tr></thead>
          <tbody>{plan.affected.map((entry) => <tr key={`${entry.ref.kind}:${entry.ref.id}`}><td>{recordLabel(entry.ref.id,"Choose a record")}</td><td>{entry.before}</td><td>{entry.after}</td></tr>)}</tbody>
        </table>
      ) : null}
      <ReasonList title="Refused" testId="bulk-change-refused" entries={plan.refused} />
      <ReasonList title="Unchanged" testId="bulk-change-unchanged" entries={plan.unchanged} />
      <ReasonList title="Not matched" testId="bulk-change-not-matched" entries={plan.notMatched} />
      {blocked && <p id="bulk-change-blocked" data-testid="bulk-change-blocked">{blocked}</p>}
      <p>One Undo reverts the entire change.</p>
    </Commit>
  );
}

function ReasonList({ title, testId, entries }: { title: string; testId: string; entries: readonly ReasonEntry[] }) {
  const id = useId();
  if (!entries.length) return null;
  return (
    <details data-testid={testId} open={title === "Refused"}>
      <summary>{title}: {entries.length}</summary>
      <ul>{entries.map((entry,index) => <li key={`${entry.ref.kind}:${entry.ref.id}`}>
        <code id={id+index}>{title} · {recordLabel(entry.ref.id,"Choose a record")}</code>
        <output aria-labelledby={id+index}>{entry.reason}</output>
      </li>)}</ul>
    </details>
  );
}

export default {title:"Bulk change",content:BulkChangePanel} satisfies Entry;
