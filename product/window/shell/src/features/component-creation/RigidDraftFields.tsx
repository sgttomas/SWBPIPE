import {RecordOptions} from "../entry/recordOptions.js";
import { useId, useState, type ReactElement } from "react";
import { Commit, Current } from "../entry/controls.js";
import type { Entry, EntryProps } from "../entry/types.js";
import { ConnectorDraftFields } from "./ConnectorDraftFields.js";
import { ECCENTRIC_OFFSET_CONVENTION } from "./eccentricOffsetConvention.js";
import { CENTER_OF_GRAVITY_CONVENTION, buildCreateComponentIntent, defaultComponentDraft,
  creatableComponentKinds, type CreatableComponentKind, type ComponentDraft } from "./componentIntent.js";

type TextInput = (props: { label: string; testId: string; value: string; onChange: (value: string) => void }) => ReactElement;
type RigidKey = "rigidStiffnessScale" | "rigidScaleSourceReference";

/** W-15 (DEL-03-05): a valve's, flange's or reducer's optional DEC-045
 * stiffness scale with its source reference,
 * shared by the inspector and viewport creation forms, with the owner's R10
 * centre-of-gravity convention. Nothing is preselected or defaulted. */
export function RigidDraftFields({ draft, prefix, TextInput, update }: {
  draft: ComponentDraft;
  prefix: string;
  TextInput: TextInput;
  update: (key: RigidKey, value: string) => void;
}) {
  return (
    <>
      <p role="note" data-testid={`${prefix}-component-cog-convention`}>{CENTER_OF_GRAVITY_CONVENTION}</p>
      <TextInput label="Stiffness scale" testId={`${prefix}-component-stiffness-scale`} value={draft.rigidStiffnessScale} onChange={(value) => update("rigidStiffnessScale", value)} />
      <TextInput label="Stiffness scale source reference" testId={`${prefix}-component-scale-source`} value={draft.rigidScaleSourceReference} onChange={(value) => update("rigidScaleSourceReference", value)} />
      <p>Enter a stiffness scale (unit 1) and its source together, or leave both blank.</p>
    </>
  );
}

const lengths = ["mm","m","in","ft"];
const angles = ["deg","rad"];
const weights = ["N","kN","lbf","kg","lb"];

function TextInput({label,testId,value,onChange}:Parameters<TextInput>[0]) {
  return <label>{label}<input data-testid={testId} aria-label={label} value={value}
    onChange={event => onChange(event.target.value)}/></label>;
}

export function ComponentForm({records,project}:EntryProps) {
  const [draft,setDraft] = useState<ComponentDraft>();
  const inventory = useId();
  const components = records.filter(row => creatableComponentKinds.some(kind => kind === row.kind));
  const [shown,setShown] = useState("");
  const current = components.find(row => row.id === shown);
  const nodes = records.filter(row => row.kind === "node").map(row => row.id);
  const update = (key:keyof ComponentDraft, value:string) => {
    setDraft(before => before && {...before,[key]:value});
  };
  const input = (key:keyof ComponentDraft,label:string,options?:readonly string[], identities = false) => {
    if (!draft) return null;
    return options ? <label>{label}
      <select value={draft[key]} aria-label={label} onChange={event => update(key,event.target.value)}>
        {identities ? <RecordOptions ids={options}/> : <>
          <option value="">Choose…</option>
          {options.map(option => <option key={option}>{option}</option>)}
        </>}
      </select></label> :
      <TextInput label={label} value={draft[key]} testId={"component-"+key} onChange={value => update(key,value)}/>;
  };
  const quantity = (key:keyof ComponentDraft,label:string,unitKey:keyof ComponentDraft,units=lengths) => (
    <div className="entry-field">{input(key,label)}{input(unitKey,label+" unit",units)}</div>
  );
  return <section aria-label="Component creation">
    <h3>New component</h3>
    <span id={inventory}>Component count</span>{" "}<output aria-labelledby={inventory}>{components.length}</output>
    {components.length > 0 && <label>Inspect component
      <select aria-label="Inspect component" value={shown} onChange={event => setShown(event.target.value)}>
        <RecordOptions ids={components.map(row => row.id)}/>
      </select>
    </label>}
    <Current recordPrompt="Choose…" row={current} referenceFields={["from_node","to_node","branch_node","replaces_span"]}/>
    <label>Component kind
      <select aria-label="Component kind" value={draft?.kind ?? ""}
        onChange={event => setDraft(event.target.value ? defaultComponentDraft(event.target.value as CreatableComponentKind) : undefined)}>
        <option value="">Choose…</option>
        {creatableComponentKinds.map(kind => <option key={kind} value={kind}>{kind.replaceAll("_"," ")}</option>)}
      </select>
    </label>
    {draft && <Commit key={draft.kind} label="Insert component" build={() => buildCreateComponentIntent(project,records,draft)}>
      {input("id","Component ID")}
      {input("label","Component label")}
      {input("provenance","Component notes")}
      {draft.kind === "expansion_joint" ? <>
        {input("primaryPipeRef","Span to replace",records.filter(row => row.kind === "pipe").map(row => row.id),true)}
        <Current recordPrompt="Choose…" row={records.find(row => row.id === draft.primaryPipeRef)} referenceFields={["from_node","to_node"]} fields={["from_node","to_node"]}/>
        <ConnectorDraftFields model={project} draft={draft} prefix="create" TextInput={TextInput} update={update}/>
      </> : <>
        {input("node","From node",nodes,true)}
        {input("endNode","To node",nodes,true)}
        {input("geometrySourceReference","Geometry source")}
        {draft.kind === "bend" ? <>
          {quantity("bendRadius","Bend radius","lengthUnit")}
          {quantity("bendAngle","Bend angle","angleUnit",angles)}
          {input("inPlane","In-plane flexibility (1)")}
          {input("outOfPlane","Out-of-plane flexibility (1)")}
          {input("bendSource","Flexibility source")}
        </> : draft.kind === "tee" || draft.kind === "branch" ? <>
          {input("branchNode","Branch node",nodes,true)}
          {input("branchRunSize","Run size")}
          {input("branchHeaderSize","Header size")}
          {input("lengthUnit","Run and header size unit",lengths)}
          {quantity("branchConnectionAngle","Connection angle","angleUnit",angles)}
          {input("branchConnectionType","Connection type")}
        </> : <>
          {quantity("rigidBodyLength","Body length","lengthUnit")}
          {quantity("endASize","End A size","endASizeUnit")}
          {quantity("endBSize","End B size","endBSizeUnit")}
          {quantity("weight","Component weight","forceUnit",weights)}
          {input("centerOfGravityX","Centre of gravity X")}
          {input("centerOfGravityY","Centre of gravity Y")}
          {input("centerOfGravityZ","Centre of gravity Z")}
          {input("centerOfGravityUnit","Centre of gravity unit",lengths)}
          {input("stiffnessBehaviorReference","Stiffness behaviour reference")}
          <RigidDraftFields draft={draft} prefix="create" TextInput={TextInput} update={update}/>
          {draft.kind === "reducer" && <>
            <p>Eccentric offset · {ECCENTRIC_OFFSET_CONVENTION}.</p>
            {quantity("eccentricOffset","Eccentric offset X Y Z","offsetLengthUnit")}
          </>}
        </>}
      </>}
    </Commit>}
  </section>;
}

export default {title:"Components",content:ComponentForm} satisfies Entry;
