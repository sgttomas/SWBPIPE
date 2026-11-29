// Model document 0.9.0 S3b (DEL-02-01 Work `model-document-0.9.0.md` §1.2, §1.3, §4.2, §11),
// owned by DEL-07-03: the load manager's "Conditions" control for one load case.
// - Pressure-free documents: a temperature key chosen from the keys present in the sets,
//   and the `added_weight: true` and `wind_exposure: true` marks. An unticked mark and an
//   unchosen key are absent ("not used"); `false` is never written. Pressure and contents
//   are shown refused by name and offer no input.
// - Documents with `pressure_contract` (DEL-05-01 REQ-014), by case: a case marked as a
//   hydrostatic test chooses its test contents, `contents_density` from a condition key whose
//   condition states one, which is the only use the exact route admits; every other member is
//   said to be unavailable and why. A case that is not a test case takes nothing from the sets,
//   and the control says so in words, with the engine's code behind Details.
// The whole ConditionUse object is written with `set_load_case_condition_use`, or removed
// with `clear_load_case_condition_use`, after the operation engine has checked it. The
// per-pipe resolution shown is the engine's own (`previewOperatingConditions`); the desktop
// computes no ΔT.
import { useEffect, useState } from "react";
import type { ConditionUse, PreviewModel } from "../../types";
import { previewOperatingConditions, type OperatingConditionPreview } from "../../services/operatingConditionPreviewService";
import { disabledBy, stableJson, useReseed } from "../model-data/modelDataIntents";
import { NOT_USED_BY_SOLVE, conditionKeys, conditionUseIntent, isPressureFree } from "./conditionSetIntents";
import { EngineFeedback, useEngineCheckedQueue, type EngineCheckedQueueProps } from "./engineCheckedQueue";
import { loadRowDirection } from "../load-cases/primitiveLoadVocabulary";
import { contentsConditionKeys, contentsOptionText } from "../load-cases/hydrostaticTest";

type LoadCase = PreviewModel["load_cases"][number];

export const REFUSED_EXACT = {
  code: "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED",
  text: "On a document with a pressure contract the exact route takes from the condition sets only a hydrostatic test case's contents density, stated alone; every other condition use is refused."
} as const;
/** On a document set up for internal pressure, what a case that is not a test case takes from the sets. */
export const EXACT_NOT_A_TEST_TEXT = "This document is set up for internal pressure, so this case takes nothing from the condition sets: it states its own pressure, in its pressure regions, and its own temperature and loads. Only a case marked as a hydrostatic test takes its test contents density from a condition; mark the case in Hydrostatic test first.";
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

const EDITED = new Set(["temperature", "added_weight", "wind_exposure"]);

type UseDraft = { temperature: string; addedWeight: boolean; windExposure: boolean };
const draftOf = (use: ConditionUse | undefined): UseDraft => ({
  temperature: typeof use?.temperature === "string" ? use.temperature : "",
  addedWeight: use?.added_weight === true,
  windExposure: use?.wind_exposure === true
});

/** The use the draft states. It starts from the stored use and changes only the members the
 * person changed; every other member keeps its exact stored value and presence, including a
 * stored value the engine refuses (for example `added_weight: false` or `temperature: null`),
 * so the engine judges it by name. A new use carries the chosen members only. */
export function useFromDraft(draft: UseDraft, stored: ConditionUse | undefined): ConditionUse {
  const base = draftOf(stored);
  const use: Record<string, unknown> = stored ? JSON.parse(JSON.stringify(stored)) : {};
  const put = (key: string, value: unknown) => { if (value === undefined) delete use[key]; else use[key] = value; };
  if (draft.temperature !== base.temperature) put("temperature", draft.temperature || undefined);
  if (draft.addedWeight !== base.addedWeight) put("added_weight", draft.addedWeight ? true : undefined);
  if (draft.windExposure !== base.windExposure) put("wind_exposure", draft.windExposure ? true : undefined);
  return use as ConditionUse;
}

/** The members the control edits in its present mode: on a pressure-free document the temperature key
 * and the two marks; on a document with a pressure contract a test case's contents key, and nothing for
 * any other case (the exact route admits only a test case's contents, stated alone). */
export function editedMembers(pressureFree: boolean, loadCase: LoadCase): ReadonlySet<string> {
  if (pressureFree) return EDITED;
  return loadCase.test_condition !== undefined ? new Set(["contents_density"]) : new Set();
}

/** Every stored member the present mode does not edit, and every member it edits whose stored value it
 * cannot show (on the pressure-free form, a value the engine refuses; on the exact form, a contents key
 * that is not a key). */
export function retainedMembers(stored: ConditionUse | undefined, edited: ReadonlySet<string>, pressureFree: boolean): Array<[string, unknown]> {
  const entries = Object.entries(stored ?? {});
  const unedited = entries.filter(([key]) => !edited.has(key));
  const unshowable = pressureFree ? refusedUseMembers(stored) : entries.filter(([key, value]) => edited.has(key) && key === "contents_density" && typeof value !== "string");
  return [...unedited, ...unshowable];
}

/** On a document with a pressure contract, what the engine does with a retained member, said before
 * the press, and the one way the desktop removes it (`clear_load_case_condition_use`, which the engine
 * admits on any case; `set_load_case_condition_use` admits only a test case's contents key alone). */
export const EXACT_RETAINED_TEXT = "On a document with a pressure contract the engine refuses these members (LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED), so a use that keeps them is refused when it is queued. To remove them, clear the use with Check and queue clear, which removes the whole use, every member of it; then choose the test contents again.";

/** Stored members the control edits whose stored value it cannot show (the engine refuses it). */
function refusedUseMembers(stored: ConditionUse | undefined): Array<[string, unknown]> {
  const record = (stored ?? {}) as Record<string, unknown>;
  return Object.entries(record).filter(([key, value]) => key === "temperature" ? typeof value !== "string" : (key === "added_weight" || key === "wind_exposure") && value !== true);
}

/** The exact route's Conditions, by case: a test case chooses its contents; any other case is told
 * in words why it takes nothing from the sets. The draft keeps every other stored member as stored
 * (the engine judges it), as the pressure-free form does. */
function ExactConditionUse(props: EngineCheckedQueueProps & { loadCase: LoadCase; queue: ReturnType<typeof useEngineCheckedQueue>; keepsRefused: boolean }) {
  const { model, loadCase, queue, keepsRefused } = props;
  const stored = loadCase.condition_use;
  const storedKey = typeof stored?.contents_density === "string" ? stored.contents_density : "";
  const [key, setKey] = useState(storedKey);
  useReseed([loadCase.id, stored ?? null], () => setKey(storedKey));
  if (loadCase.test_condition === undefined) {
    return (
      <div data-testid="load-condition-use-refused-exact">
        <p role="note">{EXACT_NOT_A_TEST_TEXT}</p>
        <details><summary>Details</summary><p>{REFUSED_EXACT.code}: {REFUSED_EXACT.text}</p></details>
      </div>
    );
  }
  const offered = contentsConditionKeys(model);
  const next: ConditionUse = (() => {
    const use: Record<string, unknown> = stored ? JSON.parse(JSON.stringify(stored)) : {};
    if (key) use.contents_density = key; else delete use.contents_density;
    return use as ConditionUse;
  })();
  const unchanged = stored !== undefined && stableJson(next) === stableJson(stored);
  return (
    <div data-testid="load-condition-use-test-contents">
      <label>Test contents density from condition
        <select aria-label="Test contents density condition key" data-testid="load-condition-use-contents" value={key} onChange={(event) => setKey(event.target.value)}>
          <option value="">not chosen</option>
          {key && !offered.some((item) => item.key === key) ? <option value={key}>{key} (no condition with this key states a contents density)</option> : null}
          {offered.map((item) => <option key={item.key} value={item.key}>{contentsOptionText(item)}</option>)}
        </select>
      </label>
      <p className="muted" data-testid="load-condition-use-contents-note">
        The contents density of the chosen condition, from each pipe's own condition set, replaces the pipes' own contents in this case's generated weight, once. It implies no hydrostatic pressure head.
      </p>
      {offered.length === 0 ? <p data-testid="load-condition-use-no-contents">No condition in the condition sets states a contents density yet. Add one in Condition sets (for example the test contents), and name its set on the pipes.</p> : null}
      <div data-testid="load-condition-use-refused-exact-members">
        <p className="muted">{EXACT_OTHER_MEMBERS_TEXT}</p>
        <details><summary>Details</summary><p>{REFUSED_EXACT.code}: {REFUSED_EXACT.text}</p></details>
      </div>
      <button type="button" data-testid="load-condition-use-queue"
        {...disabledBy(queue.busy, [keepsRefused, "The stored use keeps members the engine refuses on this document; clear the use first (it removes the whole use), then choose the test contents again."], [!key && stored === undefined, "Choose the condition whose contents density the test uses."], [!key && stored !== undefined, "To stop using the test contents, clear the use; clearing removes the whole use, every member of it."], [unchanged, "The stored use is already this."])}
        onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, next))}>
        Check and queue test contents
      </button>
    </div>
  );
}

export function ConditionUseControl(props: EngineCheckedQueueProps & { loadCase: LoadCase | null }) {
  const { model, loadCase } = props;
  const stored = loadCase?.condition_use;
  const [draft, setDraft] = useState<UseDraft>(() => draftOf(stored));
  const queue = useEngineCheckedQueue(props);
  // A changed stored use starts the draft again from the record.
  useReseed([loadCase?.id ?? "", stored ?? null], () => setDraft(draftOf(stored)));
  // An engine outcome is shown only while the model it judged is the stored model: any change to the
  // model (an apply, an undo, a redo, a project opened) or another case drops it.
  const caseId = loadCase?.id ?? "";
  useEffect(() => { queue.reset(); }, [props.model, caseId]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!loadCase) return null;
  const pressureFree = isPressureFree(model);
  // "Retained as authored" is every stored member the control in its present mode does not edit, and
  // every member it edits whose stored value it cannot show: computed from what this mode edits.
  const edited = editedMembers(pressureFree, loadCase);
  const retained = retainedMembers(stored, edited, pressureFree);
  const keys = conditionKeys(model);
  const next = useFromDraft(draft, stored);
  const empty = Object.keys(next).length === 0;
  const unchanged = stored !== undefined && stableJson(next) === stableJson(stored);
  return (
    <section className="load-condition-use" aria-label="Conditions" data-testid="load-condition-use">
      <h3>Conditions of {loadCase.label || loadCase.id}</h3>
      <p data-testid="load-condition-use-current">
        {stored ? `Stored use: ${describeUse(stored)}.` : "This case uses no conditions."}
      </p>
      {!pressureFree ? (
        <ExactConditionUse {...props} loadCase={loadCase} queue={queue} keepsRefused={retained.length > 0} />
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
          <button type="button" data-testid="load-condition-use-queue"
            {...disabledBy(queue.busy, [empty, "Choose a temperature key or tick a mark; to stop using conditions, clear the use."], [unchanged, "The stored use is already this."])}
            onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, next))}>
            Check and queue condition use
          </button>
        </>
      )}
      {retained.length ? (
        <p data-testid="load-condition-use-retained">
          <strong>Retained as authored</strong> (not edited here, or stored as a value the engine refuses): {retained.map(([key, value]) => `${key}: ${JSON.stringify(value)}`).join("; ")}.
          {pressureFree ? " It is written back with the use, and the engine judges it by name." : ` ${EXACT_RETAINED_TEXT}`}
        </p>
      ) : null}
      <button type="button" data-testid="load-condition-use-clear" {...disabledBy(queue.busy, [stored === undefined, "This case uses no conditions."])}
        onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, null))}>
        Check and queue clear
      </button>
      <EngineFeedback error={queue.error} notice={queue.notice} diagnostics={queue.diagnostics} testId="load-condition-use" />
      <ConditionResolutionPreview model={model} caseId={loadCase.id} loadCase={loadCase} />
    </section>
  );
}

export function describeUse(use: ConditionUse): string {
  return Object.entries(use).map(([key, value]) => `${key} ${typeof value === "string" ? value : JSON.stringify(value)}`).join(", ") || "empty";
}

/** On a document with a pressure contract, what the preview does not return for a test case's
 * contents (`preview_operating_conditions` lists the pressure-free plan's cases only; the hydrostatic
 * contents resolution stays inside the solve), and where the person reads instead. */
export const TEST_CONTENTS_NOT_PREVIEWED = "The engine's condition preview does not return a hydrostatic test case's contents, so before a solve the desktop is not told which pipes take them. The model checks name a pipe that has no condition set, or whose set lacks the chosen condition or its density (What this test case still needs, under Hydrostatic test). After a solve, the Results page states the test contents the pipes took, from the result.";

/** The engine's resolution of the stored document for one case: the records the solve's
 * lowering appends (generated thermal ΔT, added weight) and the resolved wind-exposed pipes,
 * with the engine's findings naming this case. Read-only; nothing is computed here. On a document
 * with a pressure contract the preview lists no case's resolution: a test case's contents are said
 * not to be previewed, and "uses no conditions" is said only of a case that stores no use. */
export function ConditionResolutionPreview({ model, caseId, loadCase }: { model: PreviewModel; caseId: string; loadCase?: LoadCase | null }) {
  const [state, setState] = useState<{ model: PreviewModel; preview?: OperatingConditionPreview; error?: string } | null>(null);
  useEffect(() => {
    let active = true;
    previewOperatingConditions(model)
      .then((preview) => { if (active) setState({ model, preview }); })
      .catch((error: unknown) => { if (active) setState({ model, error: error instanceof Error ? error.message : String(error) }); });
    return () => { active = false; };
  }, [model]);
  const current = state?.model === model ? state : null;
  const preview = current?.preview;
  const resolvedCase = preview?.cases.find((item) => item.case_id === caseId);
  const findings = preview ? [...(preview.diagnostics ?? [])].filter((item) => (item.affected_refs ?? []).includes(caseId) || !(item.affected_refs ?? []).length || (item.affected_refs ?? []).includes("model")) : [];
  return (
    <section aria-label="Engine resolution preview" data-testid="condition-resolution-preview">
      <h4>Engine resolution (stored model)</h4>
      <p className="muted">The operation engine's own resolution of the stored conditions for this case. It states what the solve would generate; it does not say the model solves.</p>
      {!current ? <p role="status">Resolving through the engine…</p> : null}
      {current?.error ? <p role="alert" data-testid="condition-resolution-preview-error">The engine could not resolve the conditions: {current.error}</p> : null}
      {preview?.refusal ? <p role="alert" data-testid="condition-resolution-preview-refusal">The engine could not read this document: {preview.refusal}</p> : null}
      {preview && !preview.refusal ? (
        <>
          <p data-testid="condition-resolution-preview-status">{preview.resolved ? (isPressureFree(model) ? "Resolved by the engine." : "The engine's judgement of the stored conditions refuses nothing.") : "Not resolved: the engine refuses the conditions below."}</p>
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
          ) : preview.resolved && !isPressureFree(model) && loadCase?.test_condition !== undefined && typeof loadCase?.condition_use?.contents_density === "string" ? (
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
          ) : null}
        </>
      ) : null}
    </section>
  );
}
