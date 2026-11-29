import { Square, X } from "lucide-react";
import { useEffect, useId, useReducer, useRef } from "react";
import type { SolveJobAuditState, SolveJobEvent } from "../../types";
import { describeResourceRefusal, describeSolveWorkerFailure, formatBytes, resourceRefusalCode } from "../../services/memoryPool";
import { describeSolveRefusalRetry, isResultTooLargeSolveJob, solveRefusalPoint } from "../workspace/solveJobAudit";

/** The words for each job state the solve-job record carries. */
const STATE_LABELS: Record<SolveJobEvent["state"], string> = {
  not_started: "Not started",
  queued: "Queued",
  running: "Running",
  cancelling: "Cancelling",
  cancelled: "Cancelled",
  completed: "Completed",
  failed: "Failed",
  refused: "Refused"
};

const ACTIVE_STATES: ReadonlySet<SolveJobEvent["state"]> = new Set(["queued", "running", "cancelling"]);

export function solveJobStateLabel(state: SolveJobEvent["state"]): string {
  return STATE_LABELS[state];
}

/** What the panel shows: nothing, the current run before its job has reported,
 * or the current run's job record. `earlier` is the record the session held
 * when the run started; none of its events belong to this run. */
type RunView =
  | Readonly<{ kind: "hidden" }>
  | Readonly<{ kind: "starting"; earlier: readonly SolveJobEvent[] }>
  | Readonly<{ kind: "job"; job: SolveJobAuditState; earlier: readonly SolveJobEvent[] }>;

type RunTracker = {
  /** `running` at the previous render. */
  wasRunning: boolean;
  /** The record of the last render while no run was active. */
  idle: SolveJobAuditState;
  /** The record held when the current (or last) run started; null before any run. */
  startedFrom: SolveJobAuditState | null;
  /** The job id of the last record the current (or last) run produced. */
  runJobId: string | null;
  closed: boolean;
};

/**
 * Binds the panel to the current run (Codex review r1 of #1665): the session
 * turns `running` on before the run's first record replaces the previous one,
 * so the record held at the start, and its events, are never shown as this
 * run's. While the run is active the panel shows its records, or "Starting"
 * until the first one; afterwards it keeps the run's last job until the user
 * closes it or the session replaces it with another job's record.
 */
function runView(solveJob: SolveJobAuditState, running: boolean, tracker: RunTracker): RunView {
  if (running && !tracker.wasRunning) {
    tracker.startedFrom = tracker.idle;
    tracker.runJobId = null;
    tracker.closed = false;
  }
  if (tracker.startedFrom !== null && solveJob !== tracker.startedFrom && (running || tracker.wasRunning)) {
    tracker.runJobId = solveJob.job_id;
  }
  if (solveJob.state === "not_started") tracker.runJobId = null;
  if (!running) tracker.idle = solveJob;
  tracker.wasRunning = running;

  const startedFrom = tracker.startedFrom;
  if (startedFrom === null || tracker.closed) return { kind: "hidden" };
  const earlier = startedFrom.events;
  // A run that has not published a record yet shows Starting, whatever the
  // record it started from, including one that names no job (`not_started`,
  // a first run or a run after a model reset; Codex review r2 of #1665).
  if (running && solveJob === startedFrom) return { kind: "starting", earlier };
  if (solveJob.state === "not_started") return { kind: "hidden" };
  if (running) return { kind: "job", job: solveJob, earlier };
  return tracker.runJobId !== null && solveJob.job_id === tracker.runJobId ? { kind: "job", job: solveJob, earlier } : { kind: "hidden" };
}

/**
 * The solve progress panel (DEL-07-07). From
 * the moment a solve starts until the user closes it, the panel shows that
 * run's job record as the session's solve-job audit holds it: the state, the
 * latest event's message (the stage), the run's events in order, the queue
 * reason and worker memory the native host reports, the cancellation status,
 * and the terminal completion, failure or refusal with its existing fields. It
 * shows no percentage, time estimate or elapsed time: the job reports states
 * only (`percentages_synthesized=false`) and its events carry no timestamps.
 * Once the job has ended, the card keeps the state, the stage, the job and the
 * outcome in view (the counts, or the reason it did not complete), folds the
 * events and the progress basis under a closed Details, and offers Close in its
 * header. Escape closes it when it is pressed within the card, or when nothing
 * else in the window took that Escape; focus that was inside the card returns to
 * where it was before it entered the card. The job's identifier has a line of its own and wraps.
 */
export function SolveProgressPanel({
  solveJob,
  running,
  onCancel
}: {
  solveJob: SolveJobAuditState;
  running: boolean;
  onCancel: () => void;
}) {
  const titleId = useId();
  const stateRef = useRef<HTMLParagraphElement>(null);
  const [, rerender] = useReducer((count: number) => count + 1, 0);
  const tracker = useRef<RunTracker>({ wasRunning: false, idle: solveJob, startedFrom: null, runJobId: null, closed: false });
  const view = runView(solveJob, running, tracker.current);
  // Where keyboard focus was before it entered the card, so that closing the card returns it there.
  const focusBefore = useRef<HTMLElement | null>(null);
  const sectionRef = useRef<HTMLElement>(null);
  // An ended card is last in line for Escape: it closes on an Escape that reaches the window with
  // nothing else having taken it (a drawer, a menu, a page, a dialog, a field's own edit).
  const dismissible = view.kind === "job" && !ACTIVE_STATES.has(view.job.state);
  const closeRef = useRef<() => void>(() => {});
  useEffect(() => {
    if (!dismissible) return;
    function onWindowEscape(event: KeyboardEvent) {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      if (document.querySelector('[aria-modal="true"], dialog[open]')) return;
      const target = event.target;
      if (target instanceof HTMLElement && (target.isContentEditable || target.matches("input, textarea, select"))) return;
      event.preventDefault();
      closeRef.current();
    }
    window.addEventListener("keydown", onWindowEscape);
    return () => window.removeEventListener("keydown", onWindowEscape);
  }, [dismissible]);

  if (view.kind === "hidden") return null;

  const job = view.kind === "job" ? view.job : null;
  const events = job ? job.events.filter((event) => !view.earlier.includes(event)) : [];
  const latest = events[events.length - 1] ?? null;
  const state = job?.state ?? null;
  const active = state === null || ACTIVE_STATES.has(state);
  // Before the job reports, Cancel stops the run before its start (the session's handler).
  const canCancel = running && (state === null || state === "queued" || state === "running");
  const refusal = job?.resource.refusal ?? null;
  const refusalPoint = job ? solveRefusalPoint(job) : null;
  const queueReason = job?.resource.queue_reason ?? null;
  const workerFailure = job && state === "failed" ? describeSolveWorkerFailure(job.error_message) : null;
  const completed = state === "completed" ? [...events].reverse().find((event) => event.state === "completed") ?? null : null;
  const resource = job?.resource ?? null;
  const basis = job ?? solveJob;

  function cancel() {
    if (!canCancel) return;
    onCancel();
    // The Cancel control stays where it is (aria-disabled) so keyboard focus is not lost.
    stateRef.current?.focus();
  }

  // Only focus that was inside the card moves as it closes (as the Key results panel does), so it is
  // not lost with the card: to where it was before it entered the card, else to the current stage's
  // rail button, else to the toolbar's Run; never to the page's body.
  function close() {
    const hadFocus = sectionRef.current?.contains(document.activeElement) ?? false;
    const back = focusBefore.current;
    tracker.current.closed = true;
    focusBefore.current = null;
    if (hadFocus) {
      const target = back && back.isConnected
        ? back
        : document.querySelector<HTMLElement>('[data-testid^="rail-stage-"][aria-current="page"]') ??
          document.querySelector<HTMLElement>('[data-testid="toolbar-run"]');
      target?.focus();
    }
    rerender();
  }
  closeRef.current = close;

  // Once the job has ended the card is out of the way: the state, the stage and the outcome
  // (counts, or the reason it did not complete) stay in view, the events and the progress basis
  // fold under Details, and Close sits in the header. While the job runs the card is as before.
  const finished = !active;
  const basisLine = (
    <p className="solve-progress-basis" data-testid="solve-progress-basis">
      {basis.percentages_synthesized || basis.backend_percent_stream_available
        ? `Progress basis: ${basis.progress_basis}.`
        : `The solve job reports its state and events, not a percentage, a time estimate or a start time, so none is shown (progress basis: ${basis.progress_basis}).`}
    </p>
  );
  const eventList = (
    <ol aria-label="Solve job events" className="solve-progress-events" data-testid="solve-progress-events">
      {events.map((event, index) => (
        <li data-event-id={event.event_id} data-state={event.state} key={`${event.event_id}-${index}`}>
          <strong>{solveJobStateLabel(event.state)}</strong> <span>{event.message}</span>
        </li>
      ))}
    </ol>
  );

  return (
    <section
      aria-labelledby={titleId}
      className={`solve-progress-panel ${state ?? "starting"}${finished ? " finished" : ""}`}
      data-state={state ?? "starting"}
      data-testid="solve-progress-panel"
      ref={sectionRef}
      onFocus={(event) => {
        const from = event.relatedTarget;
        if (from instanceof HTMLElement && !event.currentTarget.contains(from)) focusBefore.current = from;
      }}
      // Escape within an ended card closes it, and goes no further.
      onKeyDown={(event) => {
        if (!finished || event.key !== "Escape" || event.defaultPrevented) return;
        event.preventDefault();
        event.stopPropagation();
        close();
      }}
      role="region"
    >
      <header className="solve-progress-header">
        <h2 id={titleId}>Solve progress</h2>
        {finished ? (
          <button
            aria-keyshortcuts="Escape"
            className="secondary-action solve-progress-close"
            data-testid="solve-progress-close"
            onClick={close}
            title="Close (⎋)"
            type="button"
          >
            <X size={14} aria-hidden="true" />
            Close
          </button>
        ) : null}
      </header>
      {job ? <code className="solve-progress-job" data-testid="solve-progress-job">{job.job_id}</code> : null}
      <div className="solve-progress-body">
        <p
          aria-live="polite"
          className="solve-progress-state"
          data-testid="solve-progress-state"
          ref={stateRef}
          role="status"
          tabIndex={-1}
        >
          <strong>{state ? solveJobStateLabel(state) : "Starting"}</strong>
          {latest ? <span data-testid="solve-progress-stage">{latest.message}</span> : null}
          {state === null ? <span data-testid="solve-progress-stage">The solve was requested; its job has not reported a state yet.</span> : null}
        </p>
        {finished ? null : basisLine}
        {queueReason && (state === "queued" || state === "cancelling") ? (
          <p className="memory-pool-message info" data-testid="solve-progress-queue-reason">
            Waiting in the queue: {describeResourceRefusal(queueReason)} Code: <code>{resourceRefusalCode(queueReason)}</code>
          </p>
        ) : null}
        {active && resource?.route_pricing === "ordinary_worker_capped" ? (
          <p className="solve-progress-line" data-testid="solve-progress-worker">
            Worker memory: grant {resource.worker_grant_bytes === null ? "not yet held" : formatBytes(resource.worker_grant_bytes)}; peak grant{" "}
            {resource.worker_peak_grant_bytes === null ? "none" : formatBytes(resource.worker_peak_grant_bytes)}; peak footprint{" "}
            {resource.worker_peak_footprint_bytes === null ? "not measured" : formatBytes(resource.worker_peak_footprint_bytes)}; budget{" "}
            {formatBytes(resource.invocation_budget_bytes)}
          </p>
        ) : null}
        {job?.cancellation_requested ? (
          <p className="solve-progress-line" data-testid="solve-progress-cancellation">
            Cancellation requested: <code>{job.cancellation_status}</code>
          </p>
        ) : null}
        {completed ? (
          <p className="memory-pool-message info" data-testid="solve-progress-completed">
            {completed.result_row_count} result {completed.result_row_count === 1 ? "row" : "rows"}; {completed.diagnostic_count}{" "}
            {completed.diagnostic_count === 1 ? "diagnostic" : "diagnostics"}.
          </p>
        ) : null}
        {state === "refused" && refusal ? (
          <div className="memory-pool-message warning" data-testid="solve-progress-refusal">
            <p>Refused by the native memory pool: {describeResourceRefusal(refusal)} No result was published.</p>
            {refusalPoint ? <p data-testid="solve-progress-retry">{describeSolveRefusalRetry(refusal, refusalPoint)}</p> : null}
            <p>
              Refusal code: <code data-testid="solve-progress-refusal-code">{resourceRefusalCode(refusal)}</code>
            </p>
          </div>
        ) : null}
        {job && isResultTooLargeSolveJob(job) ? (
          <p className="memory-pool-message warning" data-testid="solve-progress-result-too-large">{job.error_message}</p>
        ) : null}
        {state === "failed" ? (
          <p className="memory-pool-message error" data-testid="solve-progress-failure">
            {workerFailure ?? job?.error_message ?? "The solve failed."}
          </p>
        ) : null}
        {finished ? (
          <details className="solve-progress-details" data-testid="solve-progress-details">
            <summary>Details: {events.length} {events.length === 1 ? "event" : "events"} of this solve</summary>
            {basisLine}
            {eventList}
          </details>
        ) : (
          eventList
        )}
      </div>
      {active ? (
        <div className="solve-progress-actions">
          <button
            aria-disabled={!canCancel}
            className="secondary-action"
            data-testid="solve-progress-cancel"
            onClick={cancel}
            title={canCancel ? undefined : "Cancellation was requested; the panel waits for the job's final state."}
            type="button"
          >
            <Square size={14} aria-hidden="true" />
            {state === "cancelling" ? "Cancelling" : "Cancel solve"}
          </button>
        </div>
      ) : null}
    </section>
  );
}
