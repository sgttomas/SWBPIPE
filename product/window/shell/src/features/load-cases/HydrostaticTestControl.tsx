import {useId, useState} from "react";
import type {TableRow} from "@swbpipe/tables";
import type {EntryProps} from "../entry/types.js";
import {Commit, Input, text} from "../entry/controls.js";
import {caseFindings, testConditionIntent} from "./hydrostaticTest.js";
import {readTestCondition} from "./storedValues.js";
import type {Diagnostic} from "./findingRoles.js";

/** A one-line statement of a case's stored test condition, for the section's summary. */
export function describeTestCondition(stored: unknown): string {
  const read = readTestCondition(stored);
  if (read.state === "absent") return "Test choice not entered";
  if (read.state === "not-form") return "Unrecognised test choice " + read.json;
  return read.value ? "Hydrostatic test case" : "Ordinary case";
}

export function HydrostaticTestControl(props: EntryProps & {loadCase: TableRow}) {
  const {loadCase,project} = props;
  const classification = useId();
  const stored = loadCase.fields.hydrostatic?.entered?.value;
  const read = readTestCondition(stored);
  const pressure = project.fields.pressure_treatment?.entered;
  return <section aria-label="Hydrostatic test options">
    <span id={classification}>Test classification</span>
    <output aria-labelledby={classification}>{describeTestCondition(stored)}</output>
    {!pressure && <p>Choose a pressure treatment before marking a hydrostatic test.</p>}
    {read.state !== "not-form" &&
      <Commit label="Set test condition" build={data=>testConditionIntent(loadCase,text(data,"test")==="Yes")}>
        <Input name="test" label="Hydrostatic test" draft={props.draft?.current?.fields.test}
          onChoice={(name,value)=>props.draft?.choose(loadCase,project,props.revision,name,value)}
          options={pressure ? ["Yes","No"] : ["No"]} required/>
      </Commit>}
    {read.state !== "absent" &&
      <Commit label="Clear test condition" build={()=>testConditionIntent(loadCase,null)}>
        <small>Clear the test choice. Keep the separate test inputs.</small>
      </Commit>}
    {stored === true && props.offered.has("preview_conditions") && <TestCaseNeeds {...props}/>}
  </section>;
}

type Resolution = {diagnostics:Diagnostic[]; refusal?:string; resolved:boolean};

export function TestCaseNeeds({records,loadCase,read,revision}: EntryProps & {loadCase:TableRow}) {
  const [run,setRun] = useState<Resolution>();
  const [busy,setBusy] = useState(false);
  const [error,setError] = useState("");
  async function check() {
    setBusy(true);
    setError("");
    setRun(undefined);
    try {
      const answer = await read("preview_conditions",{}) as {revision:number;resolution:Resolution};
      if (answer.revision !== revision) throw Error("The model changed. Check conditions again.");
      if (answer.resolution.refusal) throw Error(answer.resolution.refusal);
      setRun(answer.resolution);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }
  const all = run?.diagnostics ?? [];
  const {named,unread} = caseFindings(all,loadCase.id,records);
  const shown = new Set([...named,...unread]);
  const line = (finding: Diagnostic,index:number) =>
    <li key={index}><strong>{finding.code}</strong> · {finding.message}</li>;
  return <section aria-label="Condition findings for this case">
    <button type="button" disabled={busy} onClick={check}>Check conditions</button>
    {busy && <p role="status">Checking conditions…</p>}
    {error && <p role="alert">{error}</p>}
    {run && <>
      <p>{run.resolved ? "Conditions resolved." : "Conditions could not be resolved."}</p>
      {named.length > 0 && <ul>{named.map(line)}</ul>}
      {unread.length > 0 && <>
        <p>Findings that mention this ID in an unknown role</p>
        <ul>{unread.map(line)}</ul>
      </>}
      {all.length > shown.size && <details><summary>Other findings</summary>
        <ul>{all.filter(item=>!shown.has(item)).map(line)}</ul></details>}
    </>}
  </section>;
}
