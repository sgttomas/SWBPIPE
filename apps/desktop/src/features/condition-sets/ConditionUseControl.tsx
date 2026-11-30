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
import type { ConditionUse, Diagnostic, PreviewModel } from "../../types";
import { previewOperatingConditions, type OperatingConditionPreview } from "../../services/operatingConditionPreviewService";
import { disabledBy, stableJson, useReseed } from "../model-data/modelDataIntents";
import { NOT_USED_BY_SOLVE, conditionKeys, conditionUseIntent, isPressureFree } from "./conditionSetIntents";
import { EngineFeedback, QueueButton, admissionReason, useEngineAdmission, useEngineCheckedQueue, type EngineCheckedQueueProps } from "./engineCheckedQueue";
import { canonicalJsonString } from "../../services/hashService";
import { conditionMembersOffered } from "../load-cases/caseInputs";
import { casesOfFinding, findingFor } from "../load-cases/findingRoles";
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

/** The members the control edits in its present mode (`caseInputs.ts`, the predicate every sentence that
 * names Conditions also asks). */
export function editedMembers(model: PreviewModel, loadCase: LoadCase): ReadonlySet<string> {
  return conditionMembersOffered(model, loadCase.test_condition !== undefined);
}

/** "Retained as authored": every stored member the control in its present mode does not edit, and, on the
 * pressure-free form, every member it edits whose stored value it cannot show (that form writes it back
 * and the engine judges it). On a document with a pressure contract the member the control edits is its
 * own entry whatever its stored form: a stored contents key that is not a key is shown as stored and
 * replaced by choosing one, never retained. */
export function retainedMembers(stored: ConditionUse | undefined, edited: ReadonlySet<string>, pressureFree: boolean): Array<[string, unknown]> {
  const entries = Object.entries(stored ?? {});
  const unedited = entries.filter(([key]) => !edited.has(key));
  return pressureFree ? [...unedited, ...refusedUseMembers(stored)] : unedited;
}

/** Stored members the pressure-free form edits whose stored value it cannot show. */
function refusedUseMembers(stored: ConditionUse | undefined): Array<[string, unknown]> {
  const record = (stored ?? {}) as Record<string, unknown>;
  return Object.entries(record).filter(([key, value]) => key === "temperature" ? typeof value !== "string" : (key === "added_weight" || key === "wind_exposure") && value !== true);
}

const storedText = (value: unknown) => JSON.stringify(value) ?? String(value);
const isKey = (value: unknown): value is string => typeof value === "string" && value.trim() !== "";

/** The use a test case's form would queue: the stored use with the chosen contents key in place of the
 * stored one, every other member as stored. */
export function exactUseFromKey(stored: ConditionUse | undefined, key: string): ConditionUse {
  const use: Record<string, unknown> = stored ? JSON.parse(JSON.stringify(stored)) : {};
  if (key) use.contents_density = key; else delete use.contents_density;
  return use as ConditionUse;
}

/** The exact route's Conditions, by case: a test case chooses its contents; any other case is told
 * in words why it takes nothing from the sets. */
function ExactConditionUse(props: EngineCheckedQueueProps & { loadCase: LoadCase; queue: ReturnType<typeof useEngineCheckedQueue> }) {
  const { model, loadCase, queue } = props;
  const stored = loadCase.condition_use;
  const storedContents: unknown = (stored as Record<string, unknown> | undefined)?.contents_density;
  const storedKey = isKey(storedContents) ? storedContents : "";
  const test = loadCase.test_condition !== undefined;
  const [key, setKey] = useState(storedKey);
  // The draft belongs to one case, one stored use and one mode: clearing and marking the test again
  // starts it from the stored use.
  useReseed([loadCase.id, stored ?? null, test], () => setKey(storedKey));
  const next = exactUseFromKey(stored, key);
  const unchanged = stored !== undefined && stableJson(next) === stableJson(stored);
  // The engine is asked whether it admits the use this would queue; the action is disabled exactly when it would not.
  const candidate = test && key && !unchanged ? next : null;
  const admission = useEngineAdmission(model, candidate ? () => conditionUseIntent(canonicalJsonString, loadCase, candidate) : null, stableJson(candidate));
  if (!test) {
    return (
      <div data-testid="load-condition-use-refused-exact">
        <p role="note">{EXACT_NOT_A_TEST_TEXT}</p>
        <details><summary>Details</summary><p>{REFUSED_EXACT.code}: {REFUSED_EXACT.text}</p></details>
      </div>
    );
  }
  const offered = contentsConditionKeys(model);
  const kept = Object.keys(next).filter((member) => member !== "contents_density");
  return (
    <div data-testid="load-condition-use-test-contents">
      {storedContents !== undefined && !isKey(storedContents) ? (
        <p data-testid="load-condition-use-contents-stored">
          Stored contents key: {storedText(storedContents)}, which is not a condition key. Choose the condition whose contents density the test uses to replace it.
        </p>
      ) : null}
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
      <QueueButton testId="load-condition-use-queue"
        state={disabledBy(queue.busy,
          [!key && stored === undefined, "Choose the condition whose contents density the test uses."],
          [!key && stored !== undefined, "To stop using the test contents, clear the use; clearing removes the whole use, every member of it."],
          [unchanged, "The stored use is already this."],
          ...admissionReason(admission).map(([holds, reason]): [boolean, string] => [holds, kept.length && admission.state === "refused" ? `${reason} The use keeps ${kept.join(", ")}, which this form does not edit; Check and queue clear removes the whole use, every member of it, and the test contents are then chosen again.` : reason]))}
        onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, next))}>
        Check and queue test contents
      </QueueButton>
    </div>
  );
}

export function ConditionUseControl(props: EngineCheckedQueueProps & { loadCase: LoadCase | null }) {
  const { model, loadCase } = props;
  const stored = loadCase?.condition_use;
  const [draft, setDraft] = useState<UseDraft>(() => draftOf(stored));
  const queue = useEngineCheckedQueue(props);
  const pressureFree = isPressureFree(model);
  // The draft belongs to one case, one stored use and one mode of the control; the Loads page is formed
  // again for each document (LoadCaseManagerPanel), so no draft crosses a document.
  useReseed([loadCase?.id ?? "", stored ?? null, pressureFree], () => setDraft(draftOf(stored)));
  // An engine outcome is shown only while the model it judged is the stored model: any change to the
  // model (an apply, an undo, a redo) or another case drops it.
  const caseId = loadCase?.id ?? "";
  useEffect(() => { queue.reset(); }, [props.model, caseId]); // eslint-disable-line react-hooks/exhaustive-deps
  const preview = useConditionPreview(model);
  const next = useFromDraft(draft, stored);
  const empty = Object.keys(next).length === 0;
  const unchanged = stored !== undefined && stableJson(next) === stableJson(stored);
  // On the pressure-free form the engine is asked whether it admits the use this would queue.
  const candidate = loadCase && pressureFree && !empty && !unchanged ? next : null;
  const admission = useEngineAdmission(model, candidate && loadCase ? () => conditionUseIntent(canonicalJsonString, loadCase, candidate) : null, `${caseId}:${stableJson(candidate)}`);
  if (!loadCase) return null;
  const edited = editedMembers(model, loadCase);
  const retained = retainedMembers(stored, edited, pressureFree);
  const keys = conditionKeys(model);
  const judged = preview.preview ? previewFindings(preview.preview, model, loadCase.id) : null;
  return (
    <section className="load-condition-use" aria-label="Conditions" data-testid="load-condition-use">
      <h3>Conditions of {loadCase.label || loadCase.id}</h3>
      <p data-testid="load-condition-use-current">
        {stored ? `Stored use: ${describeUse(stored)}.` : "This case uses no conditions."}
      </p>
      {!pressureFree ? (
        <ExactConditionUse {...props} loadCase={loadCase} queue={queue} />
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
            state={disabledBy(queue.busy, [empty, "Choose a temperature key or tick a mark; to stop using conditions, clear the use."], [unchanged, "The stored use is already this."], ...admissionReason(admission))}
            onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, next))}>
            Check and queue condition use
          </QueueButton>
        </>
      )}
      {retained.length ? (
        <div data-testid="load-condition-use-retained">
          <p>
            <strong>Retained as authored</strong> ({pressureFree ? "not edited here, or stored as a value the engine refuses" : "not edited here"}): {retained.map(([key, value]) => `${key}: ${storedText(value)}`).join("; ")}.
            {pressureFree ? " It is written back with the use, and the engine judges it by name." : ` This form does not edit ${retained.length === 1 ? "this member" : "these members"} on this document. To remove ${retained.length === 1 ? "it" : "them"}, Check and queue clear removes the whole use, every member of it${edited.has("contents_density") ? "; then choose the test contents again" : ""}.`}
          </p>
          {!pressureFree ? (
            judged === null
              ? <p role="status" data-testid="load-condition-use-retained-judgement">The engine's judgement of the stored use is being read.</p>
              : judged.here.length
                ? <p data-testid="load-condition-use-retained-judgement">The engine's judgement of the stored use: {judged.here.map((item) => `${item.code}: ${item.message}`).join(" ")}</p>
                : <p data-testid="load-condition-use-retained-judgement">The engine's judgement of the stored use refuses nothing of this case.</p>
          ) : null}
        </div>
      ) : null}
      <QueueButton testId="load-condition-use-clear" state={disabledBy(queue.busy, [stored === undefined, "This case uses no conditions."])}
        onClick={() => void queue.submit((canonicalize) => conditionUseIntent(canonicalize, loadCase, null))}>
        Check and queue clear
      </QueueButton>
      <EngineFeedback error={queue.error} notice={queue.notice} diagnostics={queue.diagnostics} testId="load-condition-use" />
      <ConditionResolutionPreview model={model} caseId={loadCase.id} loadCase={loadCase} state={preview} />
    </section>
  );
}

export function describeUse(use: ConditionUse): string {
  return Object.entries(use).map(([key, value]) => `${key} ${typeof value === "string" ? value : JSON.stringify(value)}`).join(", ") || "empty";
}

/** On a document with a pressure contract, what the preview does not return for a test case's
 * contents (`preview_operating_conditions` lists the pressure-free plan's cases only; the hydrostatic
 * contents resolution stays inside the solve), and where the person reads instead (DEL-07-03 REQ-017). */
export const TEST_CONTENTS_NOT_PREVIEWED = "The engine's condition preview does not return a hydrostatic test case's contents, so before a solve the desktop is not told which pipes take them. The model checks name the pipes of a lookup that fails (What this test case still needs, under Hydrostatic test) and say nothing of one that succeeds. After a solve, the Results page states each condition, its set and its density with the number of pipes, not each pipe.";

type PreviewState = { model: PreviewModel; preview?: OperatingConditionPreview; error?: string } | null;

/** The engine's preview of the stored document, for the model as it stands. */
export function useConditionPreview(model: PreviewModel): { current: PreviewState; preview?: OperatingConditionPreview } {
  const [state, setState] = useState<PreviewState>(null);
  useEffect(() => {
    let active = true;
    previewOperatingConditions(model)
      .then((preview) => { if (active) setState({ model, preview }); })
      .catch((error: unknown) => { if (active) setState({ model, error: error instanceof Error ? error.message : String(error) }); });
    return () => { active = false; };
  }, [model]);
  const current = state?.model === model ? state : null;
  return { current, preview: current?.preview };
}

/** The preview's findings, read in the engine's roles (`findingRoles.ts`): those of this case and those of no
 * case (a set's, the document's), and the other cases the remaining findings belong to. */
export function previewFindings(preview: OperatingConditionPreview, model: PreviewModel, caseId: string) {
  const here: OperatingConditionPreview["diagnostics"] = [];
  const others = new Set<string>();
  for (const item of preview.diagnostics ?? []) {
    const found = findingFor(item as Diagnostic, caseId, model);
    if (found.kind !== "other") { here.push(item); continue; }
    const cases = casesOfFinding(item as Diagnostic, model);
    if (cases.length) cases.forEach((other) => others.add(other));
    else here.push(item);
  }
  return { here, others: [...others] };
}

/** The engine's resolution of the stored document for one case: the records the solve's
 * lowering appends (generated thermal ΔT, added weight) and the resolved wind-exposed pipes,
 * with the engine's findings for this case and for no case. Read-only; nothing is computed here. On a
 * document with a pressure contract the preview lists no case's resolution: a test case's contents are
 * said not to be previewed, and "uses no conditions" is said only of a case that stores no use. "Not
 * resolved" is said with what the engine refuses: findings below, or the other cases it names. */
export function ConditionResolutionPreview({ model, caseId, loadCase, state }: { model: PreviewModel; caseId: string; loadCase?: LoadCase | null; state?: ReturnType<typeof useConditionPreview> }) {
  const own = useConditionPreview(model);
  const { current, preview } = state ?? own;
  const resolvedCase = preview?.cases.find((item) => item.case_id === caseId);
  const judged = preview ? previewFindings(preview, model, caseId) : { here: [], others: [] };
  const findings = judged.here;
  const others = judged.others;
  const unresolved = findings.length
    ? `Not resolved: the engine refuses the conditions below.${others.length ? ` It also refuses conditions of ${others.length === 1 ? "case" : "cases"} ${others.join(", ")}.` : ""}`
    : others.length
      ? `Not resolved: the engine refuses conditions of ${others.length === 1 ? "case" : "cases"} ${others.join(", ")}; it refuses nothing of this case.`
      : "Not resolved: the engine states no finding.";
  return (
    <section aria-label="Engine resolution preview" data-testid="condition-resolution-preview">
      <h4>Engine resolution (stored model)</h4>
      <p className="muted">The operation engine's own resolution of the stored conditions for this case. It states what the solve would generate; it does not say the model solves.</p>
      {!current ? <p role="status">Resolving through the engine…</p> : null}
      {current?.error ? <p role="alert" data-testid="condition-resolution-preview-error">The engine could not resolve the conditions: {current.error}</p> : null}
      {preview?.refusal ? <p role="alert" data-testid="condition-resolution-preview-refusal">The engine could not read this document: {preview.refusal}</p> : null}
      {preview && !preview.refusal ? (
        <>
          <p data-testid="condition-resolution-preview-status">{preview.resolved ? (isPressureFree(model) ? "Resolved by the engine." : "The engine's judgement of the stored conditions refuses nothing.") : unresolved}</p>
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
          ) : preview.resolved && !isPressureFree(model) && loadCase?.test_condition !== undefined && isKey(loadCase?.condition_use?.contents_density) ? (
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
