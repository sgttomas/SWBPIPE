// Why: An unanswered control must leave the stored case setting and its origin alone.
import {RecordOptions, identityLabel, listIdentityLabel, recordLabel} from "../entry/recordOptions.js";
import {useEffect, useState} from "react";
import {shown} from "@swbpipe/tables";
import type {EntryProps} from "../entry/types.js";
import {Commit, Current, Input} from "../entry/controls.js";
import {choices, conditionKeys, conditionUseIntent, marks} from "./conditionSetIntents.js";
import {EngineFeedback, type OperationOutcomeDiagnostic} from "./engineCheckedQueue.js";

export function ConditionUseControl(props: EntryProps) {
  const {records} = props;
  const [caseId, setCaseId] = useState(props.draft?.current?.id ?? "");
  const loadCase = records.find(row => row.kind === "case" && row.id === caseId);
  const keys = conditionKeys(records);
  function choice(name:string) {
    return {name, draft:props.draft?.current?.fields[name],
      onChoice:(field:string,value:string)=>{
        if (loadCase) props.draft?.choose(loadCase,props.project,props.revision,field,value);
      }};
  }
  return (
    <section className="load-condition-use" aria-label="Conditions" data-testid="load-condition-use">
      <h3>Conditions for a case</h3>
      <label>Condition case
        <select aria-label="Condition case" value={caseId} onChange={event => {props.draft?.clear();setCaseId(event.target.value);}}>
          <RecordOptions ids={records.filter(row => row.kind === "case").map(row => row.id)} prompt="Choose a case…"/>
        </select>
      </label>
      {loadCase && <div key={caseId}>
        <Current recordPrompt="Choose a case…" row={loadCase} fields={[...choices,...marks]} referenceFields={choices}/>
        <Commit label="Apply condition use" build={data => conditionUseIntent(caseId, data)}>
          <p>Leave a choice blank to keep its current value.</p>
          <Input label="Temperature condition key" {...choice("temperature_condition")} options={keys} recordIds/>
          <Input label="Pressure condition key" {...choice("pressure_condition")} options={keys} recordIds/>
          <Input label="Contents condition key" {...choice("contents_condition")} options={keys} recordIds/>
          {keys.length === 0 ? <p className="muted" data-testid="load-condition-use-no-keys">No condition set states a condition key yet.</p> : null}
          <Input label="Added weight from condition sets" {...choice("use_added_weight")} options={["Yes","No"]}/>
          <Input label="Wind exposure from condition sets" {...choice("use_wind_exposure")} options={["Yes","No"]}/>
        </Commit>
        {[...choices,...marks].some(field => loadCase.fields[field]?.entered) &&
          <Commit label="Clear condition use" build={() => conditionUseIntent(caseId, null)} />}
        {props.offered.has("preview_conditions") && <ConditionResolutionPreview {...props} caseId={caseId}/>}
      </div>}
    </section>
  );
}

type OperatingConditionPreview = {
  resolved: boolean;
  refusal?: string;
  diagnostics: OperationOutcomeDiagnostic[];
  cases: {
    case_id: string;
    generated_primitive_loads: {
      id: string; target: string | {pipe: string}; category: string;
      magnitude: {value: number; unit: string}; dimension: string; direction?: string;
    }[];
    wind_exposed_pipe_refs: string[] | null;
  }[];
};
type PreviewState = {revision: number; preview?: OperatingConditionPreview; error?: string};

/** The engine's preview of the stored document, for the model as it stands. */
export function useConditionPreview({revision, read}: EntryProps) {
  const [state, setState] = useState<PreviewState>();
  useEffect(() => {
    let active = true;
    read("preview_conditions", {}).then(reply => {
      const answer = reply as {revision: number; resolution: OperatingConditionPreview};
      if (answer.revision !== revision) throw Error("The model changed during preview.");
      if (active) setState({revision, preview: answer.resolution});
    }).catch((error: unknown) => {
      if (active) setState({revision, error: error instanceof Error ? error.message : String(error)});
    });
    return () => { active = false; };
  }, [revision, read]);
  return state?.revision === revision ? state : undefined;
}

/** The engine's resolution of the stored document for one case. */
export function ConditionResolutionPreview(props: EntryProps & {caseId: string}) {
  const {caseId} = props;
  const current = useConditionPreview(props);
  const preview = current?.preview;
  const resolvedCase = preview?.cases.find(item => item.case_id === caseId);
  return (
    <section aria-label="Engine resolution preview" data-testid="condition-resolution-preview">
      <h4>Engine resolution (stored model)</h4>
      {!current ? <p role="status">Resolving through the engine…</p> : null}
      {current?.error ? <p role="alert" data-testid="condition-resolution-preview-error">The engine's preview could not be obtained: {current.error}</p> : null}
      {preview?.refusal ? <p role="alert" data-testid="condition-resolution-preview-refusal">The engine could not read this document: {preview.refusal}</p> : null}
      {preview && !preview.refusal ? (
        <>
          <p data-testid="condition-resolution-preview-status">{preview.resolved ? "Resolved by the engine." : "Not resolved by the engine."}</p>
          {resolvedCase ? (
            <>
              <table data-testid="condition-resolution-preview-records">
                <caption>Generated loads for {recordLabel(caseId,"Choose a case…")}</caption>
                <thead><tr><th scope="col">Pipe</th><th scope="col">Category</th><th scope="col">Magnitude</th><th scope="col">Direction</th><th scope="col">Dimension</th></tr></thead>
                <tbody>
                  {(resolvedCase.generated_primitive_loads ?? []).length === 0 ? <tr><td colSpan={5}>No generated loads.</td></tr> : null}
                  {(resolvedCase.generated_primitive_loads ?? []).map(record => (
                    <tr key={record.id} data-testid={`condition-resolution-preview-record-${record.id}`}>
                      <td>{identityLabel(typeof record.target === "string" ? record.target : record.target.pipe)}</td>
                      <td>{record.category}</td>
                      <td>{shown(record.magnitude)}</td>
                      <td>{record.direction ?? "—"}</td>
                      <td>{record.dimension}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <p data-testid="condition-resolution-preview-wind">
                {resolvedCase.wind_exposed_pipe_refs === null
                  ? "Wind exposure is not taken from the sets in this case."
                  : `Wind-exposed pipes from the sets: ${resolvedCase.wind_exposed_pipe_refs.map(id => listIdentityLabel(id,"none")).join(", ") || "none"}.`}
              </p>
            </>
          ) : <p>No generated records returned for {recordLabel(caseId,"Choose a case…")}.</p>}
          <EngineFeedback testId="condition-resolution-preview" error="" notice="" diagnostics={preview.diagnostics}/>
        </>
      ) : null}
    </section>
  );
}
