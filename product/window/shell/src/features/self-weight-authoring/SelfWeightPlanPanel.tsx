import {useId, useRef, useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import type {Entry, EntryProps, Change} from "../entry/types.js";
import {Commit, Current, Input, numeric, quantity, text} from "../entry/controls.js";
import {orderedElements} from "../model-data/modelDataIntents.js";
import {weightSources} from "../model-settings/modelSettingsIntents.js";
import {EngineFeedback, type OperationOutcomeDiagnostic} from "../condition-sets/engineCheckedQueue.js";

type Plan = {
  source_model_hash: string;
  source_evidence: unknown[];
  warnings?: OperationOutcomeDiagnostic[];
  changes: {change_kind: string; target_ref: string; field_label: string}[];
};
type Outcome = {status: string; plan?: Plan; diagnostics: OperationOutcomeDiagnostic[]};

const parts = ["pipe","contents","insulation","lining","coating","components"];

// Why: Weight targets include fittings as well as straight pipes in the IF-02 element list.
const memberKinds = new Set(["pipe","bend","tee","branch","reducer","valve","flange",
  "expansion_joint","rigid","olet","instrument","cap","unclassified"]);

function canAttachWeight(offered:EntryProps["offered"]) {
  const op = offered.get("create_primitive_load")?.operation as
    {action?:string;record?:{default?:string;alternatives?:string[]}}|undefined;
  return op?.action==="create" && (op.record?.default==="weight_load" || op.record?.alternatives?.includes("weight_load"));
}

function WeightChoices({name,label,options,selected,set}:{
  name:string; label:string; options:string[]; selected:string[]; set:(ids:string[])=>void;
}) {
  return <fieldset>
    <legend>{label}s</legend>
    {selected.map((id,index)=><Input key={index} name={name} label={label+" "+(index+1)} required
      options={options.filter(item=>item===id || !selected.includes(item))}
      onChoice={(_,next)=>set(selected.map((item,i)=>i===index ? next : item))}/>)}
    {selected.length<options.length && <button type="button" onClick={()=>set([...selected,""])}>Add {label.toLowerCase()}</button>}
    {selected.length>1 && <button type="button" onClick={()=>set(selected.slice(0,-1))}>Remove last {label.toLowerCase()}</button>}
  </fieldset>;
}

function MemberWeight({row,selected}:{row:TableRow;selected:string[]}) {
  const basis=row.fields.bare_basis?.entered?.value;
  const conversion=row.fields.conversion_basis?.entered?.value;
  const sources=weightSources.filter(([field,id])=>basis===id || row.fields[field]?.entered);
  const layers=["lining","coating","insulation"].filter(part=>selected.includes(part));
  return <fieldset>
    <legend>Stored weight inputs · {row.id}</legend>
    <Current row={row} fields={["bare_basis",...sources.map(([field])=>field),"conversion_basis","conversion_gravity",
      ...layers.flatMap(part=>[part+"_thickness",part+"_density"]),
      ...(selected.includes("components") && row.fields.component_weight ? ["component_weight"] : [])]}/>
    {conversion==="mass_per_length" && <small>Mass per length requires a separate conversion gravity.</small>}
    {conversion==="force_per_length" && <small>Force per length needs no gravity conversion.</small>}
  </fieldset>;
}

function AttachWeight({records,project}:Pick<EntryProps,"records"|"project">) {
  const [caseId,setCaseId]=useState("");
  const [draft,setDraft]=useState(0);
  const [targets,setTargets]=useState([""]);
  const [included,setIncluded]=useState([""]);
  const cases=records.filter(row=>row.kind==="case");
  const loadCase=cases.find(row=>row.id===caseId);
  const members=records.filter(row=>memberKinds.has(row.kind));
  const ids=members.map(row=>row.id);
  const up=project.fields.up?.entered?.value;
  const direction=useId();
  return <Commit label="Add self-weight" build={data=>{
    if (!loadCase || text(data,"case")!==loadCase.id) throw Error("Choose an existing load case.");
    function choices(name:string,options:string[]) {
      const values=data.getAll(name);
      if (!values.length || values.some(id=>typeof id!=="string" || !options.includes(id)) ||
        new Set(values).size!==values.length) throw Error("Choose each member and weight part once.");
      return values;
    }
    return {operation:"create_primitive_load",arguments:{case:loadCase.id,target:text(data,"load"),
      position:records.length,record:"weight_load",values:{elements:choices("elements",ids),
        parts:choices("parts",parts),gravity:quantity(data,"gravity")}}};
  }}>
    <Input name="case" label="Existing load case" options={cases.map(row=>row.id)} required
      onChoice={(_,id)=>{
        if (caseId && caseId!==id) {
          setDraft(draft+1);
          setTargets([""]);
          setIncluded([""]);
        }
        setCaseId(id);
      }}/>
    <Current row={loadCase} fields={["name","loads"]}/>
    <div key={draft}>
      <Input name="load" label="Weight load ID" required/>
      <span id={direction}>Load gravity direction</span>{" "}
      <output aria-labelledby={direction}>{typeof up==="string" && /^[+-][XYZ]$/.test(up)
        ? (up[0]==="+" ? "-" : "+")+up[1] : "Set the signed up direction in Model settings"}</output>
      <Input name="gravity" label="Load gravity" units={["m/s^2"]} required/>
      <WeightChoices name="elements" label="Weight member" options={ids} selected={targets} set={setTargets}/>
      <WeightChoices name="parts" label="Weight part" options={parts} selected={included} set={setIncluded}/>
      {members.filter(row=>targets.includes(row.id)).map(row=>
        <MemberWeight key={row.id} row={row} selected={included}/>)}
    </div>
  </Commit>;
}

function weightInputs(data: FormData, create: boolean) {
  const values: Record<string, unknown> = {};
  if (create || data.get("elements")) values.elements = orderedElements(text(data, "elements"));
  if (create || data.get("parts")) {
    const entered = orderedElements(text(data, "parts"));
    if (entered.some(part => !parts.includes(part))) throw Error("Enter only the listed weight parts.");
    values.parts = entered;
  }
  if (create || data.get("gravity") || data.get("gravityUnit")) values.gravity = quantity(data, "gravity");
  if (!Object.keys(values).length) throw Error("Choose the self-weight inputs to change.");
  return values;
}

// Why: Generated evidence cannot replace weight inputs or an entered action.
export function selfWeightPlanBatch(data: FormData, position: number, create: boolean): Change[] {
  const target = text(data, "load");
  const values = weightInputs(data, create);
  if (!create) return [{operation:"update_load", arguments:{target, record:"weight_load", values}}];
  const caseId = text(data, "caseId");
  if (data.get("empty") !== "Start empty" || data.get("regions") !== "No pressure regions") {
    throw Error("Choose an empty case and no pressure regions explicitly.");
  }
  return [
    {operation:"create_load_case", arguments:{target:caseId, position, values:{
      name:text(data,"label"), category:text(data,"category"), loads:[], pressure_regions:[]
    }}},
    {operation:"create_primitive_load", arguments:{
      target, position:position+1, record:"weight_load", case:caseId, values
    }}
  ];
}

export function selfWeightProposedChanges(reply: Outcome) {
  if (reply.status !== "ready" || !reply.plan?.source_model_hash || !reply.plan.changes.length) {
    throw Error(reply.diagnostics.map(d => `${d.code}: ${d.message} ${d.remediation ?? ""}`).join("\n")
      || "The generator did not return a plan.");
  }
  return reply.plan;
}

function WeightEvidence({read, project, revision}: EntryProps) {
  const [review, setReview] = useState<Plan>();
  const [error,setError] = useState("");
  const [pending,setPending] = useState(false);
  const generation = useRef(0);
  function reset() {
    generation.current++;
    setReview(undefined);
    setError("");
  }
  async function generate(form: HTMLFormElement) {
    reset();
    const attempt = generation.current;
    setPending(true);
    try {
      const data = new window.FormData(form);
      const up = project.fields.up?.entered?.value;
      if (typeof up !== "string" || !/^[+-][XYZ]$/.test(up)) throw Error("Choose the signed up axis first.");
      const value = text(data, "gravity");
      if (!(Number(value) > 0)) throw Error("Enter a positive acceleration opposite project up.");
      const reply = await read("generate_self_weight_operation_plan", {
        case_id: text(data,"caseId"), label: text(data,"label"), pipe_refs: orderedElements(text(data,"elements")),
        gravity: {value:numeric(up[0] === "+" ? "-" + value.trim().replace(/^\+/, "") : value),
          unit:text(data,"gravityUnit"), axis:"global_" + up[1].toLowerCase()},
        provenance:text(data,"provenance")
      });
      if (attempt === generation.current) setReview(selfWeightProposedChanges(reply as Outcome));
    } catch (reason) {
      if (attempt === generation.current) setError(String(reason));
    } finally {
      setPending(false);
    }
  }
  return <details>
    <summary>Inspect native pipe weight evidence</summary>
    <p>This separate read-only plan uses the native planner’s pipe mass inputs.
      It does not apply a load or choose the weight parts for your case.</p>
    <form onChange={reset} onSubmit={event => { event.preventDefault(); void generate(event.currentTarget); }}>
      <fieldset disabled={pending}>
        <legend>Plan inputs</legend>
        <Input name="caseId" label="Plan case ID" required/>
        <Input name="label" label="Plan case label" required/>
        <Input name="elements" label="Plan pipes" required/>
        <Input name="gravity" label="Plan gravity" units={["m/s^2"]} required/>
        <Input name="provenance" label="Self-weight provenance" required/>
        <button type="submit">Generate self-weight plan</button>
      </fieldset>
    </form>
    {error && <p role="alert">{error}</p>}
    {review && <div>
      <p>{review.changes.length} proposed changes for {review.source_evidence.length} generated loads at revision {revision}.</p>
      <EngineFeedback error="" notice="" testId="self-weight-plan" diagnostics={review.warnings ?? []}/>
      <pre aria-label="Self-weight source evidence">{JSON.stringify(review.source_evidence, null, 2)}</pre>
      <details><summary>Proposed changes and model basis</summary><p>{review.source_model_hash}</p>
        <pre>{JSON.stringify(review.changes, null, 2)}</pre></details>
    </div>}
  </details>;
}

export function SelfWeightPlanPanel(props: EntryProps) {
  const {records, project, selected} = props;
  const [mode, setMode] = useState("");
  const [load,setLoad] = useState("");
  const [pipes,setPipes] = useState("");
  const create = mode === "create";
  const attach = canAttachWeight(props.offered);
  const pipeOptions = records.filter(row => row.kind === "pipe");
  const summary = useId();
  const existing = records.filter(row => row.kind === "weight_load");
  const target = existing.find(row => row.id === load);
  return <section id="self-weight-plan" tabIndex={-1} aria-label="Self-weight planning">
    <h3>Plan self-weight loads</h3>
    <div id={summary}>Weight loads</div>
    <output aria-labelledby={summary}>{existing.map(row => row.id).join(", ") || "None"}</output>
    <Current row={project} fields={["up"]}/>
    <p>Enter positive gravity. It acts opposite project up. Load gravity is separate from the conversion used for a mass per length.</p>
    <label>Self-weight action<select aria-label="Self-weight action" value={mode} onChange={event => {
      setMode(event.target.value);
      setLoad("");
      setPipes("");
    }}>
      <option value="">Choose an action…</option>
      {attach && <option value="attach">Add self-weight to an existing case</option>}
      <option value="create">Create a self-weight case</option><option value="refresh">Refresh an existing case</option>
    </select></label>
    {attach && mode==="attach" && <AttachWeight key={"attach-"+props.revision} records={records} project={project}/>}
    {mode === "refresh" && <>
      <label>Existing weight load<select aria-label="Existing weight load" value={load} onChange={event => {
        setLoad(event.target.value);
        setPipes("");
      }}>
        <option value="">Choose a load…</option>{existing.map(row => <option key={row.id}>{row.id}</option>)}
      </select></label>
      <Current row={target}/>
      <p>Weight loads retain their inputs. Change only the inputs to replace. Other actions in the case are unchanged.</p>
    </>}
    {(create || target) && <Commit key={JSON.stringify([mode,load])} label={create ? "Create self-weight case" : "Update self-weight"}
      build={data => selfWeightPlanBatch(data, records.length, create)}>
      <fieldset><legend>Load case and gravity</legend>
        {create ? <>
          <Input name="caseId" label="Self-weight case ID" required/>
          <Input name="label" label="Self-weight case label" required/>
          <Input name="category" label="Case category" required/>
          <Input name="empty" label="Initial loads" options={["Start empty"]} required/>
          <Input name="regions" label="Pressure regions" options={["No pressure regions"]} required/>
          <Input name="load" label="Weight load id" required/>
        </> : <input type="hidden" name="load" value={load}/>}
        <Input name="gravity" label="Gravity value" units={["m/s^2"]} required={create}/>
        <Input name="parts" label="Weight parts" required={create}/>
        <p>Enter comma-separated parts · {parts.join(", ")}</p>
        <fieldset><legend>Pipes to include</legend>
          <label>Self-weight pipes<input aria-label="Self-weight pipes" name="elements" required={create}
            value={pipes} onChange={event => setPipes(event.target.value)}/></label>
          <small>Comma-separated pipe identities · {pipeOptions.map(pipe => pipe.id).join(", ")}</small>
          {selected?.kind === "pipe" && <button type="button" onClick={() => setPipes(selected.id)}>Use selected pipe {selected.id}</button>}
        </fieldset>
      </fieldset>
    </Commit>}
    {props.offered.has("generate_self_weight_operation_plan") && <WeightEvidence key={props.revision} {...props}/>}
  </section>;
}

export default {title:"Self-weight", content:SelfWeightPlanPanel} satisfies Entry;
