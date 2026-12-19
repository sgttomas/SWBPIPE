import registration from "./panel.json" with { type: "json" };
import { useId, useState } from "react";
import type { Panel, PanelProps } from "../../panels.js";
import type { Run } from "../../session.js";
import { LoadReferenceStatesBlock } from "./LoadReferenceStatesBlock.js";
import { MemoryPoolPanel } from "./MemoryPoolPanel.js";
import { SolveProgressPanel, solveJobStateLabel } from "./SolveProgressPanel.js";
import { SolveWithheldNotice } from "./SolveWithheldNotice.js";

function Job({ run, session, snapshot }: Pick<PanelProps, "session" | "snapshot"> & { run: Run }) {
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
  return <article className="solve-job">
    <LoadReferenceStatesBlock run={run} revision={snapshot.view?.revision} />
    <SolveProgressPanel run={run} />
    {report && <>
      <div className="solve-outcome" role="status">
        <span id={label}>Outcome for {run.id}</span>
        <strong aria-labelledby={label}>{solveJobStateLabel(report.state)}</strong>
      </div>
      <SolveWithheldNotice report={report} />
      <MemoryPoolPanel resource={report.resource} />
      {report.result_available && session.offered.has("discard_solve_preview") &&
        <button type="button" aria-label={"Discard preview " + run.id} disabled={busy} onClick={discard}>Discard preview</button>}
      {failure && <p className="issue" role="alert">{failure}</p>}
    </>}
  </article>;
}

export function SolvePanel({ session, snapshot }: PanelProps) {
  if (!snapshot.runs.length) return <p>No solve activity to show.</p>;
  return <>{snapshot.runs.map(run => <Job key={run.id} run={run} session={session} snapshot={snapshot} />)}</>;
}

export default {
  ...registration,
  content: SolvePanel,
  reveal: (before, after) => before.runs !== after.runs && after.runs.length >= before.runs.length,
} satisfies Panel;
