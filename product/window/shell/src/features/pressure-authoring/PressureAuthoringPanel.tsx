import {PressureCurrent, PressureList, pressureIds, regionPrompt} from "./PressureList.js";
import {RecordOptions, identityLabel} from "../entry/recordOptions.js";
import { useEffect, useId, useState } from "react";
import { rowName, type TableRow } from "@swbpipe/tables";
import { Commit, Current, Input, quantity, text } from "../entry/controls.js";
import type { Change, Entry, EntryProps } from "../entry/types.js";
import { documentShearModel, isPressureV3, PRESSURE_V3, shearChangeAndActivationBatch,
  SHEAR_MODEL_CHOICES, shearModelClause, SHEAR_MODEL_LABEL } from "./pressureContract.js";
import { DERIVED_SHEAR_MODULUS_PENDING, EXACT_MATERIAL_BASIS, POISSON_RATIO_REFUSAL,
  derivedShearModulusText, enteredPoissonRatio } from "./exactMaterialEntry.js";
import { JointPressureModelEditor } from "./JointPressureModelEditor.js";
import { RegionForm } from "./RegionForm.js";

export const MATERIAL_KEYS = ["constitutive_basis","elastic_modulus","shear_modulus","poisson_ratio","expansion_coefficient","notes"];
export const stressUnits = ["Pa","kPa","MPa","GPa","bar","psi","ksi"];
export const expansionUnits = ["1/K","1/degC","1/degF"];

export function optionalQuantities(data:FormData, keys:readonly string[]) {
  const values:Record<string,unknown> = {};
  for (const key of keys) {
    if (String(data.get(key) ?? "").trim() || data.get(key+"Unit")) values[key] = quantity(data,key);
  }
  return values;
}

/** An untouched control never re-enters the native value or changes its origin. */
export function checkedMaterial(data:FormData, material?:TableRow) {
  const existingBasis = material?.fields.constitutive_basis?.entered?.value;
  const values = optionalQuantities(data,["elastic_modulus","poisson_ratio","expansion_coefficient"]);
  if (data.get("constitutive_basis")) values.constitutive_basis = text(data,"constitutive_basis");
  if (data.get("notes")) values.notes = text(data,"notes");
  if ((values.constitutive_basis ?? existingBasis) !== EXACT_MATERIAL_BASIS) throw Error("Select the explicit E/nu constitutive basis.");
  if (!material || values.elastic_modulus) {
    if (!(Number(data.get("elastic_modulus")) > 0)) throw Error("Explicit positive elastic modulus is required.");
  }
  if (!material || values.poisson_ratio || !material.fields.poisson_ratio?.entered) {
    if (enteredPoissonRatio(String(data.get("poisson_ratio") ?? "")) === null ||
      data.get("poisson_ratioUnit") !== "1") throw Error(POISSON_RATIO_REFUSAL);
  }
  if (!Object.keys(values).length) throw Error("Enter at least one material property.");
  return values;
}

function MaterialInputs({read,material}:Pick<EntryProps,"read"> & {material?:TableRow}) {
  const [input,setInput] = useState<FormData>();
  const [line,setLine] = useState(DERIVED_SHEAR_MODULUS_PENDING);
  useEffect(() => {
    let active = true;
    const pair = (key:string) => {
      const stored = material?.fields[key]?.entered?.value;
      const raw = String(input?.get(key) ?? "");
      const unit = String(input?.get(key+"Unit") ?? "");
      if (!raw && !unit && stored && typeof stored === "object" && "unit" in stored) return [String(stored.value),stored.unit];
      return [raw,unit];
    };
    const [e,unit] = pair("elastic_modulus");
    const [nu,nuUnit] = pair("poisson_ratio");
    setLine(DERIVED_SHEAR_MODULUS_PENDING);
    void derivedShearModulusText(read,e,nu,unit,nuUnit).then(
      answer => { if (active) setLine(answer); },
      error => { if (active) setLine(String(error)); },
    );
    return () => { active = false; };
  },[input,material,read]);
  return <fieldset onChange={event => {
    const form = event.currentTarget.form;
    if (form) setInput(new window.FormData(form));
  }}>
    <legend>Exact material E/nu</legend>
    <Input label="Constitutive basis" name="constitutive_basis" options={[EXACT_MATERIAL_BASIS]} required={!material}/>
    <Input label="Elastic modulus E" name="elastic_modulus" units={stressUnits} required={!material}/>
    <Input label="Poisson ratio nu" name="poisson_ratio" units={["1"]} required={!material}/>
    <p data-testid="exact-material-derived-shear">{line}</p>
    <Input label="Thermal expansion coefficient" name="expansion_coefficient" units={expansionUnits}/>
    <Input label="Constitutive provenance" name="notes"/>
    <p>The exact profile derives G from the selected E and ν. An existing G remains recorded.</p>
  </fieldset>;
}

export function MaterialConstitutiveForm({material,read}:Pick<EntryProps,"read"> & {material:TableRow}) {
  return <section aria-label="Exact material constitutive inputs">
    <Current row={material} recordPrompt="Choose…" fields={MATERIAL_KEYS}/>
    <Commit label="Apply constitutive properties" build={data => ({
      operation:"set_field",arguments:{target:material.id,record:"material",values:checkedMaterial(data,material)},
    })}>
      <p>Blank controls keep the current entry. To change a quantity, enter both its value and unit.</p>
      <MaterialInputs read={read} material={material}/>
    </Commit>
  </section>;
}

function CreateExactMaterial({records,read}:EntryProps) {
  return <details open><summary>Create explicit E/nu material</summary>
    <Commit label="Create exact material" build={data => {
      const target = text(data,"id");
      if (records.some(row => row.id === target)) throw Error("Material ID already exists.");
      const values = checkedMaterial(data);
      if (data.get("name")) values.name = text(data,"name");
      return {operation:"create_material",arguments:{target,position:records.length,values}};
    }}>
      <Input label="Exact material ID" name="id" required/>
      <Input label="Exact material label" name="name"/>
      <MaterialInputs read={read}/>
    </Commit>
  </details>;
}

export function pressureProfileLine(project:TableRow):string | null {
  if (!isPressureV3(project)) return null;
  const selected = documentShearModel(project);
  const lead = "Exact pressure treatment selected.";
  if (!selected) return lead;
  const clause = shearModelClause(selected);
  return lead+" "+clause.charAt(0).toUpperCase()+clause.slice(1)+".";
}

export type PressureOpenItem = Readonly<{ kind: "allowance" | "regions" | "shear"; id?: string; text: string }>;
export function pressureOpenItems(project:TableRow, records:readonly TableRow[]): PressureOpenItem[] {
  if (!isPressureV3(project)) return [];
  // Why: An entered name or number can equal the ID. Format only the fallback supplied to rowName.
  const title = (row:TableRow) => rowName({...row,id:identityLabel(row.id)});
  return [
    ...records.filter(row => row.kind === "section" && !row.fields.corrosion_allowance?.entered)
      .map(row => ({ kind: "allowance" as const, id: row.id, text: `${title(row)} has not been given a corrosion allowance` })),
    ...records.filter(row => row.kind === "case" && !row.fields.pressure_regions?.entered)
      .map(row => ({ kind: "regions" as const, id: row.id, text: `${title(row)} has not been given pressure regions` })),
    ...(documentShearModel(project) ? [] : [{ kind: "shear" as const, text: "Choose whether shear deformation is included." }])
  ];
}

export function pressureRegionsCountLine(project:TableRow, records:readonly TableRow[]):string | null {
  if (!isPressureV3(project)) return null;
  const cases = records.filter(row => row.kind === "case");
  const carrying = cases.filter(row => {
    const list = row.fields.pressure_regions?.entered?.value;
    return Array.isArray(list) && list.length;
  }).length;
  if (carrying === cases.length) return null;
  return carrying === 0 ? "No load case has a pressure region yet." : `${carrying} of ${cases.length} load cases have pressure regions.`;
}

export function pressureRegionsFact(loadCase:TableRow):string {
  const regions = loadCase.fields.pressure_regions?.entered?.value;
  if (!Array.isArray(regions)) return "This case has not been given pressure regions.";
  if (regions.length === 0) return "This case states no pressure regions.";
  return `${regions.length} pressure region${regions.length === 1 ? "" : "s"}.`;
}

export const PRESSURE_REGION_DEFINITION = "A region is one unbranched, equal-bore run of pipe (and any inline expansion-joint connector) between its two terminals, changing direction only at realized bends.";

export function PressureAuthoringPanel(props:EntryProps) {
  const inventory = useId();
  const {project,records} = props;
  const cases = records.filter(row => row.kind === "case");
  const [caseId,setCase] = useState("");
  const loadCase = cases.find(row => row.id === caseId);
  const open = pressureOpenItems(project,records);
  return <section aria-label="Pressure profile">
    <h3>Pressure profile</h3>
    <span id={inventory}>Pressure inventory</span>{" "}<output aria-labelledby={inventory}>{[
      "Materials · "+records.filter(row => row.kind === "material").length,
      "Regions · "+records.filter(row => row.kind === "pressure_region").length,
      "Ends · "+records.filter(row => row.kind === "end").length,
    ].join(" / ")}</output>
    <Current row={project} fields={["pressure_treatment","shear_model"]}/>
    <p>{pressureProfileLine(project) ?? "Pressure treatment not selected."}</p>
    <p>{pressureRegionsCountLine(project,records)}</p>
    {open.length > 0 && <ul>{open.map(item => <li key={item.kind+"-"+item.id}>{item.text}</li>)}</ul>}
    <Commit label="Apply pressure profile" build={data => shearChangeAndActivationBatch(project,
      text(data,"pressure_treatment"),text(data,"shear_model"))}>
      <Input name="pressure_treatment" options={[PRESSURE_V3]} required/>
      <label>{SHEAR_MODEL_LABEL}
        <select name="shear_model" aria-label={SHEAR_MODEL_LABEL} required>
          <option value="">Choose…</option>
          {SHEAR_MODEL_CHOICES.map(choice => <option key={choice.value} value={choice.value}>{choice.label}</option>)}
        </select>
      </label>
    </Commit>
    <CreateExactMaterial {...props}/>
    <JointPressureModelEditor {...props}/>
    <label>Pressure case
      <select aria-label="Pressure case" value={caseId} onChange={event => setCase(event.target.value)}>
        <RecordOptions ids={cases.map(row => row.id)}/>
      </select>
    </label>
    {loadCase && <PressureRegionsEditor key={loadCase.id} loadCase={loadCase} records={records}/>}
  </section>;
}

export function caseRegions(loadCase:TableRow, pressure_regions:readonly string[]):Change {
  return {operation:"set_field",arguments:{record:"case",target:loadCase.id,values:{pressure_regions}}};
}

export function PressureRegionsEditor({loadCase,records}:{loadCase:TableRow;records:readonly TableRow[]}) {
  const title = rowName(loadCase);
  const current = loadCase.fields.pressure_regions?.entered?.value;
  const ids:string[] = Array.isArray(current) ? current : [];
  const regions = records.filter(row => row.kind === "pressure_region");
  const regionIds = regions.map(row => row.id);
  const [edit,setEdit] = useState("");
  const region = regions.find(row => row.id === edit);
  return <section aria-label="Case pressure regions"><h4>Pressure regions — {title === loadCase.id ? identityLabel(loadCase.id) : title}</h4>
    <p data-testid="pressure-regions-fact">{pressureRegionsFact(loadCase)}</p>
    <p>{PRESSURE_REGION_DEFINITION}</p>
    <PressureCurrent row={loadCase}/>
    {ids.filter(id => id !== edit).map(id => <PressureCurrent key={id} row={regions.find(row => row.id === id)}/>)}
    <Commit label="Use existing pressure regions" build={data => {
      const next = pressureIds(data,"pressure_regions",regionIds);
      if (!next || next.some(id => !regionIds.includes(id))) throw Error("Choose an existing region for each line.");
      return caseRegions(loadCase,next);
    }}>
      <PressureList field="pressure_regions" options={regionIds}/>
    </Commit>
    <Commit label="Set no pressure regions" build={() => caseRegions(loadCase,[])}/>
    {Array.isArray(current) && <Commit label="Remove pressure region choice" build={() => ({
      operation:"set_field",arguments:{target:loadCase.id,record:"case",values:{},remove:["pressure_regions"]},
    })}/>}
    <label>Pressure region to edit
      <select aria-label="Pressure region to edit" value={edit} onChange={event => setEdit(event.target.value)}>
        <RecordOptions ids={regionIds} prompt={regionPrompt}/>
      </select>
    </label>
    <RegionForm key={edit} records={records} region={region} attach={id => caseRegions(loadCase,[...ids,id])}/>
  </section>;
}

export default {title:"Pressure and elasticity",content:PressureAuthoringPanel} satisfies Entry;
