import { useState } from "react";
import type { DirectCommand, Panel, PanelProps } from "../../panels.js";
import { firstView, type Source, type View } from "../result-export/csvTable.js";
import { sameSource } from "../result-export/csvProvenance.js";
import { useModelStateHistory, type ModelState, type Run } from "./useModelStateHistory.js";
import { RecordedWarnings } from "./RecordedWarnings.js";
import { RecordedResults } from "./RecordedResults.js";
import { sourceLabel, validSource, type Source as PackSource } from "./sourcePage.js";
import { RecordedSources } from "./RecordedSources.js";
import { Reading } from "./Reading.js";
import registration from "./panel.json" with { type: "json" };

function Labels({label}: Pick<ModelState, "label">) {
  const tags = label.tags.filter(tag => tag.trim());
  return <>
    {!!tags.length && <ul className="history-tags">{tags.map((tag,i) => <li key={i}>{tag}</li>)}</ul>}
    {label.notes.trim() && <p className="history-notes">{label.notes}</p>}
  </>;
}

function Cases({run}: {run:Run}) {
  return <ul className="history-cases">{run.cases.map(({basis,id,result}) =>
    <li key={JSON.stringify([basis,id])}>{basis === "load_case" ? "Case" : "Combination"} {id} · {
      result.end === "solved" ? "Solved" : result.end === "solved_with_warning"
        ? "Solved with warning · " + result.warnings.join(", ")
        : "Not solved · " + result.reason + (result.places.length ? " (" + result.places.join(", ") + ")" : "")}
    </li>)}</ul>;
}

function RunRow({run, number, inspect}: {run:Run; number:string; inspect:() => void}) {
  return <li>
    <Reading label={"Solve " + number} text={(run.solver === "person" ? "Person" : "Assistant") +
      " · Revision " + run.revision + " · " + (run.saved ? "Saved" : "Not saved")}/>
    {run.label.name.trim() && <strong>{run.label.name}</strong>}
    <Labels label={run.label}/>
    <small>{run.recorded} · {run.rows} {run.rows === 1 ? "row" : "rows"}</small>
    <code className="history-id">{run.solve}</code>
    <button type="button" onClick={inspect}>Inspect solve {number}</button>
  </li>;
}

function StateRow({state, index, current, inspect, session, revision}: {
  session:PanelProps["session"]; revision:number;
  state:ModelState; index:number; current:boolean; inspect:(run:Run) => void;
}) {
  const title = "State " + (index + 1);
  return <li>
    <Reading label={title} text={state.label.name.trim() || "Unnamed state"}/>
    <Labels label={state.label}/>
    <Reading label={title + " model"} text={current ? "Matches open model" : "Different from open model"}/>
    <Reading label={title + " history"} text={state.saves.length + (state.saves.length === 1 ? " save" : " saves")
      + " · " + state.solves.length + (state.solves.length === 1 ? " solve" : " solves")}/>
    {!state.saved && <strong>Not saved</strong>}
    <code className="history-id">{state.state}</code>
    <details><summary>Recorded {state.recorded}</summary>
      {state.saves.length ? <ol>{state.saves.map((time,i) => <li key={i}>{time}</li>)}</ol>
        : <p>No project save with this model open.</p>}
    </details>
    <RecordedSources session={session} revision={revision} state={state.state} number={index+1}/>
    {!!state.solves.length && <ul className="model-history-runs" aria-label={"Recorded solves of " + title}>
      {state.solves.map((run,i) => <RunRow key={run.solve} run={run} number={(index+1) + "." + (i+1)}
        inspect={() => inspect(run)}/>)}
    </ul>}
  </li>;
}

export function HistoryPanel(props: PanelProps) {
  return <History key={props.session.windowKey + "/" + (props.snapshot.openedAt ?? 0)} {...props}/>;
}

function History(props:PanelProps) {
  const {session, snapshot} = props;
  const {states, error, refresh} = useModelStateHistory(props);
  const [selected, select] = useState<Source>();
  const [view, setView] = useState(firstView);
  const [ordinal, mark] = useState<number>();
  function choose(run?: Run) {
    select(run && {solve:run.solve, state:run.state, revision:run.revision});
    setView(firstView());
    mark(undefined);
  }
  function change(next:View) {
    if (view.offset !== next.offset || view.filter !== next.filter) mark(undefined);
    setView(next);
  }
  const index = states?.findIndex(item => item.state === selected?.state) ?? -1;
  const state = states?.[index];
  const run = selected && state?.solves.find(item => sameSource(item, selected));
  if (error) return <div><p role="alert" className="issue">Cannot read project history. {error}</p>
    <button type="button" onClick={refresh}>Try again</button></div>;
  if (!states || !snapshot.view) return <p aria-busy="true">Reading project history…</p>;
  const {revision, state:open} = snapshot.view;
  const available = session.offered.has("read_project_page");
  return <div className="model-history-panel">
    {selected ? <>
      <button type="button" onClick={() => choose()}>Back to history</button>
      {state && run ? <>
        <Reading label="Recorded result" text={"State " + (index+1) + " · Revision " + run.revision}/>
        <Reading label="Solved state name" text={state.label.name.trim() || "Unnamed state"}/>
        <Reading label="Model comparison" text={state.state === open ? "Matches open model" : "Different from open model"}/>
        <small>Historical reading · Open revision {revision} stays unchanged</small>
        <code className="history-id">{state.state}</code>
        <Reading label="Recorded solve" text={run.label.name.trim() || "Unnamed solve"}/>
        <code className="history-id">{run.solve}</code>
        <small>{run.recorded} · {run.mode} · SWBPIPE {run.build}</small>
        <Cases run={run}/>
        <RecordedSources session={session} revision={revision} state={state.state} run={run}/>
        <RecordedWarnings session={session} revision={revision} run={run}/>
        {!run.rows ? <p>No result rows recorded.</p> : available ?
          <RecordedResults session={session} revision={revision} run={run} view={view} change={change}
            ordinal={ordinal} mark={mark}/> : <p role="alert">Recorded result pages are unavailable.</p>}
      </> : <p role="alert">This solve is no longer in the open project.</p>}
    </> : <>
      <Reading label="Project history" text={states.length + (states.length === 1 ? " model state" : " model states")}/>
      {!states.length ? <p>No states recorded. Save the project or complete a solve to start its history.</p>
        : <ol className="model-history-list">{states.map((item,i) =>
          <StateRow key={item.state} state={item} index={i} current={item.state === open} inspect={choose}
            session={session} revision={revision}/>)}</ol>}
    </>}
  </div>;
}

// Why: The menu has no selected history row, so it can identify only the personally chosen file.
const inspect:DirectCommand = read => {
  const {view,openedAt}=read();
  return {
    complete(reply) {
      if (reply===null) return {message:"Rule pack inspection cancelled."};
      const source=reply as PackSource;
      if (!validSource(source) || source.source!=="saved") throw Error("Cannot verify the chosen rule pack.");
      return {
        message:"Read rule pack.",
        update:current=>current.openedAt===openedAt && current.view?.revision===view?.revision
          ? {note:[sourceLabel(source.file),sourceLabel(source.name),
            source.version==="" ? "Unlabelled" : "Version "+sourceLabel(source.version),
            "SHA-256 "+source.content_sha256].join(" · ")} : {},
      };
    },
    fail() {},
  };
};

export default {
  ...registration,
  content:HistoryPanel,
  directCommands:new Map([["inspect_rule_source",inspect]]),
} satisfies Panel;
