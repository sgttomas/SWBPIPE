// DEL-05-01 REQ-014, owned for the desktop by DEL-07-03: the "Hydrostatic test" section of the
// Loads stage's case editor. A person marks the case as a hydrostatic test and chooses which
// supports are held during the test; the change is checked by the operation engine on the press,
// queued, and applied with Review/Apply (Undo restores the document before it), as every other case
// edit. Nothing is chosen on the person's behalf: an unmarked case stays unmarked and no held choice
// is preselected. Under the form, the model checks' findings that name this case are listed, each with
// the engine's code and its own message, as the checks return them.
import { useEffect, useState } from "react";
import type { Diagnostic, PreviewModel, TestCondition } from "../../types";
import { disabledBy, stableJson, useReseed } from "../model-data/modelDataIntents";
import { isPressureFree } from "../condition-sets/conditionSetIntents";
import { EngineFeedback, QueueButton, useEngineCheckedQueue, type EngineCheckedQueueProps } from "../condition-sets/engineCheckedQueue";
import { useOptionalModelChecks } from "../workspace/WorkspaceSessionContext";
import { HELD_SUPPORTS_EXPLANATION, HELD_SUPPORTS_TEXT, caseFindings, testConditionIntent, type HeldSupportsChoice } from "./hydrostaticTest";
import { readTestCondition } from "./storedValues";

type LoadCase = PreviewModel["load_cases"][number];

export const PRESSURE_FREE_TEST = {
  code: "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE",
  text: "A hydrostatic test case is solved only on a document set up for internal pressure. This document is not, so a case cannot be marked as a test on it."
} as const;

const HELD_CHOICES: readonly HeldSupportsChoice[] = ["springs_and_constant_effort", "none"];

type Draft = { test: boolean; held: HeldSupportsChoice | "" };
const draftOf = (stored: TestCondition | undefined): Draft => ({ test: stored !== undefined, held: stored?.held_supports ?? "" });

/** A one-line statement of a case's stored test condition, for the section's summary. */
export function describeTestCondition(stored: unknown): string {
  const read = readTestCondition(stored);
  if (read.state === "absent") return "not a test case";
  if (read.state === "not-form") return `test condition stored as ${read.json}, which this form does not read`;
  return `hydrostatic test case; ${HELD_SUPPORTS_TEXT[read.value.held_supports].toLowerCase()}`;
}

/** Whether another queued change already sets or clears this case's test condition. */
const alreadyQueued = (props: EngineCheckedQueueProps, caseId: string) =>
  (props.queuedIntents ?? []).some((intent) => intent.target.object_type === "Load" && intent.target.ref === caseId && intent.change.field_path === "test_condition");

export function HydrostaticTestControl(props: EngineCheckedQueueProps & { loadCase: LoadCase | null }) {
  const { model, loadCase } = props;
  const read = readTestCondition(loadCase?.test_condition);
  const stored = read.state === "form" ? read.value : undefined;
  const [draft, setDraft] = useState<Draft>(() => draftOf(stored));
  const queue = useEngineCheckedQueue(props);
  const pressureFree = isPressureFree(model);
  // The draft belongs to one case, one stored record and one mode of the control (the mark offered or not);
  // the Loads page is formed again for each document (LoadCaseManagerPanel), so no draft crosses a document.
  useReseed([loadCase?.id ?? "", loadCase?.test_condition ?? null, pressureFree, read.state], () => setDraft(draftOf(stored)));
  // An engine outcome is shown only while the model it judged is the stored model: any change to
  // the model (an apply, an undo, a redo) or another case drops it.
  const caseId = loadCase?.id ?? "";
  useEffect(() => { queue.reset(); }, [model, caseId]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!loadCase) return null;
  const label = loadCase.label || loadCase.id;
  const queued = alreadyQueued(props, loadCase.id);
  const queuedReason: [boolean, string] = [queued, "A change to this case's test condition is already queued; review or remove it in Review changes first."];
  const clearButton = (
    <QueueButton testId="load-hydrostatic-test-queue" state={disabledBy(queue.busy, queuedReason)}
      onClick={() => void queue.submit((canonicalize) => testConditionIntent(canonicalize, loadCase, null))}>
      Check and queue clearing the test
    </QueueButton>
  );
  // What the form reads decides what it offers: a stored value it does not read, or a stored test on a
  // document where the mark is not offered, can only be cleared.
  const readOnly = read.state === "not-form" || (pressureFree && read.state === "form");
  const next: TestCondition | null = draft.test && draft.held ? { kind: "hydrostatic", held_supports: draft.held } : null;
  const clearing = !draft.test && stored !== undefined;
  const unchanged = draft.test ? stored !== undefined && next !== null && stableJson(next) === stableJson(stored) : stored === undefined;
  return (
    <section className="load-hydrostatic-test" aria-label="Hydrostatic test" data-testid="load-hydrostatic-test">
      <p data-testid="load-hydrostatic-test-current">
        {read.state === "absent"
          ? <>{label} is not marked as a hydrostatic test case.</>
          : read.state === "not-form"
            ? <>{label} stores a test condition, {read.json}, which this form does not read.</>
            : <>{label} is a <strong>hydrostatic test case</strong>. Supports held during the test: {HELD_SUPPORTS_TEXT[read.value.held_supports]}.</>}
      </p>
      {pressureFree && read.state === "absent" ? (
        <>
          <p role="note" data-testid="load-hydrostatic-test-pressure-free">{PRESSURE_FREE_TEST.text}</p>
          <details data-testid="load-hydrostatic-test-pressure-free-details"><summary>Details</summary><p>{PRESSURE_FREE_TEST.code}: the operation engine refuses a test condition on a document without a pressure contract.</p></details>
        </>
      ) : readOnly ? (
        <>
          {pressureFree ? <p role="note" data-testid="load-hydrostatic-test-pressure-free">{PRESSURE_FREE_TEST.text} Clearing removes the test mark only.</p> : null}
          {clearButton}
        </>
      ) : (
        <>
          <label className="load-hydrostatic-test-mark">
            <input type="checkbox" data-testid="load-hydrostatic-test-mark" checked={draft.test}
              onChange={(event) => setDraft({ test: event.target.checked, held: event.target.checked ? draft.held : "" })} />
            Hydrostatic test case
          </label>
          <fieldset data-testid="load-hydrostatic-test-held" disabled={!draft.test}>
            <legend>Supports held during the test</legend>
            {HELD_CHOICES.map((choice) => (
              <label key={choice} className="load-hydrostatic-test-choice">
                <input type="radio" name={`load-hydrostatic-test-held-${loadCase.id}`} value={choice} data-testid={`load-hydrostatic-test-held-${choice}`}
                  checked={draft.held === choice} onChange={() => setDraft({ ...draft, held: choice })} />
                <span>{HELD_SUPPORTS_TEXT[choice]}</span>
                <small className="muted">{HELD_SUPPORTS_EXPLANATION[choice]}</small>
              </label>
            ))}
          </fieldset>
          <p className="muted" data-testid="load-hydrostatic-test-scope">
            A test case uses its own pressure regions, and its test contents are chosen in Conditions. The engine withholds a combination that includes a test case (COMBINATION_HYDROSTATIC_TEST_WITHHELD), and then nothing is solved. A test case's results are the mechanics of the case under the test condition.
          </p>
          <QueueButton testId="load-hydrostatic-test-queue"
            state={disabledBy(queue.busy,
              [!draft.test && stored === undefined, "Tick Hydrostatic test case to mark this case as a test."],
              [draft.test && !draft.held, "Choose which supports are held during the test."],
              [unchanged, draft.test ? "The case is already marked this way." : "The case is not marked as a test."],
              queuedReason)}
            onClick={() => void queue.submit((canonicalize) => testConditionIntent(canonicalize, loadCase, clearing ? null : next))}>
            {clearing ? "Check and queue clearing the test" : "Check and queue test condition"}
          </QueueButton>
        </>
      )}
      <EngineFeedback error={queue.error} notice={queue.notice} diagnostics={queue.diagnostics} testId="load-hydrostatic-test" />
      {read.state === "form" ? <TestCaseNeeds model={model} caseId={loadCase.id} /> : null}
    </section>
  );
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
const isBlocking = (finding: Diagnostic) => finding.severity === "blocking" || finding.severity === "error";

/** The model checks' findings that name this case, from a run of the checks on the model as it stands, each
 * with the engine's code and its own message, in the report's order. Beside them, what is true of the report:
 * whether it holds blocking findings, omitted findings, or could not be read, and the session's reason when a later
 * run of the checks did not complete. Nothing is judged or advised. */
export function TestCaseNeeds({ model, caseId }: { model: PreviewModel; caseId: string }) {
  const checks = useOptionalModelChecks();
  const run = checks?.modelCheckRun ?? null;
  const current = run !== null && run.model === model;
  const heading = <h4>Model check findings for this case</h4>;
  if (!checks) {
    return <section aria-label="Model check findings for this case" data-testid="load-hydrostatic-test-needs">{heading}<p className="muted" data-testid="load-hydrostatic-test-needs-unavailable">The model checks are not available here.</p></section>;
  }
  if (!current) {
    return (
      <section aria-label="Model check findings for this case" data-testid="load-hydrostatic-test-needs">
        {heading}
        <p role="status" data-testid="load-hydrostatic-test-needs-pending">
          {checks.modelCheckBusy ? "The model checks are running on the model as it stands." : "The model checks have not returned for the model as it stands."}
        </p>
        <QueueButton testId="load-hydrostatic-test-needs-run" state={disabledBy(false, [checks.modelCheckBusy, "The model checks are running."])} onClick={() => void checks.handleRunModelChecks()}>Run model checks</QueueButton>
      </section>
    );
  }
  // The session keeps a report over a later run on the same model that did not complete, with its reason
  // (laterCheckNotCompleted, as Issues shows it). The section gives the reason alone: the session can refresh
  // part of a kept report (the library findings), so it says nothing of where what is shown comes from.
  const later = run.laterCheckNotCompleted !== undefined ? (
    <p role="status" data-testid="load-hydrostatic-test-needs-later-not-completed">
      {run.laterCheckNotCompleted.trim() ? `A later run of the model checks did not complete (${run.laterCheckNotCompleted}).` : "A later run of the model checks did not complete."}
    </p>
  ) : null;
  if (run.solve.kind !== "checked") {
    return (
      <section aria-label="Model check findings for this case" data-testid="load-hydrostatic-test-needs">
        {heading}
        {later}
        <p role="status" data-testid="load-hydrostatic-test-needs-not-checked">
          The model checks could not be read: {run.solve.kind === "refused" ? run.solve.refusal : run.solve.reason}
        </p>
      </section>
    );
  }
  const all = run.findings.map((finding) => finding.diagnostic);
  const { named, unread } = caseFindings(all, caseId, model);
  const shown = new Set([...named, ...unread]);
  const blockingElsewhere = all.filter((finding) => isBlocking(finding) && !shown.has(finding)).length;
  const omitted = run.notShown.solve + run.notShown.slots + run.notShown.library;
  const line = (finding: Diagnostic, index: number) => (
    <li key={`${finding.id}:${index}`} data-testid="load-hydrostatic-test-finding" data-code={finding.code}><strong>{finding.code}</strong>: {finding.message}</li>
  );
  return (
    <section aria-label="Model check findings for this case" data-testid="load-hydrostatic-test-needs">
      {heading}
      {later}
      {named.length === 0 && unread.length === 0 ? <p data-testid="load-hydrostatic-test-needs-none">No finding listed by the model checks names this case.</p> : null}
      {named.length ? <ul data-testid="load-hydrostatic-test-needs-list">{named.map(line)}</ul> : null}
      {unread.length ? (
        <>
          <p data-testid="load-hydrostatic-test-needs-other-lead">Findings whose references include this case's id, with no case role this form reads:</p>
          <ul data-testid="load-hydrostatic-test-needs-other">{unread.map(line)}</ul>
        </>
      ) : null}
      {blockingElsewhere > 0 ? (
        <p data-testid="load-hydrostatic-test-needs-blocked">
          The report holds {plural(blockingElsewhere, "blocking finding", "blocking findings")} that {blockingElsewhere === 1 ? "does" : "do"} not name this case. A blocking finding can stop the checks before they judge a case. {blockingElsewhere === 1 ? "It is" : "They are"} listed in Issues.
        </p>
      ) : null}
      {omitted > 0 ? (
        <p data-testid="load-hydrostatic-test-needs-not-shown">
          The report did not list {plural(omitted, "finding", "findings")} ({run.notShownBlocking} of them blocking); whether {omitted === 1 ? "it names" : "any of them names"} this case is not known.
        </p>
      ) : null}
      {run.libraryNotCompleted !== undefined ? (
        <p data-testid="load-hydrostatic-test-needs-library-incomplete">The library-reference findings were not collected ({run.libraryNotCompleted}).</p>
      ) : null}
    </section>
  );
}
