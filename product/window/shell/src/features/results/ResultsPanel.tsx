import { useEffect, useId, useState } from "react";
import type { Panel, PanelProps } from "../../panels.js";
import { fileActions } from "../model-file/modelDocumentSave.js";
import { recordedCount, recordedText } from "../model-file/recordedSolves.js";
import { NativeResultsPanel } from "./NativeResultsPanel.js";
import registration from "./panel.json" with { type: "json" };

// Why: Without this a person who opens a project would take its recorded results for lost.
function NoPreview({session, snapshot}: Pick<PanelProps, "session" | "snapshot">) {
  const label = useId();
  const offered = session.offered.has("read_project_history");
  const revision = snapshot.view?.revision;
  const [found, setFound] = useState<{revision?: number; solves?: number; unsaved?: number; failure?: string}>();
  useEffect(() => {
    if (!offered || revision === undefined) return;
    let generation = 0;
    const read = () => {
      const current = ++generation;
      setFound(undefined);
      session.send("read_project_history", "{}", {model:revision}).then(
        reply => ({revision, ...recordedCount(reply, revision)}),
      ).catch(reason => ({revision, failure:String(reason)})).then(next => {
        if (current === generation) setFound(next);
      });
    };
    read();
    // Why: Saving changes the recorded solves' saved flags without changing the model revision or solve IDs.
    const actions = fileActions(session.snapshot);
    const stop = actions.subscribe(() => {
      const {last, cancelled, problem} = actions.snapshot();
      if (last?.project && last.file.sha256 && !cancelled && !problem) read();
    });
    return () => { ++generation; stop(); };
  }, [session, offered, revision]);
  return <div aria-busy={offered && revision !== undefined && found?.revision !== revision}>
    {!!found?.solves && <div className="results-kept">
      <strong id={label}>Recorded solves</strong>
      <output aria-labelledby={label}>{recordedText(found.solves, found.unsaved)}</output>
    </div>}
    {found?.failure && <p role="alert" className="issue">The recorded solves could not be read. {found.failure}</p>}
    <p>Run Solve to see results for this model.</p>
  </div>;
}

export function ResultsPanel({ session, snapshot, initialSolve, selected: record, onLocateResult }: PanelProps) {
  const [choice, choose] = useState(initialSolve);
  const completed = snapshot.runs.filter(run => run.outcome?.report.result_available);
  // Why: A link from a specific job must never substitute the latest preview.
  const active = completed.find(run => run.id === choice) ?? (initialSolve ? undefined : completed[0]);
  // Why: A menu opening picks the newest job once. Later completions must not change the table being read.
  const available = session.offered.has("prepare_result_table");
  const selected = available ? active?.id : undefined;
  useEffect(() => { if (!initialSolve) choose(selected); }, [initialSolve, selected]);
  if (!available) return <p>Result tables are unavailable.</p>;
  if (!completed.length) {
    if (snapshot.runs.some(run => !run.outcome)) return <p role="status">Waiting for a solve to finish.</p>;
    return <NoPreview session={session} snapshot={snapshot} />;
  }
  return <div className="results-workspace">
    <label className="result-picker">Solve
      <select aria-label="Result solve" value={active?.id ?? ""} autoFocus={!!initialSolve}
        onChange={event => choose(event.currentTarget.value)}>
        {!active && <option value="" disabled>Preview unavailable · Choose another solve</option>}
        {completed.map(run => <option key={run.id} value={run.id}>
          Revision {run.revision} · {run.previewName || run.id}
        </option>)}
      </select>
    </label>
    {active && <NativeResultsPanel key={active.id} session={session} run={active} revision={snapshot.view?.revision}
      record={record} onLocateResult={onLocateResult} />}
  </div>;
}

export default {
  ...registration, content: ResultsPanel,
  solveAction: session => session.offered.has("prepare_result_table") ? "View results" : undefined,
} satisfies Panel;
