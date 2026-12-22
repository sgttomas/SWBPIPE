import { useEffect, useState } from "react";
import type { Panel, PanelProps } from "../../panels.js";
import { NativeResultsPanel } from "./NativeResultsPanel.js";
import registration from "./panel.json" with { type: "json" };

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
    return <p>Run Solve to see results for this model.</p>;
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
