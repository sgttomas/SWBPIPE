import {RecordOptions, recordLabel, identityValue} from "../entry/recordOptions.js";
import { useId, useState, type ReactNode } from "react";
import type { TableRow } from "@swbpipe/tables";
import type { Change, Entry, EntryProps } from "../entry/types.js";
import { Commit, Current, Input, quantity, text } from "../entry/controls.js";
import { DIRECTION_AXES, EMPTY_DIRECTION_TEXT, parseDirectionEntry, storedDirectionText, type DirectionText } from "./supportDirection.js";

const DOFS = ["UX", "UY", "UZ", "RX", "RY", "RZ"];
/** Product labels for the stored support family enums. */
export const FAMILIES = [
  { value: "anchor", label: "Anchor" },
  { value: "guide", label: "Guide" },
  { value: "line_stop", label: "Line stop" },
  { value: "rest", label: "Rest" },
  { value: "gap", label: "Gap" },
  { value: "friction", label: "Friction" },
  { value: "linear_spring", label: "Linear spring" },
  { value: "variable_spring_hanger", label: "Variable spring hanger" },
  { value: "spring_hanger", label: "Spring hanger" },
  { value: "constant_effort_support", label: "Constant-effort support" },
  { value: "snubber", label: "Snubber" }
] as const;

function FamilyField({ create }: {create: boolean}) {
  return <label>Support family
    <select name="family" aria-label="Support family" required={create}>
      <option value="">{create ? "Choose…" : "Keep family"}</option>
      {FAMILIES.map(({value,label}) => <option key={value} value={value}>{label}</option>)}
    </select>
  </label>;
}

/** A friction normal may come from a rigid translation or a bearing rest,
 * including a rest with an explicit direction (IF-08 support::friction). */
export function normalSourceDofs(candidate: TableRow): string[] {
  const family = candidate.fields.family?.entered?.value;
  if (!["anchor","guide","line_stop","rest"].includes(String(family))) return [];
  const axes = candidate.fields.restraints?.entered?.value;
  const translations = Array.isArray(axes) ? axes.filter(axis => /^U[XYZ]$/.test(axis)) : [];
  if (translations.length || family !== "rest") return translations;
  const direction = DIRECTION_AXES.map(axis => candidate.fields["direction_" + axis]?.entered?.value);
  return direction.every(q => q && typeof q === "object" && "unit" in q)
    && direction.some(q => q && typeof q === "object" && "value" in q && q.value !== 0) ? ["direction"] : [];
}

const forces = ["N", "kN", "lbf"];
const lengths = ["m", "mm", "in", "ft"];
const stiffness = ["N/m", "N/mm", "kN/m", "kN/mm", "lbf/in", "lbf/ft"];
const loads = ["installed_load", "cold_load", "hot_load", "constant_load"];
const travels = ["travel", "movement_limit"];

function StiffnessFields() {
  return <fieldset>
    <legend>Support stiffness</legend>
    <Input name="stiffness_axis" label="Stiffness DOF" options={DOFS.slice(0,3)} />
    <Input name="spring_stiffness" label="Linear stiffness" units={stiffness} />
    <Input name="rotational_stiffness" label="Rotational stiffness" units={["N*m/rad"]} />
  </fieldset>;
}

function DirectionFields({ value, onChange }: { value: DirectionText; onChange: (value: DirectionText) => void }) {
  const noteId = useId();
  return <fieldset aria-describedby={noteId} data-testid="support-direction-fields">
    <legend>Direction (x, y, z)</legend>
    <p id={noteId}>Optional. Enter a pure direction in global axes, with unit 1. The components are never normalized. Leave all three blank for no change.</p>
    {DIRECTION_AXES.map(axis => <label key={axis}>{axis}<input
      aria-label={`Direction ${axis}`}
      inputMode="decimal"
      value={value[axis]}
      onChange={e => onChange({ ...value, [axis]: e.target.value })}
    /></label>)}
  </fieldset>;
}

function FieldGroup({ title, children }: { title: string; children: ReactNode }) {
  return <fieldset className="support-subgroup">
    <legend className="support-subgroup-title">{title}</legend>
    {children}
  </fieldset>;
}

export function SupportConfigurationForm(props: EntryProps) {
  const inventory = useId();
  const supports = props.records.filter(row => row.kind === "support");
  const [id,setId] = useState("");
  const support = supports.find(row => row.id === id);
  const perCase = props.records.filter(row => row.kind === "support_choice"
    && support && row.fields.support?.entered?.value === support.id);
  return <section id="rich-support-form" tabIndex={-1} aria-label="Support configuration">
    <h3>Support configuration</h3>
    <span id={inventory}>Support count</span>{" "}<output aria-labelledby={inventory}>{supports.length}</output>
    <p>Choose the support family and enter its physical inputs. Family names do not supply restraints or engineering values.</p>
    <label>Support to edit
      <select aria-label="Support to edit" value={id} onChange={e => setId(e.target.value)}>
        <RecordOptions ids={supports.map(row => row.id)} prompt="Create a new support"/>
      </select>
    </label>
    <Current row={support} recordPrompt="Create a new support" referenceFields={["node","normal_support"]}/>
    {perCase.length > 0 && <section aria-label="Support choices by case">
      <h4>Per-case participation</h4>
      {perCase.map(row => <Current key={row.id} row={row}/>)}
    </section>}
    <SupportEditor key={JSON.stringify(id)} {...props} support={support}/>
  </section>;
}

export function supportChange(
  data: FormData, records: readonly TableRow[], support: TableRow | undefined, direction: DirectionText,
): Change {
  const target = support?.id ?? text(data,"id");
  if (!support && records.some(row => row.id === target)) throw Error("Support ID already exists. Enter a unique ID.");
  const values: Record<string,unknown> = {};
  const optional = (key: string) => Boolean(String(data.get(key) ?? "").trim());
  if (!support || data.get("node")) values.node = identityValue(data.get("node"));
  if (data.get("normal_support")) values.normal_support = identityValue(data.get("normal_support"));
  if (!support) {
    values.family = text(data,"family");
    if (optional("name")) values.name = text(data,"name");
  }
  for (const key of ["family","stiffness_axis","hanger_type","sense","snubber_response",
    "hardware","source_reference","load_side_review_reference","notes"]) {
    if (optional(key)) values[key] = text(data,key);
  }
  for (const key of ["spring_stiffness","rotational_stiffness",...loads,...travels,
    "gap","friction_coefficient","reference_load","snubber_stiffness"]) {
    if (optional(key) || optional(key+"Unit")) values[key] = quantity(data,key);
  }
  const restraints = data.getAll("restraints");
  if (restraints.length && data.has("no_axes")) throw Error("Clear restraints before choosing no restrained DOFs.");
  if (restraints.length || data.has("no_axes")) values.restraints = restraints;
  if (!support && !values.restraints) throw Error("Specify the restraints or explicitly choose no restrained DOFs.");
  const remove: string[] = [];
  const components = parseDirectionEntry(direction);
  if (components) Object.assign(values,components);
  if (data.has("clear_direction")) {
    if (components) throw Error("Clear the three direction entries before removing the stored direction.");
    for (const axis of DIRECTION_AXES) if (support?.fields["direction_"+axis]?.entered) remove.push("direction_"+axis);
  }
  if (values.normal_support && values.reference_load) throw Error("Use either an entered normal reaction or a derived source.");
  if (values.normal_support && !records.some(row => row.kind === "support" && row.id === values.normal_support
    && row.id !== target && normalSourceDofs(row).length)) throw Error("Select a rigid or bearing source for the normal reaction.");
  if (support) {
    if (values.normal_support && support.fields.reference_load?.entered) remove.push("reference_load");
    if (values.reference_load && support.fields.normal_support?.entered) remove.push("normal_support");
    if (!Object.keys(values).length && !remove.length) throw Error("Enter a change to the selected support.");
    return {operation:"update_support", arguments:{target,record:"support",values,...(remove.length ? {remove} : {})}};
  }
  return {operation:"create_support",arguments:{target,position:records.length,values}};
}

function SupportEditor({ records, support }: EntryProps & {support?: TableRow}) {
  const create = !support;
  const [directionText, setDirectionText] = useState<DirectionText>(EMPTY_DIRECTION_TEXT);
  const [axes,setAxes] = useState<string[]>([]);
  const [hanger,setHanger] = useState(false);
  const [nonlinear,setNonlinear] = useState(false);
  const [snubber,setSnubber] = useState(false);
  const [showStiffness,setShowStiffness] = useState(false);
  const storedDirection = support && storedDirectionText(support);
  const nodeOptions = records.filter(row => row.kind === "node").map(row => row.id);
  const eligible = records.filter(row => row.kind === "support" && row !== support && normalSourceDofs(row).length > 0);
  return <Commit label={create ? "Create support" : "Apply support configuration"}
    build={data => supportChange(data,records,support,directionText)}>
    <fieldset>
      <legend>{create ? "New support" : "Edit support"}</legend>
      {create ? <>
        <Input name="id" label="Support ID" required/>
        <Input name="name" label="Support label"/>
      </> : <p className="support-identity">{recordLabel(support.id,"Create a new support")} · Blank fields keep their stored values.
        Choosing restraints replaces the whole set.</p>}
      <Input recordIds name="node" label="Support node" options={nodeOptions} required={create}/>
      {storedDirection && <p data-testid="support-direction-stored">Direction (x, y, z), stored: <output aria-label="Stored direction">{storedDirection}</output></p>}
      <FamilyField create={create}/>
      <fieldset className="support-dofs">
        <legend>Restrained degrees of freedom</legend>{DOFS.map(dof =>
          <button type="button" key={dof} aria-label={`Restrain ${dof}`} aria-pressed={axes.includes(dof)}
            onClick={() => setAxes(current => current.includes(dof)
              ? current.filter(item => item !== dof) : [...current,dof])}>{dof}</button>)}
        {DOFS.filter(dof => axes.includes(dof)).map(dof =>
          <input key={dof} type="hidden" name="restraints" value={dof}/>)}
      </fieldset>
      <label><input type="checkbox" name="no_axes"/>No restrained DOFs</label>
      <Input name="notes" label="Support provenance"/>
      <label><input type="checkbox" checked={showStiffness} onChange={e => setShowStiffness(e.target.checked)}/>Include support stiffness</label>
      {showStiffness && <StiffnessFields/>}
      <label><input type="checkbox" checked={hanger} onChange={e => setHanger(e.target.checked)}/>Include hanger data</label>
      {hanger && <fieldset className="support-section">
        <legend>Hanger</legend>
        <Input name="hanger_type" label="Hanger type" options={["variable_spring_hanger","spring_hanger","constant_effort_support"]}/>
        <p>Variable hangers require explicit stiffness, installed/cold/hot loads, travel or movement limit, and source. Constant-effort supports require constant load, travel or movement limit, and source.</p>
        <FieldGroup title="Loads">
          {loads.map(key => <Input key={key} name={key} label={`Hanger ${key.replaceAll("_", " ")}`} units={forces}/>)}
        </FieldGroup>
        <FieldGroup title="Travel">
          {travels.map(key => <Input key={key} name={key} label={`Hanger ${key.replaceAll("_", " ")}`} units={lengths}/>)}
        </FieldGroup>
        <FieldGroup title="Sources and references">
          {["hardware","source_reference","load_side_review_reference"].map(key => <Input
            key={key} name={key} label={`Hanger ${key.replaceAll("_", " ")}`}/>)}
        </FieldGroup></fieldset>}
      <label><input type="checkbox" checked={nonlinear} onChange={e => setNonlinear(e.target.checked)}/>Include nonlinear behavior</label>
      {nonlinear && <fieldset className="support-section">
        <legend>Nonlinear behavior</legend>
        <FieldGroup title="Behavior and state">
          <Input name="sense" label="Sense" options={["positive","negative","both"]}/>
        </FieldGroup>
        <FieldGroup title="Gap, friction and normal reaction">
          <Input name="gap" label="Gap" units={lengths}/>
          <Input name="friction_coefficient" label="Friction coefficient" units={["1"]}/>
          <Input name="reference_load" label="Normal reaction" units={forces}/>
          <Input recordIds name="normal_support" label="Reaction source support" options={eligible.map(row => row.id)}/>
          <p>Choose a support that restrains a translation or bears on a rest, or enter a normal reaction.
            Choosing one replaces the other.</p>
        </FieldGroup>
      </fieldset>}
      <label><input type="checkbox" checked={snubber} onChange={e => setSnubber(e.target.checked)}/>Include snubber data</label>
      {snubber && <fieldset><legend>Snubber</legend>
        <Input name="snubber_response" options={["rigid","elastic"]}/>
        <Input name="snubber_stiffness" units={stiffness}/>
      </fieldset>}
      <DirectionFields value={directionText} onChange={setDirectionText}/>
      {storedDirection && <label><input type="checkbox" name="clear_direction"/>Remove stored direction</label>}
    </fieldset>
  </Commit>;
}

export default {title:"Supports",content:SupportConfigurationForm} satisfies Entry;
