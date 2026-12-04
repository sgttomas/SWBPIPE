// The Project page's Model settings (DEL-02-01 Design §3.8; DEL-04-06 Design
// model-topology-checks.md, "User control of the node-proximity tolerance"):
// the node-proximity tolerance of the near-duplicate node warning. It shows
// the effective value ("5 mm (default)" while unset), takes a length in a
// catalog length unit (the project's length unit first), and offers Reset to
// default, which removes the setting. Each edit is checked by the operation
// engine (validate-only) and, when it is not refused, queued for Review/Apply
// and undone like any other model edit; a refusal stays here by name.
//
// It also holds the pressure-free document's shear deformation in straight members
// (DEL-05-03 Design pf-timoshenko.md §1, §5 "Desktop"): included (Timoshenko, with
// the energy-matched annular factor) or not included (Euler–Bernoulli). Choosing
// either writes `model_settings.shear_model` as an explicit user set. New documents
// state Timoshenko; a document that states no choice reads as Euler–Bernoulli and
// says so. There is no reset: a stated choice is changed, never cleared. On a
// document with a pressure contract the control shows one line only: that document's
// beam theory is `pressure_contract.shear_model` (read by `documentShearModel`), set with
// its pressure profile (Loads › Analysis settings); no choice, Effective line or note speaks for it.
//
// On a document with a pressure contract it also holds Pressure elongation (Bourdon)
// (DEL-04-07): one switch, "Include pressure
// elongation". Switched on, a checklist "Operating load cases" of the document's load
// cases, preselected with those whose kind is "operating" and editable; queueing "on"
// needs at least one ticked case. Switching off queues clear_model_setting. While the
// member is absent a contextual note states the default and the earlier behaviour; while
// it is present a line names every pressurised case it does not include.
import { useHandOver } from "../workspace/handOvers";
import { SHEAR_MODEL_EXACT_NOTE } from "../../services/exactModelWords";
import { useEffect, useRef, useState } from "react";
import type { EditorOperationIntent, OperationOutcomeDiagnostic, PreviewModel } from "../../types";
import { canonicalJsonString, computeModelHash } from "../../services/hashService";
import { validateModelOperation } from "../../services/operationService";
import type { UnitCatalogRoute } from "../../services/unitCatalogService";
import { disabledBy, stableJson } from "../model-data/modelDataIntents";
import { PROJECT_UNIT_PRESETS, loadedUnitCatalog, projectUnitChoices } from "../project-units/projectUnitSelection";
import { storedProjectUnit } from "../project-units/projectUnitIntents";
import {
  DEFAULT_NODE_PROXIMITY_TOLERANCE,
  NODE_PROXIMITY_TOLERANCE_PATH,
  PRESSURE_ELONGATION_PATH,
  SHEAR_MODEL_PATH,
  authoredNodeProximityTolerance,
  authoredPressureElongationCases,
  authoredShearModel,
  clearNodeProximityToleranceIntent,
  clearPressureElongationIntent,
  effectiveNodeProximityTolerance,
  operatingKindLoadCaseIds,
  pressurisedCasesNotIncluded,
  setNodeProximityToleranceIntent,
  setPressureElongationIntent,
  setShearModelIntent,
  type Canonicalize,
  type SettingPath
} from "./modelSettingsIntents";
import { documentShearModel, SHEAR_MODEL_CHOICES, SHEAR_MODEL_LABEL, type ShearModel } from "../pressure-authoring/pressureContract";

/** The choices of shear deformation in straight members, in the order they are offered: the
 * pressure panel's selector and status line read the same constants, so the words cannot drift. */
export { SHEAR_MODEL_CHOICES, SHEAR_MODEL_LABEL };
/** The effective line of a document that states no choice: absence reads as Euler–Bernoulli. */
export const SHEAR_MODEL_UNSTATED = "Not included (Euler–Bernoulli). This document does not state a choice.";
export const SHEAR_MODEL_NOTE =
  "Applies to every straight member, tee leg, valve, flange or other rigid component, and geometry-only bend; realized arcs stay Euler–Bernoulli. The shear factor is the energy-matched one for an annular section, and Poisson's ratio is E/(2G) − 1 from each case's moduli, not an entered value.";
/** Where an exact-route document's beam theory is changed (words: exactModelWords). */
export { SHEAR_MODEL_EXACT_NOTE };
/** The one line a document with a pressure contract shows here: its theory as the contract states it (read by
 * `documentShearModel`), never the pressure-free setting, which such a document does not hold. */
export function shearModelExactLine(theory: ShearModel | null): string {
  const stated = theory === null ? "no admitted shear model is selected" : SHEAR_MODEL_CHOICES.find((choice) => choice.value === theory)!.label;
  return `${SHEAR_MODEL_LABEL}: ${stated}. ${SHEAR_MODEL_EXACT_NOTE}`;
}

export const PRESSURE_ELONGATION_OFF_NOTE =
  "Off (default). Pressure elongation is not included in any load case. Documents saved before this setting existed included it in every pressurised case; turn it on and name the operating cases to include it there.";
export const PRESSURE_ELONGATION_NONE_TICKED = "Tick at least one operating load case to include pressure elongation.";

/** A load case as the pressure-elongation control names it: its label and id, or its id. */
function caseName(loadCase: { id: string; label?: string }): string {
  const label = typeof loadCase.label === "string" ? loadCase.label.trim() : "";
  return label && label !== loadCase.id ? `${label} (${loadCase.id})` : loadCase.id;
}

type Feedback = { error: string; notice: string; diagnostics: OperationOutcomeDiagnostic[] };
const NO_FEEDBACK: Feedback = { error: "", notice: "", diagnostics: [] };

export type ModelSettingsSectionProps = {
  model: PreviewModel;
  queuedIntents?: EditorOperationIntent[];
  onQueueIntent: (intent: EditorOperationIntent) => void;
  operationBusy?: boolean;
  unitCatalogRoute?: UnitCatalogRoute | null;
  canonicalize?: Canonicalize;
};

/** The length units offered: the catalog's accepted length symbols when it is
 * loaded; otherwise the project's, the stored one, the default's and the
 * presets' (the engine still judges the unit). */
export function toleranceUnitChoices(model: PreviewModel, route: UnitCatalogRoute | null | undefined): string[] {
  const catalog = loadedUnitCatalog(route ?? null);
  const stored = authoredNodeProximityTolerance(model)?.unit;
  const storedLength = storedProjectUnit(model, "length");
  const projectLength = typeof storedLength === "string" ? storedLength : "";
  const known = catalog
    ? projectUnitChoices(catalog, "length")
    : [projectLength, DEFAULT_NODE_PROXIMITY_TOLERANCE.unit, ...PROJECT_UNIT_PRESETS.map((preset) => preset.units.length)];
  return [...new Set([...(stored ? [stored] : []), ...known].filter((symbol) => symbol.trim()))];
}

/** The unit a fresh entry starts in: the stored unit, else the project's length unit, else the default's. */
function initialUnit(model: PreviewModel): string {
  const stored = authoredNodeProximityTolerance(model)?.unit;
  const projectLength = storedProjectUnit(model, "length");
  return stored ?? (typeof projectLength === "string" && projectLength.trim() ? projectLength : DEFAULT_NODE_PROXIMITY_TOLERANCE.unit);
}

export function ModelSettingsSection(props: ModelSettingsSectionProps) {
  const { model } = props;
  const authored = authoredNodeProximityTolerance(model);
  const [valueText, setValueText] = useState(authored ? String(authored.value) : "");
  const [unit, setUnit] = useState(() => initialUnit(model));
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState<Record<SettingPath, Feedback>>({
    [NODE_PROXIMITY_TOLERANCE_PATH]: NO_FEEDBACK,
    [SHEAR_MODEL_PATH]: NO_FEEDBACK,
    [PRESSURE_ELONGATION_PATH]: NO_FEEDBACK
  });
  const { error, notice, diagnostics } = feedback[NODE_PROXIMITY_TOLERANCE_PATH];
  const shearFeedback = feedback[SHEAR_MODEL_PATH];
  const elongationFeedback = feedback[PRESSURE_ELONGATION_PATH];
  const authoredElongation = authoredPressureElongationCases(model);
  const [elongationOn, setElongationOn] = useState(authoredElongation !== null);
  const [ticked, setTicked] = useState<string[]>(() => authoredElongation ?? operatingKindLoadCaseIds(model));
  const latest = useRef(props);
  latest.current = props;
  const live = useRef(false);
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);
  // Re-seed the draft whenever the stored setting changes (apply, undo, redo, another document).
  const storedKey = stableJson(authored ?? null);
  const projectLength = storedProjectUnit(model, "length");
  useEffect(() => {
    setValueText(authored ? String(authored.value) : "");
    setUnit(initialUnit(model));
  }, [storedKey, model.project.id, projectLength]);
  // Re-seed the pressure-elongation draft whenever the stored setting changes.
  const elongationKey = stableJson(authoredElongation);
  useEffect(() => {
    setElongationOn(authoredElongation !== null);
    setTicked(authoredElongation ?? operatingKindLoadCaseIds(model));
  }, [elongationKey, model.project.id]);

  const choices = toleranceUnitChoices(model, props.unitCatalogRoute);
  const unitOptions = choices.includes(unit) ? choices : [unit, ...choices];
  const working = busy || Boolean(props.operationBusy);
  const unchanged = authored !== null && valueText.trim() === String(authored.value) && unit === authored.unit;
  const canonicalize = props.canonicalize ?? canonicalJsonString;
  const exactDocument = model.pressure_contract != null;
  const authoredShear = authoredShearModel(model);
  const effectiveShear = authoredShear === null
    ? SHEAR_MODEL_UNSTATED
    : SHEAR_MODEL_CHOICES.find((choice) => choice.value === authoredShear)?.label ?? authoredShear;

  const handOver = useHandOver();
  async function submit(build: (canonicalize: Canonicalize) => Promise<EditorOperationIntent>, path: SettingPath = NODE_PROXIMITY_TOLERANCE_PATH) {
    if (working) return;
    const captured = props;
    const report = (next: Partial<Feedback>) => setFeedback((all) => ({ ...all, [path]: { ...all[path], ...next } }));
    const setError = (text: string) => report({ error: text });
    const setNotice = (text: string) => report({ notice: text });
    const setDiagnostics = (items: OperationOutcomeDiagnostic[]) => report({ diagnostics: items });
    setBusy(true);
    report(NO_FEEDBACK);
    // Rule 2 (`useHandOver`): from the press until the change is queued or refused.
    return handOver(async (attempt) => {
      try {
        if (captured.queuedIntents?.some((queued) =>
          queued.target.object_type === "Project" && queued.change.field_path === path)) {
          throw new Error(path === SHEAR_MODEL_PATH
            ? "Review or remove the pending shear deformation change before queuing another."
            : path === PRESSURE_ELONGATION_PATH
              ? "Review or remove the pending pressure elongation change before queuing another."
              : "Review or remove the pending node-proximity tolerance change before queuing another.");
        }
        const intent = await build(canonicalize);
        const outcome = await validateModelOperation(captured.model, intent, await computeModelHash(captured.model));
        const current = latest.current;
        const why = attempt.stands();
        if (why) { attempt.notQueued(why); return; }
        if (current.model !== captured.model || current.queuedIntents !== captured.queuedIntents || current.operationBusy) {
          throw new Error("The model or pending changes changed. Review this draft and queue it again.");
        }
        const blocking = outcome.diagnostics.filter((item) => item.severity === "blocking");
        setDiagnostics(blocking);
        if (blocking.length) {
          setError(`${intent.change.field_label} was refused by the operation engine; nothing was queued.`);
          return;
        }
        attempt.within(() => current.onQueueIntent(intent));
        setNotice(`${intent.change.field_label} checked by the operation engine and queued for Review/Apply.`);
      } catch (caught) {
        attempt.notQueued(caught instanceof Error ? caught.message : String(caught), setError);
      } finally {
        if (live.current) setBusy(false);
      }
    });
  }

  const loadCases = model.load_cases ?? [];
  // The ticked cases in document order, so the written list does not depend on click order.
  const tickedInOrder = loadCases.map((loadCase) => loadCase.id).filter((id) => ticked.includes(id));
  const elongationUnchanged = authoredElongation !== null && stableJson(authoredElongation) === stableJson(tickedInOrder);
  const notIncluded = pressurisedCasesNotIncluded(model);

  function switchElongation(on: boolean) {
    if (on) {
      setElongationOn(true);
      return;
    }
    if (authoredElongation === null) {
      setElongationOn(false);
      setTicked(operatingKindLoadCaseIds(model));
      return;
    }
    void submit((canon) => clearPressureElongationIntent(canon, model), PRESSURE_ELONGATION_PATH);
  }

  function toggleCase(id: string, on: boolean) {
    setTicked((current) => (on ? [...current.filter((item) => item !== id), id] : current.filter((item) => item !== id)));
  }

  return (
    <section className="model-settings" aria-label="Model settings" data-testid="model-settings">
      <fieldset className="model-data-fieldset" data-testid="model-settings-node-proximity">
        <legend>Node-proximity tolerance</legend>
        <p data-testid="model-settings-node-proximity-effective">
          Effective: <strong>{effectiveNodeProximityTolerance(model)}</strong>
        </p>
        <p className="model-data-note">
          Unjoined nodes this close are reported as near duplicates before solving; no solved value changes.
        </p>
        <label>Tolerance
          <input
            aria-label="Node-proximity tolerance value"
            data-testid="model-settings-node-proximity-value"
            inputMode="decimal"
            placeholder={`${DEFAULT_NODE_PROXIMITY_TOLERANCE.value} ${DEFAULT_NODE_PROXIMITY_TOLERANCE.unit} (default)`}
            value={valueText}
            onChange={(event) => setValueText(event.target.value)}
          />
        </label>
        <label>Unit
          <select
            aria-label="Node-proximity tolerance unit"
            data-testid="model-settings-node-proximity-unit"
            value={unit}
            onChange={(event) => setUnit(event.target.value)}
          >
            {unitOptions.map((symbol) => <option key={symbol} value={symbol}>{symbol}</option>)}
          </select>
        </label>
        <div className="model-data-actions">
          <button
            type="button"
            data-testid="model-settings-node-proximity-queue"
            {...disabledBy(working, [!valueText.trim(), "Enter a tolerance."], [unchanged, "The tolerance is unchanged."])}
            onClick={() => void submit((canon) => setNodeProximityToleranceIntent(canon, model, valueText, unit))}
          >
            Queue tolerance
          </button>
          <button
            type="button"
            data-testid="model-settings-node-proximity-reset"
            {...disabledBy(working, [authored === null, "The 5 mm default already applies."])}
            onClick={() => void submit((canon) => clearNodeProximityToleranceIntent(canon, model))}
          >
            Reset to default
          </button>
        </div>
        {error ? <p role="alert" data-testid="model-settings-node-proximity-error">{error}</p> : null}
        {diagnostics.length ? (
          <ul aria-label="Operation engine diagnostics" data-testid="model-settings-node-proximity-diagnostics">
            {diagnostics.map((item) => (
              <li key={item.id} data-testid={`model-settings-node-proximity-diagnostic-${item.code}`}>
                {item.code}: {item.message}
              </li>
            ))}
          </ul>
        ) : null}
        {notice ? <p role="status" data-testid="model-settings-node-proximity-notice">{notice}</p> : null}
      </fieldset>
      <fieldset className="model-data-fieldset" data-testid="model-settings-shear-model">
        <legend>{SHEAR_MODEL_LABEL}</legend>
        {/* With a pressure contract only the contract's theory speaks: no Effective line, no note, no choices. */}
        {exactDocument ? <p className="model-data-note" data-testid="model-settings-shear-model-exact">{shearModelExactLine(documentShearModel(model))}</p> : (<>
        <p data-testid="model-settings-shear-model-effective">
          Effective: <strong>{effectiveShear}</strong>
        </p>
        <p className="model-data-note" data-testid="model-settings-shear-model-note">{SHEAR_MODEL_NOTE}</p>
        <div role="radiogroup" aria-label={SHEAR_MODEL_LABEL} className="model-settings-choices">
          {SHEAR_MODEL_CHOICES.map((choice) => (
            <label key={choice.value}>
              <input
                type="radio"
                name="model-settings-shear-model"
                value={choice.value}
                data-testid={`model-settings-shear-model-${choice.value}`}
                checked={authoredShear === choice.value}
                {...disabledBy(working, [exactDocument, SHEAR_MODEL_EXACT_NOTE], [authoredShear === choice.value, "This choice is already set."])}
                onChange={() => void submit((canon) => setShearModelIntent(canon, model, choice.value), SHEAR_MODEL_PATH)}
              />
              <span>{choice.label}</span>
            </label>
          ))}
        </div>
        </>)}
        {shearFeedback.error ? <p role="alert" data-testid="model-settings-shear-model-error">{shearFeedback.error}</p> : null}
        {shearFeedback.diagnostics.length ? (
          <ul aria-label="Operation engine diagnostics" data-testid="model-settings-shear-model-diagnostics">
            {shearFeedback.diagnostics.map((item) => (
              <li key={item.id} data-testid={`model-settings-shear-model-diagnostic-${item.code}`}>
                {item.code}: {item.message}
              </li>
            ))}
          </ul>
        ) : null}
        {shearFeedback.notice ? <p role="status" data-testid="model-settings-shear-model-notice">{shearFeedback.notice}</p> : null}
      </fieldset>
      {exactDocument ? (
        <fieldset className="model-data-fieldset" data-testid="model-settings-pressure-elongation">
          <legend>Pressure elongation (Bourdon)</legend>
          <label>
            <input
              type="checkbox"
              role="switch"
              aria-label="Include pressure elongation"
              data-testid="model-settings-pressure-elongation-switch"
              checked={elongationOn}
              aria-checked={elongationOn}
              {...disabledBy(working)}
              onChange={(event) => switchElongation(event.target.checked)}
            />
            Include pressure elongation
          </label>
          {authoredElongation === null ? (
            <p className="model-data-note" data-testid="model-settings-pressure-elongation-off-note">{PRESSURE_ELONGATION_OFF_NOTE}</p>
          ) : null}
          {elongationOn ? (
            <fieldset className="model-data-fieldset" data-testid="model-settings-pressure-elongation-cases">
              <legend>Operating load cases</legend>
              {loadCases.length === 0 ? <p className="model-data-note">This document has no load cases.</p> : null}
              {loadCases.map((loadCase) => (
                <label key={loadCase.id}>
                  <input
                    type="checkbox"
                    data-testid={`model-settings-pressure-elongation-case-${loadCase.id}`}
                    checked={ticked.includes(loadCase.id)}
                    disabled={working}
                    onChange={(event) => toggleCase(loadCase.id, event.target.checked)}
                  />
                  {caseName(loadCase)}
                </label>
              ))}
              {tickedInOrder.length === 0 ? (
                <p className="model-data-note" data-testid="model-settings-pressure-elongation-none-ticked">{PRESSURE_ELONGATION_NONE_TICKED}</p>
              ) : null}
              <div className="model-data-actions">
                <button
                  type="button"
                  data-testid="model-settings-pressure-elongation-queue"
                  {...disabledBy(working, [tickedInOrder.length === 0, PRESSURE_ELONGATION_NONE_TICKED], [elongationUnchanged, "These operating load cases are already set."])}
                  onClick={() => void submit((canon) => setPressureElongationIntent(canon, model, tickedInOrder), PRESSURE_ELONGATION_PATH)}
                >
                  Queue pressure elongation
                </button>
              </div>
            </fieldset>
          ) : null}
          {authoredElongation !== null && notIncluded.length ? (
            <p data-testid="model-settings-pressure-elongation-not-included">
              Not included: {notIncluded.map(caseName).join(", ")}
            </p>
          ) : null}
          {elongationFeedback.error ? <p role="alert" data-testid="model-settings-pressure-elongation-error">{elongationFeedback.error}</p> : null}
          {elongationFeedback.diagnostics.length ? (
            <ul aria-label="Operation engine diagnostics" data-testid="model-settings-pressure-elongation-diagnostics">
              {elongationFeedback.diagnostics.map((item) => (
                <li key={item.id} data-testid={`model-settings-pressure-elongation-diagnostic-${item.code}`}>
                  {item.code}: {item.message}
                </li>
              ))}
            </ul>
          ) : null}
          {elongationFeedback.notice ? <p role="status" data-testid="model-settings-pressure-elongation-notice">{elongationFeedback.notice}</p> : null}
        </fieldset>
      ) : null}
    </section>
  );
}
