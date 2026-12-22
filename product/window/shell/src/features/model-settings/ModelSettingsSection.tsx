import {useState} from "react";
import {shown, type TableRow} from "@swbpipe/tables";
import type {Entry, EntryProps} from "../entry/types.js";
import {Commit, Current, Input, quantity, text} from "../entry/controls.js";
import {documentShearModel, isPressureV3, SHEAR_MODEL_CHOICES, SHEAR_MODEL_LABEL} from "../pressure-authoring/pressureContract.js";
import {
  NODE_PROXIMITY_TOLERANCE_PATH, PRESSURE_ELONGATION_PATH, SHEAR_MODEL_PATH,
  affectedLoads, axes, chooseWeight, clearNodeProximityToleranceIntent, clearShearModelIntent,
  pressurisedCasesNotIncluded, setNodeProximityToleranceIntent, setPressureElongationIntent,
  setShearModelIntent, setUp, weightSources
} from "./modelSettingsIntents.js";

export const SHEAR_MODEL_NOTE =
  "Applies to every straight member, tee leg, valve, flange or other rigid component, and geometry-only bend; realized arcs stay Euler–Bernoulli. The shear factor is the energy-matched one for an annular section, and Poisson's ratio is E/(2G) − 1 from each case's moduli, not an entered value.";
function caseName(loadCase: { id: string; label?: string }): string {
  const label = typeof loadCase.label === "string" ? loadCase.label.trim() : "";
  return label && label !== loadCase.id ? `${label} (${loadCase.id})` : loadCase.id;
}

function name(row: TableRow) {
  const value = row.fields.name?.entered?.value;
  return caseName({id:row.id,label:typeof value === "string" ? value : undefined});
}

function BareWeight({records}: Pick<EntryProps,"records">) {
  const [target,setTarget] = useState("");
  const pipes = records.filter(row => row.kind === "pipe");
  const row = pipes.find(item => item.id === target);
  const sources = weightSources.filter(([field]) => row?.fields[field]?.entered);
  const basis = row?.fields.bare_basis?.entered?.value;
  const conversion = row?.fields.conversion_basis?.entered?.value;
  const chosen = sources.find(([,id]) => id === basis);
  const gravity = row?.fields.conversion_gravity?.entered?.value;
  return <fieldset>
    <legend>Bare-pipe weight</legend>
    <label>Weight pipe
      <select value={target} onChange={event => setTarget(event.target.value)}>
        <option value="">Choose…</option>
        {pipes.map(pipe => <option key={pipe.id}>{pipe.id}</option>)}
      </select>
    </label>
    {row && <div key={target}>
      <Current row={row} fields={[...sources.map(([field]) => field),"bare_basis","conversion_basis","conversion_gravity"]}/>
      {!sources.length && <p>No weight source on this pipe.</p>}
      {sources.length > 1 && !chosen && <p role="alert">Competing weights. Choose a source explicitly.</p>}
      {chosen && <p>Selected · {chosen[2]} · {conversion === "mass_per_length" && gravity
        ? "Mass per length × " + shown(gravity)
        : conversion === "force_per_length" ? "Force per length already supplied. No multiplication by gravity."
        : "Conversion not resolved"}</p>}
      {sources.length > 0 && <Commit label="Choose bare weight" build={data => chooseWeight(row,
        text(data,"basis"),quantity(data,"acceleration"))}>
        <label>Weight source
          <select name="basis" required defaultValue="">
            <option value="">Choose…</option>
            {sources.map(([,id,title]) => <option value={id} key={id}>{title}</option>)}
          </select>
        </label>
        <Input name="acceleration" label="Conversion gravity" units={["m/s^2"]} required/>
        <small>Record the acceleration with the choice. Only a mass per length needs conversion to force.</small>
      </Commit>}
    </div>}
  </fieldset>;
}

export function ModelSettingsSection({project,records}: EntryProps) {
  const authored = project.fields[NODE_PROXIMITY_TOLERANCE_PATH]?.entered;
  const offer = project.fields[NODE_PROXIMITY_TOLERANCE_PATH]?.offered;
  const authoredShear = documentShearModel(project);
  const exactDocument = isPressureV3(project);
  const loadCases = records.filter(row => row.kind === "case");
  const notIncluded = pressurisedCasesNotIncluded(loadCases);
  const affected = affectedLoads(records);
  return <section>
    <fieldset>
      <legend>Up direction</legend>
      <Current row={project} fields={["up","gravity"]}/>
      {!project.fields.up?.entered && affected.length > 0 && <p role="alert">Up direction missing.</p>}
      <p>Changing up leaves node coordinates fixed.</p>
      <span id="affected-loads">Affected loads</span>{" "}
      <output aria-labelledby="affected-loads">{affected.map(load =>
        load.id + (load.kind === "weight_load" ? " (gravity)" : " (wind elevation)")).join(", ") || "None"}</output>
      <Commit label="Set up direction" build={data => setUp(project,text(data,"up"))}>
        <Input name="up" label="Signed up axis" options={axes} required/>
      </Commit>
    </fieldset>
    <BareWeight records={records}/>
    <fieldset className="model-data-fieldset" data-testid="model-settings-node-proximity">
      <legend>Node-proximity tolerance</legend>
      <Current row={project} fields={[NODE_PROXIMITY_TOLERANCE_PATH]}/>
      {offer !== undefined && <Commit label="Use offered tolerance" build={() => ({
        operation:"use_offered_value",arguments:{target:project.id,field:NODE_PROXIMITY_TOLERANCE_PATH},
      })}>
        <span id="tolerance-default">Offered default</span>{" "}
        <output aria-labelledby="tolerance-default">{shown(offer)}</output>
      </Commit>}
      <p className="model-data-note">Unjoined nodes this close are reported as near duplicates before solving.</p>
      <Commit label="Set tolerance" build={data => setNodeProximityToleranceIntent(project,
        text(data,"tolerance"),text(data,"toleranceUnit"))}>
        <Input name="tolerance" label="Node-proximity tolerance" units={["m","mm","in","ft"]} required/>
      </Commit>
      {authored && <Commit label="Clear tolerance" build={() => clearNodeProximityToleranceIntent(project)}/>}
    </fieldset>
    <fieldset className="model-data-fieldset" data-testid="model-settings-shear-model">
      <legend>{SHEAR_MODEL_LABEL}</legend>
      <Current row={project} fields={[SHEAR_MODEL_PATH,"pressure_treatment"]}/>
      {exactDocument ? <p>Change the shear model with the pressure profile under Pressure and elasticity.</p> : <>
        <p className="model-data-note" data-testid="model-settings-shear-model-note">{SHEAR_MODEL_NOTE}</p>
        <Commit label="Set shear model" build={data => setShearModelIntent(project,text(data,"model-settings-shear-model"))}>
          <div role="radiogroup" aria-label={SHEAR_MODEL_LABEL} className="model-settings-choices">
            {SHEAR_MODEL_CHOICES.map(choice => <label key={choice.value}>
              <input type="radio" name="model-settings-shear-model" value={choice.value} required
                data-testid={"model-settings-shear-model-"+choice.value}/>
              <span>{choice.label}</span>
            </label>)}
          </div>
        </Commit>
        {authoredShear && <Commit label="Clear shear model" build={() => clearShearModelIntent(project)}/>}
      </>}
    </fieldset>
    {exactDocument && <fieldset className="model-data-fieldset" data-testid="model-settings-pressure-elongation">
      <legend>Pressure elongation (Bourdon)</legend>
      {loadCases.length === 0 ? <p className="model-data-note">This document has no load cases.</p> :
        <Elongation loadCases={loadCases}/>}
      {notIncluded.length > 0 && <p data-testid="model-settings-pressure-elongation-not-included">
        Not included · {notIncluded.map(name).join(", ")}
      </p>}
    </fieldset>}
  </section>;
}

function Elongation({loadCases}: {loadCases:readonly TableRow[]}) {
  const [chosen,setChosen] = useState<string[]>([]);
  return <Commit label="Apply pressure elongation" build={data => {

          const action = text(data,"elongation");
          return setPressureElongationIntent(loadCases.filter(row => chosen.includes(row.id)),
            action === "Clear" ? undefined : action === "Include");
        }}>
          <fieldset className="model-data-fieldset" data-testid="model-settings-pressure-elongation-cases">
            <legend>Operating load cases</legend>
            {loadCases.map(loadCase => <div key={loadCase.id}>
              <button type="button" aria-pressed={chosen.includes(loadCase.id)}
                onClick={() => setChosen(prior => prior.includes(loadCase.id)
                  ? prior.filter(id => id !== loadCase.id) : [...prior,loadCase.id])}>
                {name(loadCase)}
              </button>
              <Current row={loadCase} fields={[PRESSURE_ELONGATION_PATH]}/>
            </div>)}
          </fieldset>
          <Input label="Pressure elongation" name="elongation" options={["Include","Exclude","Clear"]} required/>
        </Commit>;
}

export default {title:"Model settings",content:ModelSettingsSection} satisfies Entry;
