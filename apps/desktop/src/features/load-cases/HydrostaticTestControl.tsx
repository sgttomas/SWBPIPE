// DEL-05-01 REQ-014, owned for the desktop by DEL-07-03: the "Hydrostatic test" section of the
// Loads stage's case editor. A person marks the case as a hydrostatic test and chooses which
// supports are held during the test; the change is checked by the operation engine, queued, and
// applied with Review/Apply (Undo restores the document before it), as every other case edit.
// Nothing is chosen on the person's behalf: an unmarked case stays unmarked and no held choice
// is preselected. Under the form, the model checks' own findings for this case say what the test
// case still needs before it can be solved (`hydrostaticTest.ts`), in an engineer's words.
import { useState } from "react";
import type { PreviewModel, TestCondition } from "../../types";
import { disabledBy, stableJson, useReseed } from "../model-data/modelDataIntents";
import { isPressureFree } from "../condition-sets/conditionSetIntents";
import { EngineFeedback, useEngineCheckedQueue, type EngineCheckedQueueProps } from "../condition-sets/engineCheckedQueue";
import { useOptionalModelChecks } from "../workspace/WorkspaceSessionContext";
import { HELD_SUPPORTS_EXPLANATION, HELD_SUPPORTS_TEXT, caseNeeds, testConditionIntent, type HeldSupportsChoice } from "./hydrostaticTest";

type LoadCase = PreviewModel["load_cases"][number];

export const PRESSURE_FREE_TEST = {
  code: "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE",
  text: "A hydrostatic test case is solved only on a document set up for internal pressure. This document is not, so a case cannot be marked as a test on it."
} as const;

const HELD_CHOICES: readonly HeldSupportsChoice[] = ["springs_and_constant_effort", "none"];

type Draft = { test: boolean; held: HeldSupportsChoice | "" };
const draftOf = (stored: TestCondition | undefined): Draft => ({
  test: stored !== undefined,
  held: stored?.held_supports === "springs_and_constant_effort" || stored?.held_supports === "none" ? stored.held_supports : ""
});

/** A one-line statement of a case's test condition, for the section's summary. */
export function describeTestCondition(stored: TestCondition | undefined): string {
  if (!stored) return "not a test case";
  const held = HELD_SUPPORTS_TEXT[stored.held_supports as HeldSupportsChoice];
  return `hydrostatic test case; ${held ? held.toLowerCase() : `held supports stored as ${JSON.stringify(stored.held_supports)}`}`;
}

export function HydrostaticTestControl(props: EngineCheckedQueueProps & { loadCase: LoadCase | null }) {
  const { model, loadCase } = props;
  const stored = loadCase?.test_condition;
  const [draft, setDraft] = useState<Draft>(() => draftOf(stored));
  const queue = useEngineCheckedQueue(props);
  // A changed stored record (an apply, an undo, another case) starts the form again: the draft
  // from the record, and no outcome of a check made against the record before.
  useReseed([loadCase?.id ?? "", stored ?? null], () => { setDraft(draftOf(stored)); queue.reset(); });
  if (!loadCase) return null;
  const pressureFree = isPressureFree(model);
  const next: TestCondition | null = draft.test && draft.held ? { kind: "hydrostatic", held_supports: draft.held } : null;
  const clearing = !draft.test && stored !== undefined;
  const unchanged = draft.test ? stored !== undefined && next !== null && stableJson(next) === stableJson(stored) : stored === undefined;
  const label = loadCase.label || loadCase.id;
  return (
    <section className="load-hydrostatic-test" aria-label="Hydrostatic test" data-testid="load-hydrostatic-test">
      <p data-testid="load-hydrostatic-test-current">
        {stored
          ? <>{label} is a <strong>hydrostatic test case</strong>. Supports held during the test: {HELD_SUPPORTS_TEXT[stored.held_supports as HeldSupportsChoice] ?? `stored as ${JSON.stringify(stored.held_supports)}`}.</>
          : <>{label} is not marked as a hydrostatic test case.</>}
      </p>
      {pressureFree && !stored ? (
        <>
          <p role="note" data-testid="load-hydrostatic-test-pressure-free">{PRESSURE_FREE_TEST.text}</p>
          <details data-testid="load-hydrostatic-test-pressure-free-details"><summary>Details</summary><p>{PRESSURE_FREE_TEST.code}: the operation engine refuses a test condition on a document without a pressure contract.</p></details>
        </>
      ) : (
        <>
          {pressureFree ? <p role="note" data-testid="load-hydrostatic-test-pressure-free">{PRESSURE_FREE_TEST.text} Clear the test from this case.</p> : (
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
                The case's own pressure regions carry the test pressure, and its test contents are chosen in Conditions. A test case is solved and reported on its own; no combination includes it. Its results are the mechanics of the case under the test condition.
              </p>
            </>
          )}
          <button type="button" data-testid="load-hydrostatic-test-queue"
            {...disabledBy(queue.busy,
              [!draft.test && stored === undefined, "Tick Hydrostatic test case to mark this case as a test."],
              [draft.test && !draft.held, "Choose which supports are held during the test."],
              [unchanged, draft.test ? "The case is already marked this way." : "The case is not marked as a test."])}
            onClick={() => void queue.submit((canonicalize) => testConditionIntent(canonicalize, loadCase, clearing ? null : next))}>
            {clearing || pressureFree ? "Check and queue clearing the test" : "Check and queue test condition"}
          </button>
        </>
      )}
      <EngineFeedback error={queue.error} notice={queue.notice} diagnostics={queue.diagnostics} testId="load-hydrostatic-test" />
      {stored ? <TestCaseNeeds model={model} caseId={loadCase.id} /> : null}
    </section>
  );
}

/** What the test case still needs: the session's model checks' findings for this case, in words,
 * with the checks' code and message behind Details. Shown only from a run of the checks on the
 * model as it stands; nothing is judged here. */
export function TestCaseNeeds({ model, caseId }: { model: PreviewModel; caseId: string }) {
  const checks = useOptionalModelChecks();
  const run = checks?.modelCheckRun ?? null;
  const current = run !== null && run.model === model;
  const heading = <h4>What this test case still needs</h4>;
  if (!checks) {
    return <section aria-label="What this test case still needs" data-testid="load-hydrostatic-test-needs">{heading}<p className="muted" data-testid="load-hydrostatic-test-needs-unavailable">The model checks are not available here; run them from Analyze.</p></section>;
  }
  if (!current) {
    return (
      <section aria-label="What this test case still needs" data-testid="load-hydrostatic-test-needs">
        {heading}
        <p role="status" data-testid="load-hydrostatic-test-needs-pending">
          {checks.modelCheckBusy ? "The model checks are running on the model as it stands." : "The model checks have not yet run on the model as it stands; they run by themselves after each applied change."}
        </p>
        <button type="button" data-testid="load-hydrostatic-test-needs-run" {...disabledBy(checks.modelCheckBusy, [false, ""])} onClick={() => void checks.handleRunModelChecks()}>Run model checks</button>
      </section>
    );
  }
  if (run.solve.kind !== "checked") {
    return (
      <section aria-label="What this test case still needs" data-testid="load-hydrostatic-test-needs">
        {heading}
        <p role="status" data-testid="load-hydrostatic-test-needs-not-checked">
          The model checks could not check the solve's inputs ({run.solve.kind === "refused" ? run.solve.refusal : run.solve.reason}), so what this case still needs is not known.
        </p>
      </section>
    );
  }
  const { needs, other } = caseNeeds(run.findings.map((finding) => finding.diagnostic), caseId);
  const notShown = run.notShownBlockingByGroup.solve;
  return (
    <section aria-label="What this test case still needs" data-testid="load-hydrostatic-test-needs">
      {heading}
      {needs.length === 0 && other.length === 0 ? (
        <p data-testid="load-hydrostatic-test-needs-none">The model checks report nothing further for this case.</p>
      ) : null}
      {needs.length ? (
        <ul data-testid="load-hydrostatic-test-needs-list">
          {needs.map((need) => (
            <li key={need.key} data-testid={`load-hydrostatic-test-need-${need.key.replace(/:/g, "-")}`}>
              <strong>{need.what}</strong> {need.todo}
              <details>
                <summary>Details</summary>
                <ul>
                  {need.findings.slice(0, 5).map((finding, index) => <li key={`${finding.code}:${index}`}>{finding.code}: {finding.message}</li>)}
                  {need.findings.length > 5 ? <li>and {need.findings.length - 5} more of the same kind</li> : null}
                </ul>
              </details>
            </li>
          ))}
        </ul>
      ) : null}
      {other.length ? (
        <>
          <p data-testid="load-hydrostatic-test-needs-other-lead">Other findings of the model checks for this case:</p>
          <ul data-testid="load-hydrostatic-test-needs-other">
            {other.map((finding, index) => <li key={`${finding.code}:${index}`}><strong>{finding.code}</strong>: {finding.message}</li>)}
          </ul>
        </>
      ) : null}
      {notShown > 0 ? <p className="muted" data-testid="load-hydrostatic-test-needs-not-shown">{notShown} blocking findings were past the report's bound and are not listed; the Model checks list counts them.</p> : null}
    </section>
  );
}
