import type { Run } from "../../session.js";

const STATE_LABELS: Record<string, string> = {
  not_started: "Not started",
  queued: "Queued",
  running: "Running",
  cancelling: "Cancelling",
  cancelled: "Cancelled",
  completed: "Completed",
  failed: "Failed",
  refused: "Refused"
};

export function solveJobStateLabel(state: string): string {
  return Object.hasOwn(STATE_LABELS, state) ? STATE_LABELS[state] : state;
}

export function SolveProgressPanel({ run }: { run: Run }) {
  return <ol className="progress-list" aria-label="Progress">
    {run.progress.map((state, index) => (
      <li key={index}><span>{solveJobStateLabel(state)}</span></li>
    ))}
  </ol>;
}
