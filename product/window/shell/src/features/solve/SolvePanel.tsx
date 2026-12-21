import registration from "./panel.json" with { type: "json" };
import { useId, useState } from "react";
import type { Panel, PanelProps } from "../../panels.js";
import type { Run } from "../../session.js";
import { LoadReferenceStatesBlock } from "./LoadReferenceStatesBlock.js";
import { MemoryPoolPanel } from "./MemoryPoolPanel.js";
import { SolveProgressPanel, solveJobStateLabel } from "./SolveProgressPanel.js";
import { SolveWithheldNotice } from "./SolveWithheldNotice.js";

// Why: After discarding an older preview, reveal the new job once without moving the reader on every update.
function revealNewJob(card: HTMLElement | null) {
  if (card) card.parentElement!.scrollTop = 0;
}

function Job({ run, session, snapshot, solveActions }: Pick<PanelProps, "session" | "snapshot" | "solveActions"> & { run: Run }) {
  const label = useId();
  const [failure, setFailure] = useState("");
  const [busy, setBusy] = useState(false);
  const report = run.outcome?.report;
  const discard = async () => {
    setBusy(true);
    try {
      await session.send("discard_solve_preview", JSON.stringify({ solve: run.id, revision: run.revision }));
    } catch (error) {
      setFailure(String(error));
      setBusy(false);
    }
  };
  return <article className="solve-job" ref={revealNewJob}>
    <LoadReferenceStatesBlock run={run} revision={snapshot.view?.revision} />
    <SolveProgressPanel run={run} />
    {report && <>
      <div className="solve-outcome" role="status">
        <span id={label}>Outcome for {run.id}</span>
        <strong aria-labelledby={label}>{solveJobStateLabel(report.state)}</strong>
      </div>
      <SolveWithheldNotice report={report} />
      <MemoryPoolPanel resource={report.resource} />
      {report.result_available && <div className="solve-actions">
        {solveActions?.map(action => <button type="button" className="primary" key={action.id}
          aria-label={action.label + " for revision " + run.revision} aria-describedby={label}
          disabled={busy} onClick={() => action.open(run.id)}>{action.label}</button>)}
        {session.offered.has("discard_solve_preview") &&
          <button type="button" aria-label={"Discard preview " + run.id} disabled={busy} onClick={discard}>Discard preview</button>}
      </div>}
      {failure && <p className="issue" role="alert">{failure}</p>}
    </>}
  </article>;
}

export function SolvePanel({ session, snapshot, solveActions }: PanelProps) {
  if (!snapshot.runs.length) return <p>No solve activity to show.</p>;
  return <>{snapshot.runs.map(run => <Job key={run.id} run={run} session={session} snapshot={snapshot}
    solveActions={solveActions} />)}</>;
}

export default {
  ...registration,
  content: SolvePanel,
  reveal: (before, after) => before.runs !== after.runs && after.runs.length >= before.runs.length,
} satisfies Panel;
