import {useId, useRef, useState} from "react";
import type {Entry, EntryProps, Change} from "../entry/types.js";
import {Commit, Current, Input, numeric, quantity, text} from "../entry/controls.js";
import {orderedElements} from "../model-data/modelDataIntents.js";
import {EngineFeedback, type OperationOutcomeDiagnostic} from "../condition-sets/engineCheckedQueue.js";
import {SelfWeightTargets, StoredWeightTargets, targetLabel, weightIdentity, weightTargets} from "./SelfWeightTargets.js";

type Plan = {
  source_model_hash: string;
  source_evidence: {pipe_id?:string;generated_payload?:{target?:{pipe?:string}}}[];
  warnings?: OperationOutcomeDiagnostic[];
  changes: {change_kind: string; target_ref: string; field_label: string}[];
};
type Outcome = {status: string; plan?: Plan; diagnostics: OperationOutcomeDiagnostic[]};

const parts = ["pipe","contents","insulation","lining","coating","components"];

function weightInputs(data: FormData, create: boolean) {
  const values: Record<string, unknown> = {};
  const elements=weightTargets(data,create);
  if (elements) values.elements=elements;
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
  const target = weightIdentity(data.get("load"),"Enter a weight load identity.");
  const values = weightInputs(data, create);
  if (!create) return [{operation:"update_load", arguments:{target, record:"weight_load", values}}];
  const caseId = weightIdentity(data.get("caseId"),"Enter a case identity.");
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

function WeightEvidence({read, project, revision, pipes}: Pick<EntryProps,"read"|"project"|"revision"> & {pipes:string[]}) {
  const prefix=useId();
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
        case_id: weightIdentity(data.get("caseId"),"Enter a case identity."), label: text(data,"label"), pipe_refs: weightTargets(data,true),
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
    <summary role="button">Inspect native pipe weight evidence</summary>
    <p>This separate read-only plan uses the native planner’s pipe mass inputs.
      It does not apply a load or choose the weight parts for your case.</p>
    <form onChange={reset} onSubmit={event => { event.preventDefault(); void generate(event.currentTarget); }}>
      <fieldset disabled={pending}>
        <legend>Plan inputs</legend>
        <Input name="caseId" label="Plan case ID" required/>
        <Input name="label" label="Plan case label" required/>
        <SelfWeightTargets pipes={pipes} mode="plan" resetPlan={reset}/>
        <Input name="gravity" label="Plan gravity" units={["m/s^2"]} required/>
        <Input name="provenance" label="Self-weight provenance" required/>
        <button type="submit">Generate self-weight plan</button>
      </fieldset>
    </form>
    {error && <p role="alert">{error}</p>}
    {review && <div>
      <p>{review.changes.length} proposed changes for {review.source_evidence.length} generated loads at revision {revision}.</p>
      <span id={prefix}>{review.source_evidence.every(item=>item.pipe_id && item.generated_payload?.target?.pipe)
        ? "Proposed pipe count" : "Proposed load count"}</span>{" "}<output aria-labelledby={prefix}>{review.source_evidence.length}</output>
      {review.source_evidence.map((item,i)=><div key={i}>
        <span id={prefix+"-source-"+i}>Evidence pipe {i+1}</span>{" "}
        <output aria-labelledby={prefix+"-source-"+i}>{item.pipe_id ? targetLabel(item.pipe_id) : "Not supplied"}</output>{" "}
        <span id={prefix+"-target-"+i}>Proposed pipe {i+1}</span>{" "}
        <output aria-labelledby={prefix+"-target-"+i}>{item.generated_payload?.target?.pipe ?
          targetLabel(item.generated_payload.target.pipe) : "Not supplied"}</output>
      </div>)}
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
  const create = mode === "create";
  const pipeOptions = records.filter(row => row.kind === "pipe");
  const summary = useId();
  const existing = records.filter(row => row.kind === "weight_load");
  const target = existing.find(row => row.id === load);
  return <section id="self-weight-plan" tabIndex={-1} aria-label="Self-weight planning">
    <h3>Plan self-weight loads</h3>
    <div id={summary}>Weight load count</div>
    <output aria-labelledby={summary}>{existing.length}</output>
    {existing.length ? existing.map((row,index) => <div key={row.id}>
      <span id={summary+index}>{existing.length === 1 ? "Weight loads" : "Weight load " + (index+1)}</span>{" "}
      <output aria-labelledby={summary+index}>{targetLabel(row.id)}</output>
    </div>) : <div>
      <span id={summary+"-empty"}>Weight loads</span>{" "}<output aria-labelledby={summary+"-empty"}>None</output>
    </div>}
    <Current row={project} fields={["up"]}/>
    <p>Enter positive gravity. It acts opposite project up. Load gravity is separate from the conversion used for a mass per length.</p>
    <label>Self-weight action<select aria-label="Self-weight action" value={mode} onChange={event => {
      setMode(event.target.value);
      setLoad("");
    }}>
      <option value="">Choose an action…</option>
      <option value="create">Create a self-weight case</option><option value="refresh">Refresh an existing case</option>
    </select></label>
    {mode === "refresh" && <>
      <label>Existing weight load<select aria-label="Existing weight load" value={load} onChange={event => {
        setLoad(event.target.value);
      }}>
        <option value="">Choose a load…</option>{existing.map(row => <option key={row.id} value={row.id}>{targetLabel(row.id)}</option>)}
      </select></label>
      {target && <Current row={{...target,id:targetLabel(target.id)}}
        fields={Object.keys(target.fields).filter(key=>key!=="elements")}/>}
      {target && <StoredWeightTargets row={target}/>}
      <p>Weight loads retain their inputs. Change only the inputs to replace. Other actions in the case are unchanged.</p>
    </>}
    {(create || target) && <Commit key={JSON.stringify([mode,load])} label={create ? "Create self-weight case" : "Update self-weight"}
      build={data => {
        if (target) data.set("load",target.id);
        return selfWeightPlanBatch(data, records.length, create);
      }}>
      <fieldset><legend>Load case and gravity</legend>
        {create && <>
          <Input name="caseId" label="Self-weight case ID" required/>
          <Input name="label" label="Self-weight case label" required/>
          <Input name="category" label="Case category" required/>
          <Input name="empty" label="Initial loads" options={["Start empty"]} required/>
          <Input name="regions" label="Pressure regions" options={["No pressure regions"]} required/>
          <Input name="load" label="Weight load id" required/>
        </>}
        <Input name="gravity" label="Gravity value" units={["m/s^2"]} required={create}/>
        <Input name="parts" label="Weight parts" required={create}/>
        <p>Enter comma-separated parts · {parts.join(", ")}</p>
        <SelfWeightTargets key={props.revision} records={records} selected={selected} mode={create ? "create" : "refresh"}/>
      </fieldset>
    </Commit>}
    {props.offered.has("generate_self_weight_operation_plan") &&
      <WeightEvidence key={props.revision} {...props} pipes={pipeOptions.map(pipe=>pipe.id)}/>}
  </section>;
}

export default {title:"Self-weight", content:SelfWeightPlanPanel} satisfies Entry;
