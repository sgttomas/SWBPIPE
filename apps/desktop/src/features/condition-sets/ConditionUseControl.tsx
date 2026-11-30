// Model document 0.9.0 S3b (DEL-02-01 Work `model-document-0.9.0.md` §1.2, §1.3, §4.2, §11),
// owned by DEL-07-03: the load manager's "Conditions" control for one load case.
// - Pressure-free documents: a temperature key chosen from the keys present in the sets,
//   and the `added_weight: true` and `wind_exposure: true` marks. An unticked mark and an
//   unchosen key are absent ("not used"); `false` is never written. Pressure and contents
//   are shown refused by name and offer no input.
// - Documents with `pressure_contract` (DEL-05-01 REQ-014), by case: a case marked as a
//   hydrostatic test chooses its test contents, `contents_density` from a condition key whose
//   condition states one, which is the only use the exact route admits; every other member is
//   said to be unavailable, with the engine's code. A case that is not a test case takes nothing
//   from the sets, and the control says so, with the engine's code behind Details.
// - A stored use not in the form the control reads (`storedValues.ts`) is shown as stored; the form does
//   not edit it, and Clear is offered.
// The whole ConditionUse object is written with `set_load_case_condition_use`, or removed with
// `clear_load_case_condition_use`; the operation engine judges it on the press, and its outcome is shown
// as it returns it. The resolution shown is the engine's own preview (`previewOperatingConditions`).
import { useEffect, useState } from "react";
import type { ConditionUse, Diagnostic, PreviewModel } from "../../types";
import { previewOperatingConditions, type OperatingConditionPreview } from "../../services/operatingConditionPreviewService";
import { disabledBy, stableJson, useReseed } from "../model-data/modelDataIntents";
import { NOT_USED_BY_SOLVE, conditionKeys, conditionUseIntent, isPressureFree } from "./conditionSetIntents";
import { EngineFeedback, QueueButton, useEngineCheckedQueue, type EngineCheckedQueueProps } from "./engineCheckedQueue";
import { findingFor } from "../load-cases/findingRoles";
import { loadRowDirection } from "../load-cases/primitiveLoadVocabulary";
import { contentsConditionKeys, contentsOptionText } from "../load-cases/hydrostaticTest";
import { readConditionUse, readTestCondition, storedJson } from "../load-cases/storedValues";

type LoadCase = PreviewModel["load_cases"][number];

export const REFUSED_EXACT = {
  code: "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED",
  text: "On a document with a pressure contract the exact route takes from the condition sets only a hydrostatic test case's contents density, stated alone; every other condition use is refused."
} as const;
/** On a document set up for internal pressure, what a case that is not a test case takes from the sets. */
export const EXACT_NOT_A_TEST_TEXT = "This document is set up for internal pressure, so this case takes nothing from the condition sets: it states its own pressure, in its pressure regions, and its own temperature and loads. Only a case marked as a hydrostatic test takes its test contents density from a condition.";
/** On such a document, the members even a test case cannot take. */
export const EXACT_OTHER_MEMBERS_TEXT = "Temperature, pressure, added weight and wind exposure from conditions are not available on a document set up for internal pressure: each case states its own pressure, in its pressure regions, and its own temperature and loads.";
export const REFUSED_PRESSURE = {
  code: "LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT",
  text: "Pressure from conditions is refused: a pressure-free document has no pressure carrier."
} as const;
export const REFUSED_CONTENTS = {
  code: "LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED",
  text: `Contents density from conditions is refused; its consumer is not built (${NOT_USED_BY_SOLVE}).`
} as const;

type UseDraft = { temperature: string; addedWeight: boolean; windExposure: boolean };
const draftOf = (use: ConditionUse | undefined): UseDraft => ({
  temperature: typeof use?.temperature === "string" ? use.temperature : "",
  addedWeight: use?.added_weight === true,
  windExposure: use?.wind_exposure === true
});

/** The use the draft states. It starts from the stored use and changes only the members the
 * person changed; every other member keeps its exact stored value and presence. A new use carries the
 * chosen members only. */
export function useFromDraft(draft: UseDraft, stored: ConditionUse | undefined): ConditionUse {
  const base = draftOf(stored);
  const use: Record<string, unknown> = stored ? JSON.parse(JSON.stringify(stored)) : {};
  const put = (key: string, value: unknown) => { if (value === undefined) delete use[key]; else use[key] = value; };
  if (draft.temperature !== base.temperature) put("temperature", draft.temperature || undefined);
  if (draft.addedWeight !== base.addedWeight) put("added_weight", draft.addedWeight ? true : undefined);
  if (draft.windExposure !== base.windExposure) put("wind_exposure", draft.windExposure ? true : undefined);
  return use as ConditionUse;
}

/** The members the control edits in its present mode: on a pressure-free document the temperature key and
 * the two marks; on a document with a pressure contract a test case's contents key, and nothing for any
 * other case. */
export function editedMembers(model: PreviewModel, loadCase: LoadCase): ReadonlySet<string> {
  if (isPressureFree(model)) return new Set(["temperature", "added_weight", "wind_exposure"]);
  return readTestCondition(loadCase.test_condition).state === "form" ? new Set(["contents_density"]) : new Set();
}

/** "Retained as authored": every stored member the control in its present mode does not edit, and, on the
 * pressure-free form, every mark it edits that is stored as `false` (it shows a mark ticked or not). */
export function retainedMembers(stored: ConditionUse | undefined, edited: ReadonlySet<string>, pressureFree: boolean): Array<[string, unknown]> {
  const entries = Object.entries(stored ?? {});
  const unedited = entries.filter(([key]) => !edited.has(key));
  const unticked = pressureFree ? entries.filter(([key, value]) => (key === "added_weight" || key === "wind_exposure") && value !== true) : [];
  return [...unedited, ...unticked];
}

/** The use a test case's form would queue: the stored use with the chosen contents key in place of the
 * stored one, every other member as stored. */
export function exactUseFromKey(stored: ConditionUse | undefined, key: string): ConditionUse {
  const use: Record<string, unknown> = stored ? JSON.parse(JSON.stringify(stored)) : {};
  if (key) use.contents_density = key; else delete use.contents_density;
  return use as ConditionUse;
}

/** Whether another queued change already sets or clears this case's condition use. */
const alreadyQueued = (props: EngineCheckedQueueProps, caseId: string) =>
  (props.queuedIntents ?? []).some((intent) => intent.target.object_type === "Load" && intent.target.ref === caseId && intent.change.field_path === "condition_use");
const QUEUED_REASON = "A change to this case's conditions is already queued; review or remove it in Review changes first.";

/** The exact route's Conditions, by case: a test case chooses its contents; any other case is told
 * why it takes nothing from the sets. */
function ExactConditionUse(props: EngineCheckedQueueProps & { loadCase: LoadCase; stored: ConditionUse | undefined; queue: ReturnType<typeof useEngineCheckedQueue> }) {
  const { model, loadCase, stored, queue } = props;
  const storedKey = typeof stored?.contents_density === "string" ? stored.contents_density : "";
  const test = readTestCondition(loadCase.test_condition).state === "form";
  const [key, setKey] = useState(storedKey);
  // The draft belongs to one case, one stored use and one mode: clearing and marking the test again
  // starts it from the stored use.
  useReseed([loadCase.id, loadCase.condition_use ?? null, test], () => setKey(storedKey));
  if (!test) {
    return (
      <div data-testid="load-condition-use-refused-exact">
        <p role="note">{EXACT_NOT_A_TEST_TEXT}</p>
        <details><summary>Details</summary><p>{REFUSED_EXACT.code}: {REFUSED_EXACT.text}</p></details>
      </div>
    );
  }
  const offered = contentsConditionKeys(model);
  // A chosen key is kept only while a condition offers it; the stored key is kept as stored.
  const chosen = key === storedKey || offered.some((item) => item.key === key) ? key : "";
  const next = exactUseFromKey(stored, chosen);
  const unchanged = stored !== undefined && stableJson(next) === stableJson(stored);
  return (
    <div data-testid="load-condition-use-test-contents">
      <label>Test contents density from condition
        <select aria-label="Test contents density condition key" data-testid="load-condition-use-contents" value={chosen} onChange={(event) => setKey(event.target.value)}>
          <option value="">not chosen</option>
          {storedKey && !offered.some((item) => item.key === storedKey) ? <option value={storedKey}>{storedKey} (no condition with this key states a contents density)</option> : null}
          {offered.map((item) => <option key={item.key} value={item.key}>{contentsOptionText(item)}</option>)}
        </select>
      </label>
      <p className="muted" data-testid="load-condition-use-contents-note">
        In a solved test, each pipe whose generated self-weight takes test contents uses the chosen condition's density from its own condition set, once. It implies no hydrostatic pressure head.
      </p>
      {offered.length === 0 ? <p data-testid="load-condition-use-no-contents">No condition in the condition sets states a contents density.</p> : null}
      <div data-testid="load-condition-use-refused-exact-members">
        <p className="muted">{EXACT_OTHER_MEMBERS_TEXT}</p>
        <details><summary>Details</summary><p>{REFUSED_EXACT.code}: {REFUSED_EXACT.text}</p></details>
      </div>
      <QueueButton testId="load-condition-use-queue"
        state={disabledBy(queue.busy,
          [!chosen && !storedKey, "Choose the condition whose contents density the test uses."],
          [!chosen && Boolean(storedKey), "To stop using the test contents, clear the use; clearing removes the whole use, every member of it."],
          [unchanged, "The stored use is already this."],
          [alreadyQueued(props, loadCase.id), QUEUED_REASON])}
        onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, next))}>
        Check and queue test contents
      </QueueButton>
    </div>
  );
}

export function ConditionUseControl(props: EngineCheckedQueueProps & { loadCase: LoadCase | null }) {
  const { model, loadCase } = props;
  const read = readConditionUse(loadCase?.condition_use);
  const stored = read.state === "form" ? read.value : undefined;
  const [draft, setDraft] = useState<UseDraft>(() => draftOf(stored));
  const queue = useEngineCheckedQueue(props);
  const pressureFree = isPressureFree(model);
  // The draft belongs to one case, one stored use and one mode of the control; the Loads page is formed
  // again for each document (LoadCaseManagerPanel), so no draft crosses a document.
  useReseed([loadCase?.id ?? "", loadCase?.condition_use ?? null, pressureFree, read.state], () => setDraft(draftOf(stored)));
  // An engine outcome is shown only while the model it judged is the stored model: any change to the
  // model (an apply, an undo, a redo) or another case drops it.
  const caseId = loadCase?.id ?? "";
  useEffect(() => { queue.reset(); }, [props.model, caseId]); // eslint-disable-line react-hooks/exhaustive-deps
  const preview = useConditionPreview(model);
  if (!loadCase) return null;
  const queued = alreadyQueued(props, loadCase.id);
  const edited = editedMembers(model, loadCase);
  const retained = retainedMembers(stored, edited, pressureFree);
  const keys = conditionKeys(model);
  const next = useFromDraft(draft, stored);
  const empty = Object.keys(next).length === 0;
  const unchanged = stored !== undefined && stableJson(next) === stableJson(stored);
  return (
    <section className="load-condition-use" aria-label="Conditions" data-testid="load-condition-use">
      <h3>Conditions of {loadCase.label || loadCase.id}</h3>
      <p data-testid="load-condition-use-current">
        {read.state === "absent" ? "This case uses no conditions."
          : read.state === "not-form" ? `Stored use: ${read.json}, which this form does not read.`
            : `Stored use: ${describeUse(read.value)}.`}
      </p>
      {read.state === "not-form" ? null : !pressureFree ? (
        <ExactConditionUse {...props} loadCase={loadCase} stored={stored} queue={queue} />
      ) : (
        <>
          <label>Temperature from condition key
            <select aria-label="Temperature condition key" data-testid="load-condition-use-temperature" value={draft.temperature}
              onChange={(event) => setDraft({ ...draft, temperature: event.target.value })}>
              <option value="">not used</option>
              {draft.temperature && !keys.includes(draft.temperature) ? <option value={draft.temperature}>{draft.temperature} (in no set)</option> : null}
              {keys.map((key) => <option key={key} value={key}>{key}</option>)}
            </select>
          </label>
          {keys.length === 0 ? <p className="muted" data-testid="load-condition-use-no-keys">No condition set states a condition key yet.</p> : null}
          <label>
            <input type="checkbox" aria-label="Added weight from condition sets" data-testid="load-condition-use-added-weight" checked={draft.addedWeight}
              onChange={(event) => setDraft({ ...draft, addedWeight: event.target.checked })} />
            Added weight from the sets (added_weight: true; unticked is absent, not used)
          </label>
          <label>
            <input type="checkbox" aria-label="Wind exposure from condition sets" data-testid="load-condition-use-wind-exposure" checked={draft.windExposure}
              onChange={(event) => setDraft({ ...draft, windExposure: event.target.checked })} />
            Wind exposure from the sets (wind_exposure: true; unticked is absent, not used)
          </label>
          <ul className="muted" aria-label="Uses refused on this document" data-testid="load-condition-use-refused">
            <li data-testid="load-condition-use-refused-pressure"><strong>Pressure: refused, {REFUSED_PRESSURE.code}</strong> — {REFUSED_PRESSURE.text}</li>
            <li data-testid="load-condition-use-refused-contents"><strong>Contents density: refused, {REFUSED_CONTENTS.code}</strong> — {REFUSED_CONTENTS.text}</li>
          </ul>
          <QueueButton testId="load-condition-use-queue"
            state={disabledBy(queue.busy, [empty, "Choose a temperature key or tick a mark; to stop using conditions, clear the use."], [unchanged, "The stored use is already this."], [queued, QUEUED_REASON])}
            onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, next))}>
            Check and queue condition use
          </QueueButton>
        </>
      )}
      {retained.length ? (
        <p data-testid="load-condition-use-retained">
          <strong>Retained as authored</strong> (not edited here{pressureFree ? ", or a mark stored as a value other than true" : ""}): {retained.map(([key, value]) => `${key}: ${storedJson(value)}`).join("; ")}.
        </p>
      ) : null}
      <QueueButton testId="load-condition-use-clear" state={disabledBy(queue.busy, [read.state === "absent", "This case uses no conditions."], [queued, QUEUED_REASON])}
        onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, null))}>
        Check and queue clear
      </QueueButton>
      <EngineFeedback error={queue.error} notice={queue.notice} diagnostics={queue.diagnostics} testId="load-condition-use" />
      <ConditionResolutionPreview model={model} caseId={loadCase.id} loadCase={loadCase} state={preview} />
    </section>
  );
}

/** A stored use in words: each member and its value as stored (a string quoted where it would not read); a
 * stored use with no member is shown as stored, `{}`. */
export function describeUse(use: unknown): string {
  const read = readConditionUse(use);
  if (read.state === "absent") return "none";
  if (read.state === "not-form") return `stored as ${read.json}, which this form does not read`;
  return Object.entries(read.value).map(([key, value]) => `${key} ${typeof value === "string" ? value : storedJson(value)}`).join(", ") || storedJson(read.value);
}

/** On a document with a pressure contract, what the preview does not return for a test case's
 * contents (`preview_operating_conditions` lists the pressure-free plan's cases only; the hydrostatic
 * contents resolution stays inside the solve) (DEL-07-03 REQ-017). */
export const TEST_CONTENTS_NOT_PREVIEWED = "The engine's condition preview does not return a hydrostatic test case's contents, so before a solve the desktop is not told which pipes take them. After a solve, the Results page states each condition, its set and its density with the number of pipes, not each pipe.";

type PreviewState = { model: PreviewModel; preview?: OperatingConditionPreview; error?: string } | null;

/** The engine's preview of the stored document, for the model as it stands; asked only where `enabled`. */
export function useConditionPreview(model: PreviewModel, enabled = true): { current: PreviewState; preview?: OperatingConditionPreview } {
  const [state, setState] = useState<PreviewState>(null);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    previewOperatingConditions(model)
      .then((preview) => { if (active) setState({ model, preview }); })
      .catch((error: unknown) => { if (active) setState({ model, error: error instanceof Error ? error.message : String(error) }); });
    return () => { active = false; };
  }, [model, enabled]);
  const current = state?.model === model ? state : null;
  return { current, preview: current?.preview };
}

/** The engine's resolution of the stored document for one case: the records the solve's lowering appends
 * (generated thermal ΔT, added weight) and the resolved wind-exposed pipes, and the preview's own
 * diagnostics that name this case, as it returns them. Read-only; nothing is computed or judged here. */
export function ConditionResolutionPreview({ model, caseId, loadCase, state }: { model: PreviewModel; caseId: string; loadCase?: LoadCase | null; state?: ReturnType<typeof useConditionPreview> }) {
  const own = useConditionPreview(model, state === undefined);
  const { current, preview } = state ?? own;
  const resolvedCase = preview?.cases.find((item) => item.case_id === caseId);
  const all = (preview?.diagnostics ?? []) as Diagnostic[];
  const findings = all.filter((item) => findingFor(item, caseId, model).kind !== "other");
  const contentsKey = readConditionUse(loadCase?.condition_use);
  return (
    <section aria-label="Engine resolution preview" data-testid="condition-resolution-preview">
      <h4>Engine resolution (stored model)</h4>
      <p className="muted">The operation engine's own resolution of the stored conditions for this case. It does not say the model solves.</p>
      {!current ? <p role="status">Resolving through the engine…</p> : null}
      {current?.error ? <p role="alert" data-testid="condition-resolution-preview-error">The engine's preview could not be obtained: {current.error}</p> : null}
      {preview?.refusal ? <p role="alert" data-testid="condition-resolution-preview-refusal">The engine could not read this document: {preview.refusal}</p> : null}
      {preview && !preview.refusal ? (
        <>
          <p data-testid="condition-resolution-preview-status">{preview.resolved ? "Resolved by the engine." : "Not resolved by the engine."}</p>
          {resolvedCase ? (
            <>
              <table data-testid="condition-resolution-preview-records">
                <caption>Generated loads for {caseId}</caption>
                <thead><tr><th scope="col">Pipe</th><th scope="col">Category</th><th scope="col">Magnitude</th><th scope="col">Direction</th><th scope="col">Dimension</th></tr></thead>
                <tbody>
                  {(resolvedCase.generated_primitive_loads ?? []).length === 0 ? <tr><td colSpan={5}>No generated loads.</td></tr> : null}
                  {(resolvedCase.generated_primitive_loads ?? []).map((record) => (
                    <tr key={record.id} data-testid={`condition-resolution-preview-record-${record.id}`}>
                      <td>{typeof record.target === "string" ? record.target : record.target.pipe}</td>
                      <td>{record.category}</td>
                      <td>{record.magnitude.value} {record.magnitude.unit}</td>
                      <td>{loadRowDirection(record.dimension, record.direction)}</td>
                      <td>{record.dimension}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <p data-testid="condition-resolution-preview-wind">
                {resolvedCase.wind_exposed_pipe_refs === null
                  ? "Wind exposure is not taken from the sets in this case."
                  : `Wind-exposed pipes from the sets: ${resolvedCase.wind_exposed_pipe_refs.length ? resolvedCase.wind_exposed_pipe_refs.join(", ") : "none"}.`}
              </p>
            </>
          ) : preview.resolved && !isPressureFree(model) && readTestCondition(loadCase?.test_condition).state === "form" && contentsKey.state === "form" && typeof contentsKey.value.contents_density === "string" ? (
            <p data-testid="condition-resolution-preview-test-contents">{TEST_CONTENTS_NOT_PREVIEWED}</p>
          ) : preview.resolved && (loadCase === undefined || loadCase?.condition_use === undefined) ? <p data-testid="condition-resolution-preview-none">This case uses no conditions.</p> : null}
          {findings.length ? (
            <ul aria-label="Engine resolution findings" data-testid="condition-resolution-preview-findings">
              {findings.map((item, index) => (
                <li key={`${item.code}:${index}`} data-testid={`condition-resolution-preview-finding-${item.code}`}>
                  <strong>{item.severity}: {item.code}</strong> — {item.message}
                </li>
              ))}
            </ul>
          ) : !preview.resolved ? <p data-testid="condition-resolution-preview-none-here">{all.length === 0 ? "The preview states no finding." : `None of the preview's ${all.length === 1 ? "finding names" : `${all.length} findings name`} this case.`}</p> : null}
        </>
      ) : null}
    </section>
  );
}
