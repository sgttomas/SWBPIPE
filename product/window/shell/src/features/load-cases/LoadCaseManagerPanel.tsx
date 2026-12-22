import type { OperationBatch } from "../../services/operationBatchService";
import { makeRichIntent } from "../rich-authoring/formSupport";
import { isExactPressureContract } from "../pressure-authoring/pressureContract";
import { CASE_NO_PRESSURE_SUMMARY, CASE_REGIONS_NOT_GIVEN_SUMMARY } from "../../services/exactModelWords";
import { PressureAuthoringPanel, PressureRegionsEditor, type QueueBatchResult } from "../pressure-authoring/PressureAuthoringPanel";
import { LoadReferenceStateInputs } from "./LoadReferenceStateInputs";
import { ConditionUseControl, describeUse } from "../condition-sets/ConditionUseControl";
import { HydrostaticTestControl, describeTestCondition } from "./HydrostaticTestControl";
import { isPressureFree } from "../condition-sets/conditionSetIntents";
import {
  OPERATING_DIFFERENCE_BASIS,
  OPERATING_DIFFERENCE_EXACT_REFUSAL,
  OPERATING_DIFFERENCE_SOLVE_NOTE,
  OPERATING_DIFFERENCE_TEMPLATE_LABEL,
  combinationDeclaredMembersText
} from "./operatingDifferenceTemplate";
import {
  defaultPrimitiveLoadDirection,
  loadRowDirection,
  optionalString,
  primitiveLoadCategoryFromValue,
  primitiveLoadDefaultUnit,
  primitiveLoadDefaultUnitChoice,
  primitiveLoadDirectionOptions,
  primitiveLoadDraftDimension,
  primitiveLoadUsesPipeTarget,
  primitiveLoadUsesSupportTarget,
  type PrimitiveLoadCategory
} from "./primitiveLoadVocabulary";
import { ChevronDown, ListPlus, Plus, Scale, Trash2 } from "lucide-react";
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import type { EditorOperationIntent, EntityRef, PreviewModel } from "../../types";
import {
  acceptedUnits,
  describeUnitBasis,
  loadUnitCatalog,
  unitEntryMatchesDimension,
  type UnitCatalogRoute
} from "../../services/unitCatalogService";
import { convertDisplayQuantities } from "../../services/displayQuantityService";
import { VirtualMultiTargetPicker, VirtualTargetPicker } from "../workspace/VirtualTargetPicker";
import { VirtualList } from "../workspace/VirtualList";
import { combinationTermOperand, type Combination, type CombinationTerm } from "./combinationOperands";
import {
  DIFFERENCE_BASIS_OPERAND_CODE,
  NONLINEAR_MECHANICS_TEXT,
  UNSIGNED_GATE_TEXT,
  UNSIGNED_ROW_TEXT,
  combinationOperandRefusal,
  constantEffortSupportIds,
  createCombinationIntent,
  isTermsBasis,
  isUnsignedBasis,
  moveTerm,
  nonlinearSupportIds,
  operationIdToken,
  resolveReference,
  resolvedReferenceText,
  retainedCombinationMembers,
  shadowedCombinationIds,
  termDraftText,
  termPayload,
  termsDraftProblem,
  type OperandKind,
  type TermDraft
} from "./combinationAuthoring";
import { SeismicTemplateSection } from "./SeismicTemplateSection";
import { SEISMIC_TEMPLATE_LABEL, SEISMIC_TEMPLATE_PROVENANCE } from "./seismicTemplate";
import { isLoadStateModel } from "./loadStateAuthoring";
import { CaseSectionList, CreateForm, More, basisLabel, categoryLabel, directionLabel, plural, shortRef, type CaseSection } from "./LoadsPageParts";
import {
  DELETE_REFERENCED_CODE,
  NUMBER_DISPLAY_ENGINE_ABSENT,
  NumberDisplayUnavailable,
  combinationDeleteBefore,
  combinationReferencePaths,
  combinationTermDeleteBefore,
  historicalCombinationDisplay,
  historicalTermDisplay,
  type Canonicalize
} from "./combinationDelete";
import { EngineFeedback, useEngineCheckedQueue } from "../condition-sets/engineCheckedQueue";
import { useOptionalProjectSessionGeneration } from "../workspace/WorkspaceSessionContext";
import { canonicalJsonString } from "../../services/hashService";

type LoadCase = PreviewModel["load_cases"][number];
type PrimitiveLoad = Record<string, unknown>;

type PrimitiveLoadView = {
  index: number;
  load: PrimitiveLoad;
  loadCase: LoadCase;
};

type CombinationTermView = {
  index: number;
  term: CombinationTerm;
  combination: Combination;
};

type LoadCaseDraft = {
  id: string;
  label: string;
  kind: string;
  status: string;
  provenance: string;
};

type PrimitiveLoadDraft = {
  loadCaseId: string;
  id: string;
  category: PrimitiveLoadCategory;
  targetNode: string;
  targetPipe: string;
  targetSupport: string;
  direction: string;
  magnitude: string;
  unit: string;
  /** "default": the unit follows the current project's default rule, recomputed on
   * every render; "user": an explicit choice, kept as entered. */
  unitSource: "default" | "user";
  provenance: string;
};

type CombinationTermDraft = {
  combinationId: string;
  /** The new term's typed operand: a load case or a combination. */
  operandKind: OperandKind;
  loadCaseId: string;
  combinationRef: string;
  factor: string;
  rationale: string;
};

// Closed basis set mirroring core/loads/load_case_algebra vocabulary; model document 0.9.0
// adds the unsigned bases.
const COMBINATION_BASIS_OPTIONS = ["mechanics", "result_state_subtraction", "range_envelope", "absolute_sum", "srss"] as const;
type CombinationBasis = (typeof COMBINATION_BASIS_OPTIONS)[number];

const COMBINATION_RANGE_MODES = ["min", "max", "min_abs", "max_abs"] as const;
const PRIMITIVE_CATEGORY_CHOICES = ["concentrated_force", "distributed_force", "concentrated_moment", "thermal", "imposed_displacement"] as const;
const DIMENSIONLESS_UNIT_VALIDATION_STATUS = "not_required_dimensionless";

type CombinationDraft = {
  id: string;
  label: string;
  basis: CombinationBasis;
  /** The terms of a mechanics, absolute_sum or srss combination, in authored order. */
  terms: TermDraft[];
  minuendId: string;
  subtrahendId: string;
  operandIds: string[];
  mode: string;
  provenance: string;
  rationale: string;
  /** The "Operating minus sustained difference" template: writes
   * `difference_basis` on a result-state subtraction, only when the person chooses it. */
  operatingDifference: boolean;
};

type UnitOption = {
  symbol: string;
  label: string;
};

type LoadMetadataField = "status" | "kind";

type LoadCaseManagerPanelProps = Parameters<typeof LoadCaseManagerPanelForDocument>[0];

/** The Loads page for the document the session holds. Every unqueued draft on the page, the panel's own
 * and each case section's, and every engine outcome shown beside one, belongs to one document: the page
 * is formed again whenever a project or model document is created or opened, so nothing typed or chosen
 * in one document stays on the page of another. Within a document, the Hydrostatic test section and the
 * Conditions control each reseed their draft when their case, its stored value or their mode changes, and
 * keep it across unrelated changes. */
export function LoadCaseManagerPanel(props: LoadCaseManagerPanelProps) {
  const generation = useOptionalProjectSessionGeneration();
  return <LoadCaseManagerPanelForDocument key={`document:${generation ?? "none"}`} {...props} />;
}

function LoadCaseManagerPanelForDocument({
  model,
  onQueueIntent,
  onSelect,
  selection,
  queuedIntents, operationBusy, preparationEpoch, getPreparationEpoch, onQueueBatch
}: {
  model: PreviewModel;
  onQueueIntent: (intent: EditorOperationIntent) => void;
  /** Queues one batch for review (the pressure panel's shear change with its activation). */
  onQueueBatch?: (batch: OperationBatch) => QueueBatchResult;
  onSelect: (selection: EntityRef) => void;
  selection: EntityRef;
  queuedIntents?: EditorOperationIntent[];
  operationBusy?: boolean;
  preparationEpoch?: number;
  getPreparationEpoch?: () => number;
}) {
  const primitiveLoads = useMemo(() => primitiveLoadViews(model), [model]);
  const combinationTerms = useMemo(() => combinationTermViews(model), [model]);
  const loadCaseOptions = useMemo(() => model.load_cases.map((loadCase) => ({ value: loadCase.id, label: loadCase.label || loadCase.id })), [model.load_cases]);
  const supportOptions = useMemo(() => model.supports.map((support) => ({ value: support.id, label: support.label || support.id, keywords: [support.node] })), [model.supports]);
  const pipeOptions = useMemo(() => model.pipe_segments.map((pipe) => ({ value: pipe.id, label: pipe.label || pipe.id, keywords: [pipe.from, pipe.to] })), [model.pipe_segments]);
  const nodeOptions = useMemo(() => model.nodes.map((node) => ({ value: node.id, label: node.label || node.id })), [model.nodes]);
  const combinationOptions = useMemo(() => (model.combinations ?? []).map((combination) => ({ value: combination.id, label: combination.label || combination.id })), [model.combinations]);
  // A bare reference (minuend, subtrahend, envelope operand) names a load case, or a
  // combination when no load case has the id; a combination whose id
  // a load case also has cannot be named this way and is listed as such, never offered.
  const shadowedCombinations = useMemo(() => shadowedCombinationIds(model), [model]);
  const referenceOptions = useMemo(() => [
    ...model.load_cases.map((loadCase) => ({ value: loadCase.id, label: `Load case: ${loadCase.label || loadCase.id}` })),
    ...(model.combinations ?? [])
      .filter((combination) => !shadowedCombinations.includes(combination.id))
      .map((combination) => ({ value: combination.id, label: `Combination: ${combination.label || combination.id}` }))
  ], [model.load_cases, model.combinations, shadowedCombinations]);
  const constantEffortSupports = useMemo(() => constantEffortSupportIds(model), [model]);
  const nonlinearSupports = useMemo(() => nonlinearSupportIds(model), [model]);
  const createLoadCaseLabelRef = useRef<HTMLInputElement>(null);
  const createCombinationLabelRef = useRef<HTMLInputElement>(null);
  const caseFormRef = useRef<HTMLDetailsElement>(null);
  const combinationFormRef = useRef<HTMLDetailsElement>(null);
  const templateFormRef = useRef<HTMLDetailsElement>(null);
  const templatesButtonRef = useRef<HTMLButtonElement>(null);
  // Which entity the editor column shows; it follows `selection`, and a row chosen here.
  const [pane, setPane] = useState<"case" | "combination">(selection.type === "combination" ? "combination" : "case");
  // Creation forms are shown only after their command is chosen.
  const [caseFormOpen, setCaseFormOpen] = useState(false);
  const [combinationFormOpen, setCombinationFormOpen] = useState(false);
  const [templateOpen, setTemplateOpen] = useState(false);
  const [templatesMenuOpen, setTemplatesMenuOpen] = useState(false);
  const [addLoadOpen, setAddLoadOpen] = useState(false);
  // The case a press in the pressure panel's open items selected: its Pressure section opens with it, and
  // each press opens it again (`request`), though the person closed it since, keeping its draft.
  const [pressureOpen, setPressureOpen] = useState<{ id: string; request: number } | null>(null);
  const [addTermOpen, setAddTermOpen] = useState(false);
  // The load row or term row whose edit is open in place.
  const [editingPrimitiveKey, setEditingPrimitiveKey] = useState<string | null>(null);
  const [editingTermKey, setEditingTermKey] = useState<string | null>(null);
  const [selectedPrimitiveKey, setSelectedPrimitiveKey] = useState(primitiveLoads[0] ? primitiveKey(primitiveLoads[0]) : "");
  const [selectedCombinationTermKey, setSelectedCombinationTermKey] = useState(
    combinationTerms[0] ? combinationTermKey(combinationTerms[0]) : ""
  );
  const selectedPrimitive =
    primitiveLoads.find((primitive) => primitiveKey(primitive) === selectedPrimitiveKey) ?? primitiveLoads[0] ?? null;
  const selectedCombinationTerm =
    combinationTerms.find((term) => combinationTermKey(term) === selectedCombinationTermKey) ?? combinationTerms[0] ?? null;
  const selectedCombination =
    (selection.type === "combination" ? model.combinations?.find((combination) => combination.id === selection.id) : null) ??
    selectedCombinationTerm?.combination ??
    model.combinations?.[0] ??
    null;
  const selectedLoadCase =
    (selection.type === "load" ? model.load_cases.find((loadCase) => loadCase.id === selection.id) : null) ??
    selectedPrimitive?.loadCase ??
    model.load_cases[0] ??
    null;
  const currentMagnitude = selectedPrimitive ? primitiveMagnitudeDisplay(selectedPrimitive.load) : "";
  const currentMagnitudeUnit = selectedPrimitive ? primitiveUnit(selectedPrimitive.load) : "";
  const [proposedMagnitude, setProposedMagnitude] = useState(currentMagnitude);
  const [proposedMagnitudeUnit, setProposedMagnitudeUnit] = useState(currentMagnitudeUnit);
  const [rationale, setRationale] = useState("user_entered_load_case_preview_change");
  const [primitiveDeleteRationale, setPrimitiveDeleteRationale] = useState("user_entered_primitive_load_delete_preview_change");
  const [metadataField, setMetadataField] = useState<LoadMetadataField>("status");
  const currentMetadataValue = selectedLoadCase ? loadCaseMetadataValue(selectedLoadCase, metadataField) : "";
  const [proposedMetadataValue, setProposedMetadataValue] = useState(currentMetadataValue);
  const [metadataRationale, setMetadataRationale] = useState("user_entered_load_case_metadata_preview_change");
  const [loadCaseDeleteRationale, setLoadCaseDeleteRationale] = useState(
    "user_entered_load_case_delete_preview_change"
  );
  const currentCombinationFactor = selectedCombinationTerm ? combinationTermFactorDisplay(selectedCombinationTerm.term) : "";
  const [proposedCombinationFactor, setProposedCombinationFactor] = useState(currentCombinationFactor);
  const [combinationRationale, setCombinationRationale] = useState("user_entered_combination_factor_preview_change");
  const [combinationDeleteRationale, setCombinationDeleteRationale] = useState("user_entered_combination_term_delete_preview_change");
  const currentCombinationBasis = selectedCombination?.basis ?? "";
  const [proposedCombinationBasis, setProposedCombinationBasis] = useState(currentCombinationBasis);
  const [combinationBasisRationale, setCombinationBasisRationale] = useState("user_entered_combination_basis_preview_change");
  const [combinationEntityDeleteRationale, setCombinationEntityDeleteRationale] = useState(
    "user_entered_combination_delete_preview_change"
  );
  const [combinationTermDraft, setCombinationTermDraft] = useState<CombinationTermDraft>(() => defaultCombinationTermDraft(model));
  const nextCombinationId = useMemo(() => nextCombinationIdentifier(model), [model]);
  const [combinationDraft, setCombinationDraft] = useState<CombinationDraft>(() =>
    defaultCombinationDraft(model, nextCombinationId)
  );
  const nextLoadCaseId = useMemo(() => nextLoadCaseIdentifier(model), [model]);
  const [loadCaseDraft, setLoadCaseDraft] = useState<LoadCaseDraft>(() => defaultLoadCaseDraft(nextLoadCaseId));
  const [primitiveLoadDraftState, setPrimitiveLoadDraft] = useState<PrimitiveLoadDraft>(() =>
    defaultPrimitiveLoadDraft(model, model.load_cases[0]?.id ?? "")
  );
  const [unitCatalogRoute, setUnitCatalogRoute] = useState<UnitCatalogRoute | null>(null);
  // The unit the Unit control shows, the Magnitude label names and the queue carries: one value
  // (primitiveUnitField). A default-sourced unit is never retained across a model, project-unit or
  // catalog change: it is the current rule's default.
  const createUnit = primitiveUnitField(model, primitiveLoadDraftState, unitCatalogRoute);
  const primitiveLoadDraft: PrimitiveLoadDraft = createUnit.draft;
  const primitiveUnitSymbol = primitiveLoadDraft.unit.trim();
  const primitiveDimensionId = primitiveLoadDraftDimension(primitiveLoadDraft.category, primitiveLoadDraft.direction);
  // Request identity also changes for A → B → A, so an earlier success for A
  // cannot enable queuing while its new validation request is pending.
  const primitiveUnitKey = useMemo(() => ({ unit: primitiveUnitSymbol, dimension: primitiveDimensionId }), [primitiveUnitSymbol, primitiveDimensionId]);
  const [primitiveUnitCheck, setPrimitiveUnitCheck] = useState<{ key: typeof primitiveUnitKey; valid: boolean; message: string } | null>(null);
  useEffect(() => {
    let active = true;
    convertDisplayQuantities([{ id: "primitive-unit", value: 1, from_unit: primitiveUnitSymbol, to_unit: primitiveUnitSymbol, dimension_id: primitiveDimensionId }])
      .then((results) => {
        if (!active) return;
        const result = results.find((item) => item.id === "primitive-unit");
        setPrimitiveUnitCheck({ key: primitiveUnitKey, valid: result?.status === "converted",
          message: result?.status === "unavailable" ? result.message : result?.status === "converted" ? "Unit dimension validated" : "Unit validation unavailable" });
      })
      .catch((error: unknown) => {
        if (active) setPrimitiveUnitCheck({ key: primitiveUnitKey, valid: false, message: `Unit validation unavailable: ${String(error)}` });
      });
    return () => { active = false; };
  }, [primitiveUnitSymbol, primitiveDimensionId, primitiveUnitKey]);
  const primitiveUnitReady = primitiveUnitCheck?.key === primitiveUnitKey && primitiveUnitCheck.valid;
  const primitiveUnitDiagnostic = primitiveUnitCheck?.key === primitiveUnitKey ? primitiveUnitCheck.message : "Validating unit dimension…";
  const changed = selectedPrimitive
    ? proposedMagnitude.trim() !== currentMagnitude || proposedMagnitudeUnit.trim() !== currentMagnitudeUnit
    : false;
  // The create form's rule: a finite, nonzero decimal magnitude.
  const parsedProposedMagnitude = parseFiniteNumber(proposedMagnitude);
  const proposedMagnitudeValid = parsedProposedMagnitude !== null && parsedProposedMagnitude !== 0;
  const intent =
    selectedPrimitive && changed && proposedMagnitudeValid
      ? buildLoadMagnitudeIntent({
          model,
          primitive: selectedPrimitive,
          proposedMagnitude: parsedProposedMagnitude,
          proposedUnit: proposedMagnitudeUnit,
          unitCatalogRoute,
          rationale
        })
      : null;
  const primitiveDeleteIntent =
    selectedPrimitive && primitiveDeleteRationale.trim()
      ? buildDeletePrimitiveLoadIntent({
          model,
          primitive: selectedPrimitive,
          unitCatalogRoute,
          rationale: primitiveDeleteRationale
        })
      : null;
  // The Value control's options always hold the value it would queue, so the control cannot show another option
  // (round one of #649): a proposal no case uses any more stays an option. Values are compared trimmed, so a stored
  // " draft " shown as "draft" is not offered as a change.
  const metadataSuggestions = loadMetadataOptions(model, metadataField, currentMetadataValue);
  const metadataValue = metadataSuggestions.find((value) => value === proposedMetadataValue.trim()) ?? proposedMetadataValue;
  const metadataOptions = metadataSuggestions.includes(metadataValue) ? metadataSuggestions : [metadataValue, ...metadataSuggestions];
  const metadataChanged = selectedLoadCase
    ? metadataValue.trim() !== "" && metadataValue.trim() !== currentMetadataValue.trim()
    : false;
  const metadataIntent =
    selectedLoadCase && metadataChanged
      ? buildLoadMetadataIntent({
          model,
          loadCase: selectedLoadCase,
          field: metadataField,
          proposedValue: metadataValue,
          rationale: metadataRationale
        })
      : null;
  const loadCaseDeleteIntent =
    selectedLoadCase && loadCaseDeleteRationale.trim()
      ? buildDeleteLoadCaseIntent({
          model,
          loadCase: selectedLoadCase,
          rationale: loadCaseDeleteRationale
        })
      : null;
  const combinationFactorChanged = selectedCombinationTerm
    ? proposedCombinationFactor.trim() !== "" && proposedCombinationFactor.trim() !== currentCombinationFactor
    : false;
  // The create forms' rule: a finite decimal factor; zero is a valid explicit term.
  const proposedCombinationFactorValid = parseFiniteNumber(proposedCombinationFactor) !== null;
  const combinationIntent =
    selectedCombinationTerm && combinationFactorChanged && proposedCombinationFactorValid
      ? buildCombinationFactorIntent({
          model,
          termView: selectedCombinationTerm,
          proposedFactor: proposedCombinationFactor,
          rationale: combinationRationale
        })
      : null;
  // Delete before-values come only from the stored record or term: the historical display
  // where the engine keeps it, otherwise the stored JSON's canonical form (computed by the
  // wasm engine, so shown once ready).
  const { before: termDeleteBefore, unavailable: termDeleteUnavailable } = useStoredBefore(selectedCombinationTerm?.term ?? null, historicalTermDisplay);
  const combinationDeleteIntent =
    selectedCombinationTerm && combinationDeleteRationale.trim() && termDeleteBefore !== null
      ? buildDeleteCombinationTermIntent({
          model,
          termView: selectedCombinationTerm,
          rationale: combinationDeleteRationale,
          before: termDeleteBefore
        })
      : null;
  const combinationBasisChanged = selectedCombination
    ? proposedCombinationBasis.trim() !== "" && proposedCombinationBasis.trim() !== currentCombinationBasis
    : false;
  const combinationBasisIntent =
    selectedCombination && combinationBasisChanged
      ? buildCombinationBasisIntent({
          model,
          combination: selectedCombination,
          proposedBasis: proposedCombinationBasis,
          rationale: combinationBasisRationale
      })
      : null;
  const { before: entityDeleteBefore, unavailable: entityDeleteUnavailable } = useStoredBefore(selectedCombination, historicalCombinationDisplay);
  const combinationEntityDeleteIntent =
    selectedCombination && combinationEntityDeleteRationale.trim() && entityDeleteBefore !== null
      ? buildDeleteCombinationIntent({
          model,
          combination: selectedCombination,
          rationale: combinationEntityDeleteRationale,
          before: entityDeleteBefore
        })
      : null;
  const queueProps = { model, queuedIntents, onQueueIntent, operationBusy, preparationEpoch, getPreparationEpoch };
  const entityDeleteQueue = useEngineCheckedQueue(queueProps, undefined, selectedCombination?.id);
  const termDeleteQueue = useEngineCheckedQueue(queueProps, undefined, selectedCombinationTerm ? combinationTermKey(selectedCombinationTerm) : undefined);
  const entityDeleteReferences = selectedCombination ? combinationReferencePaths(model, selectedCombination.id) : [];
  const createCombinationTermIntent = isCombinationTermDraftReady(model, combinationTermDraft)
    ? buildCreateCombinationTermIntent({
        model,
        draft: combinationTermDraft
      })
    : null;
  const createCombinationIntent = isCombinationDraftReady(model, combinationDraft)
    ? buildCreateCombinationIntent({
        model,
        draft: combinationDraft
      })
    : null;
  const createLoadCaseIntent = isLoadCaseDraftReady(model, loadCaseDraft)
    ? buildCreateLoadCaseIntent({
        model,
        draft: loadCaseDraft
      })
    : null;
  const createPrimitiveLoadIntent = createUnit.offered && primitiveUnitReady && isPrimitiveLoadDraftReady(model, primitiveLoadDraft)
    ? buildCreatePrimitiveLoadIntent({
        model,
        draft: primitiveLoadDraft,
        unitCatalogRoute
      })
    : null;
  const primitiveDraftDimension = createUnit.dimension;
  const primitiveDraftUnitBasis = describeUnitBasis(unitCatalogRoute, primitiveLoadDraft.unit, primitiveDraftDimension);
  const primitiveDraftUnitOptions = createUnit.options;
  // a composed default the catalog lacks leaves the unit unselected, and says why.
  const primitiveUnitNotice = primitiveLoadDraft.unit === "" ? createUnit.defaultNotice : null;
  const selectedPrimitiveUnitOptions = selectedPrimitive
    ? unitOptions(unitCatalogRoute, primitiveDimension(selectedPrimitive.load), currentMagnitudeUnit)
    : [];
  const selectedPrimitiveUnitBasis = selectedPrimitive
    ? describeUnitBasis(unitCatalogRoute, proposedMagnitudeUnit, primitiveDimension(selectedPrimitive.load))
    : null;

  useEffect(() => {
    if (!primitiveLoads.length) {
      setSelectedPrimitiveKey("");
      return;
    }
    if (!primitiveLoads.some((primitive) => primitiveKey(primitive) === selectedPrimitiveKey)) {
      setSelectedPrimitiveKey(primitiveKey(primitiveLoads[0]));
    }
  }, [primitiveLoads, selectedPrimitiveKey]);

  useEffect(() => {
    let active = true;
    loadUnitCatalog()
      .then((route) => {
        if (active) setUnitCatalogRoute(route);
      })
      .catch((error) => {
        if (!active) return;
        setUnitCatalogRoute({
          route: "unavailable_browser_preview",
          diagnostic: `UNIT-CATALOG-LOAD-FAILED: ${String(error)}`
        });
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    setProposedMagnitude(currentMagnitude);
    setProposedMagnitudeUnit(currentMagnitudeUnit);
    setRationale("user_entered_load_case_preview_change");
    setPrimitiveDeleteRationale("user_entered_primitive_load_delete_preview_change");
  }, [currentMagnitude, currentMagnitudeUnit, selectedPrimitiveKey]);

  useEffect(() => {
    setProposedMetadataValue(currentMetadataValue);
    setMetadataRationale("user_entered_load_case_metadata_preview_change");
    setLoadCaseDeleteRationale("user_entered_load_case_delete_preview_change");
  }, [currentMetadataValue, metadataField, selectedLoadCase?.id]);

  useEffect(() => {
    if (!combinationTerms.length) {
      setSelectedCombinationTermKey("");
      return;
    }
    if (!combinationTerms.some((term) => combinationTermKey(term) === selectedCombinationTermKey)) {
      setSelectedCombinationTermKey(combinationTermKey(combinationTerms[0]));
    }
  }, [combinationTerms, selectedCombinationTermKey]);

  useEffect(() => {
    setProposedCombinationFactor(currentCombinationFactor);
    setCombinationRationale("user_entered_combination_factor_preview_change");
    setCombinationDeleteRationale("user_entered_combination_term_delete_preview_change");
  }, [currentCombinationFactor, selectedCombinationTermKey]);

  useEffect(() => {
    setProposedCombinationBasis(currentCombinationBasis);
    setCombinationBasisRationale("user_entered_combination_basis_preview_change");
    setCombinationEntityDeleteRationale("user_entered_combination_delete_preview_change");
  }, [currentCombinationBasis, selectedCombination?.id]);

  useEffect(() => {
    setCombinationTermDraft((draft) => {
      const combinationId = model.combinations?.some((combination) => combination.id === draft.combinationId)
        ? draft.combinationId
        : selectedCombination?.id ?? model.combinations?.[0]?.id ?? "";
      // Nothing is proposed: a case that is no longer present is cleared, and so is the operand when the
      // combination it was chosen for is gone, as an explicit change of target clears it; the factor stays.
      const retargeted = combinationId !== draft.combinationId;
      const loadCaseId = !retargeted && model.load_cases.some((loadCase) => loadCase.id === draft.loadCaseId) ? draft.loadCaseId : "";
      const combinationRef = !retargeted && model.combinations?.some((combination) => combination.id === draft.combinationRef) ? draft.combinationRef : "";
      if (combinationId === draft.combinationId && loadCaseId === draft.loadCaseId && combinationRef === draft.combinationRef) return draft;
      return { ...draft, combinationId, loadCaseId, combinationRef };
    });
  }, [model, selectedCombination?.id]);

  useEffect(() => {
    setCombinationDraft((draft) => {
      const loadCaseExists = (ref: string) => model.load_cases.some((loadCase) => loadCase.id === ref);
      const id = draft.id.trim() && !model.combinations?.some((combination) => combination.id === draft.id.trim())
        ? draft.id
        : nextCombinationId;
      const combinationExists = (ref: string) => (model.combinations ?? []).some((combination) => combination.id === ref);
      // A term whose operand is no longer present is cleared, never retargeted; it keeps its kind.
      const referenceExists = (ref: string) => loadCaseExists(ref) || combinationExists(ref);
      const terms = draft.terms.map((term) =>
        term.ref === "" || (term.kind === "combination" ? combinationExists(term.ref) : loadCaseExists(term.ref)) ? term : { ...term, ref: "" }
      );
      const minuendId = referenceExists(draft.minuendId) ? draft.minuendId : "";
      const subtrahendId = referenceExists(draft.subtrahendId) ? draft.subtrahendId : "";
      const operandIds = draft.operandIds.filter(referenceExists);
      if (
        id === draft.id &&
        terms.every((term, index) => term === draft.terms[index]) &&
        minuendId === draft.minuendId &&
        subtrahendId === draft.subtrahendId &&
        operandIds.length === draft.operandIds.length
      ) {
        return draft;
      }
      return { ...draft, id, terms, minuendId, subtrahendId, operandIds };
    });
  }, [model, nextCombinationId]);

  useEffect(() => {
    // As the combination draft does: a model update that takes the drafted id re-proposes it.
    setLoadCaseDraft((draft) => {
      const id = draft.id.trim() && !model.load_cases.some((loadCase) => loadCase.id === draft.id.trim())
        ? draft.id
        : nextLoadCaseId;
      return id === draft.id ? draft : { ...draft, id };
    });
  }, [model, nextLoadCaseId]);

  useEffect(() => {
    // As the load-case draft does: a model update that takes the drafted id re-proposes it.
    setPrimitiveLoadDraft((draft) => {
      const id = draft.id.trim() && !primitiveLoadExists(model, draft.id.trim())
        ? draft.id
        : nextPrimitiveLoadIdentifier(model, draft.loadCaseId, draft.category);
      return id === draft.id ? draft : { ...draft, id };
    });
  }, [model]);

  function updateLoadCaseDraft(field: keyof LoadCaseDraft, value: string) {
    setLoadCaseDraft((draft) => ({ ...draft, [field]: value }));
  }

  function updatePrimitiveLoadDraft(field: keyof PrimitiveLoadDraft, value: string) {
    setPrimitiveLoadDraft((draft) => {
      // Picking the case already chosen is not a move: nothing changes (the picker calls back for it too).
      if (field === "loadCaseId" && value === draft.loadCaseId) return draft;
      const nextDraft = { ...draft, [field]: value } as PrimitiveLoadDraft;
      // Choosing the placeholder ("Choose a unit") is not a choice of no unit: the unit follows the project's default again.
      if (field === "unit") nextDraft.unitSource = value === "" ? "default" : "user";
      if (field === "category") nextDraft.category = primitiveLoadCategoryFromValue(value);
      // Another case moves the shown draft there: only its id follows the case, and the direction,
      // magnitude, unit and target stay as the person set them. Another category has its own
      // directions, so it alone sets the category's default direction.
      if (field === "category") nextDraft.direction = defaultPrimitiveLoadDirection(nextDraft.category);
      if (field === "loadCaseId" || field === "category") {
        nextDraft.id = nextPrimitiveLoadIdentifier(model, nextDraft.loadCaseId, nextDraft.category);
      }
      // A unit the person chose stays across a direction that keeps its dimension (global Y to global Z);
      // only a change of dimension (a category, or a translation to a rotation) returns it to the default.
      const dimensionChanged =
        primitiveLoadDraftDimension(draft.category, draft.direction) !== primitiveLoadDraftDimension(nextDraft.category, nextDraft.direction);
      if (field === "category" || (field === "direction" && dimensionChanged)) {
        nextDraft.unit = primitiveLoadDefaultUnit(model, nextDraft.category, nextDraft.direction, unitCatalogRoute);
        nextDraft.unitSource = "default";
      }
      return nextDraft;
    });
  }

  function updateCombinationTermDraft(field: keyof CombinationTermDraft, value: string) {
    setCombinationTermDraft((draft) => {
      // Picking the combination already chosen is not a new target: nothing changes.
      if (field === "combinationId" && value === draft.combinationId) return draft;
      const nextDraft = { ...draft, [field]: value } as CombinationTermDraft;
      if (field === "operandKind") nextDraft.operandKind = value === "combination" ? "combination" : "load_case";
      // A new target combination clears the chosen operand; nothing is proposed.
      if (field === "combinationId") {
        nextDraft.loadCaseId = "";
        nextDraft.combinationRef = "";
      }
      return nextDraft;
    });
  }

  function updateCombinationDraft(field: keyof CombinationDraft, value: string) {
    setCombinationDraft((draft) => {
      const nextDraft = { ...draft, [field]: value } as CombinationDraft;
      if (field === "basis") nextDraft.basis = combinationBasisFromValue(value);
      return nextDraft;
    });
  }

  /** Choosing the template clears both cases, so the person chooses which is which. */
  function updateCombinationDraftTemplate(operatingDifference: boolean) {
    setCombinationDraft((draft) => ({ ...draft, operatingDifference, ...(operatingDifference ? { minuendId: "", subtrahendId: "" } : {}) }));
  }

  function updateCombinationDraftTerm(index: number, patch: Partial<TermDraft>) {
    setCombinationDraft((draft) => ({
      ...draft,
      terms: draft.terms.map((term, position) => {
        if (position !== index) return term;
        const next = { ...term, ...patch };
        // Changing a term's kind clears its operand: the person chooses one of that kind.
        if (patch.kind !== undefined && patch.kind !== term.kind) next.ref = "";
        return next;
      })
    }));
  }

  function addCombinationDraftTerm() {
    setCombinationDraft((draft) => ({ ...draft, terms: [...draft.terms, { kind: "load_case", ref: "", factor: "" }] }));
  }

  function removeCombinationDraftTerm(index: number) {
    setCombinationDraft((draft) => ({ ...draft, terms: draft.terms.filter((_, position) => position !== index) }));
  }

  function moveCombinationDraftTerm(index: number, offset: -1 | 1) {
    setCombinationDraft((draft) => ({ ...draft, terms: moveTerm(draft.terms, index, offset) }));
  }

  function updateCombinationDraftOperands(operandIds: string[]) {
    setCombinationDraft((draft) => ({ ...draft, operandIds }));
  }

  useEffect(() => {
    if (selection.type === "load") setPane("case");
    else if (selection.type === "combination") setPane("combination");
  }, [selection.type, selection.id]);

  useEffect(() => {
    setAddLoadOpen(false);
    setEditingPrimitiveKey(null);
  }, [selectedLoadCase?.id]);

  useEffect(() => {
    setAddTermOpen(false);
    setEditingTermKey(null);
  }, [selectedCombination?.id]);

  function handleSelectPrimitive(primitive: PrimitiveLoadView) {
    setPane("case");
    setSelectedPrimitiveKey(primitiveKey(primitive));
    onSelect({ type: "load", id: primitive.loadCase.id });
  }

  function handleSelectLoadCase(loadCase: LoadCase) {
    setPane("case");
    onSelect({ type: "load", id: loadCase.id });
    const firstPrimitive = primitiveLoads.find((primitive) => primitive.loadCase.id === loadCase.id);
    if (firstPrimitive) setSelectedPrimitiveKey(primitiveKey(firstPrimitive));
  }

  function handleSelectCombinationTerm(termView: CombinationTermView) {
    setPane("combination");
    setSelectedCombinationTermKey(combinationTermKey(termView));
    onSelect({ type: "combination", id: termView.combination.id });
  }

  function handleSelectCombination(combination: Combination) {
    setPane("combination");
    onSelect({ type: "combination", id: combination.id });
    setCombinationTermDraft((draft) => (draft.combinationId === combination.id ? draft : {
      ...draft,
      combinationId: combination.id,
      loadCaseId: "",
      combinationRef: ""
    }));
  }

  const createLoadCaseStatus = createLoadCaseIntent
    ? null
    : loadCaseDraft.id.trim() && model.load_cases.some((loadCase) => loadCase.id === loadCaseDraft.id.trim())
      ? `id=${loadCaseDraft.id.trim()} already exists; no load case queued`
      : "complete id/label/kind/status/provenance to queue an empty load case";
  const createPrimitiveStatus = createPrimitiveLoadIntent || createUnit.notOfferedReason
    ? null
    : primitiveLoadDraft.id.trim() && primitiveLoadExists(model, primitiveLoadDraft.id.trim())
      ? `id=${primitiveLoadDraft.id.trim()} already exists; no primitive load queued`
      : primitiveUnitNotice ?? (!primitiveUnitReady ? primitiveUnitDiagnostic
      : "complete case/id/target/direction/nonzero magnitude/provenance to queue a primitive load");
  const createCombinationStatus = createCombinationIntent
    ? null
    : combinationDraft.id.trim() && model.combinations?.some((combination) => combination.id === combinationDraft.id.trim())
      ? `id=${combinationDraft.id.trim()} already exists; no combination queued`
      : combinationDraftHelpText(model, combinationDraft);
  const metadataStatus = metadataIntent ? null : `current=${currentMetadataValue}; no changed ${metadataField} queued`;
  const loadCaseDeleteStatus = loadCaseDeleteIntent ? null : "select a load case and provide rationale to queue deletion";
  const magnitudeStatus = intent
    ? null
    : changed && !proposedMagnitudeValid
      ? `current=${currentMagnitude} ${selectedPrimitive ? primitiveUnit(selectedPrimitive.load) : ""}; enter a finite nonzero magnitude; no changed magnitude queued`
      : `current=${currentMagnitude} ${selectedPrimitive ? primitiveUnit(selectedPrimitive.load) : ""}; no changed magnitude queued`;
  const primitiveDeleteStatus = primitiveDeleteIntent ? null : "select a primitive load and provide rationale to queue deletion";
  const createTermStatus = createCombinationTermIntent
    ? null
    : `select combination/load case and finite factor to queue a combination term${combinationTermDraftProblem(model, combinationTermDraft) ? `; ${combinationTermDraftProblem(model, combinationTermDraft)}` : ""}`;
  const basisStatus = combinationBasisIntent ? null : `current=${currentCombinationBasis}; no changed combination basis queued`;
  const entityDeleteStatus = combinationEntityDeleteIntent
    ? null
    : entityDeleteUnavailable
      ? NUMBER_DISPLAY_ENGINE_ABSENT
      : selectedCombination && combinationEntityDeleteRationale.trim()
        ? "computing the stored record's canonical JSON for the delete's before value"
        : "select a combination and provide rationale to queue deletion";
  const factorStatus = combinationIntent
    ? null
    : combinationFactorChanged && !proposedCombinationFactorValid
      ? `current=${currentCombinationFactor}; enter a finite factor; no changed combination factor queued`
      : `current=${currentCombinationFactor}; no changed combination factor queued`;
  const termDeleteStatus = combinationDeleteIntent
    ? null
    : termDeleteUnavailable
      ? NUMBER_DISPLAY_ENGINE_ABSENT
      : selectedCombinationTerm && combinationDeleteRationale.trim()
        ? "computing the stored term's canonical JSON for the delete's before value"
        : "select a combination term and provide rationale to queue deletion";

  const showCombination = pane === "combination" && selectedCombination !== null;
  const caseLoads = selectedLoadCase ? primitiveLoads.filter((primitive) => primitive.loadCase.id === selectedLoadCase.id) : [];
  const editingPrimitive = selectedPrimitive && editingPrimitiveKey === primitiveKey(selectedPrimitive) && selectedPrimitive.loadCase.id === selectedLoadCase?.id
    ? selectedPrimitive
    : null;
  const shownTerms = selectedCombination ? combinationTerms.filter((term) => term.combination.id === selectedCombination.id) : [];
  const editingTerm = selectedCombinationTerm && editingTermKey === combinationTermKey(selectedCombinationTerm) && selectedCombinationTerm.combination.id === selectedCombination?.id
    ? selectedCombinationTerm
    : null;
  const canAddTerm = Boolean(model.combinations?.length && model.load_cases.length);
  // The operands Add term does not offer for its target, each with the reason, for the operand kind chosen.
  const termOperandRefusals = (combinationTermDraft.operandKind === "combination"
    ? combinationOptions.map((option) => ({ ...option, reason: combinationTermOperandRefusal(model, combinationTermDraft.combinationId, option.value) }))
    : loadCaseOptions.map((option) => ({ ...option, reason: combinationTermLoadCaseRefusal(model, combinationTermDraft.combinationId, option.value) }))
  ).filter((item): item is typeof item & { reason: string } => item.reason !== null);

  function openCreateLoadCase() {
    setCaseFormOpen(true);
    if (caseFormRef.current) caseFormRef.current.open = true;
    createLoadCaseLabelRef.current?.focus();
    caseFormRef.current?.scrollIntoView?.({ block: "nearest" });
  }

  function openCreateCombination(template?: "operating-difference") {
    if (template === "operating-difference") {
      updateCombinationDraft("basis", "result_state_subtraction");
      if (isPressureFree(model)) updateCombinationDraftTemplate(true);
    }
    setCombinationFormOpen(true);
    if (combinationFormRef.current) combinationFormRef.current.open = true;
    createCombinationLabelRef.current?.focus();
    combinationFormRef.current?.scrollIntoView?.({ block: "nearest" });
  }

  function openSeismicTemplate() {
    setTemplateOpen(true);
    if (templateFormRef.current) templateFormRef.current.open = true;
    templateFormRef.current?.scrollIntoView?.({ block: "nearest" });
  }

  // Add load's draft belongs to the case it was opened under: opened under another case, it starts an empty
  // draft for that case, so nothing typed for one case can be queued on another.
  function openAddLoad(open: boolean) {
    setAddLoadOpen(open);
    if (open && selectedLoadCase && primitiveLoadDraft.loadCaseId !== selectedLoadCase.id) setPrimitiveLoadDraft(defaultPrimitiveLoadDraft(model, selectedLoadCase.id));
  }

  function openAddTerm(open: boolean) {
    setAddTermOpen(open);
    if (open && selectedCombination && combinationTermDraft.combinationId !== selectedCombination.id) updateCombinationTermDraft("combinationId", selectedCombination.id);
  }

  function choosePrimitiveRow(primitive: PrimitiveLoadView) {
    const key = primitiveKey(primitive);
    if (editingPrimitiveKey === key && selectedPrimitive && primitiveKey(selectedPrimitive) === key) {
      setEditingPrimitiveKey(null);
      return;
    }
    handleSelectPrimitive(primitive);
    setEditingPrimitiveKey(key);
  }

  function chooseTermRow(termView: CombinationTermView) {
    const key = combinationTermKey(termView);
    if (editingTermKey === key && selectedCombinationTerm && combinationTermKey(selectedCombinationTerm) === key) {
      setEditingTermKey(null);
      return;
    }
    handleSelectCombinationTerm(termView);
    setEditingTermKey(key);
  }

  const caseSections: CaseSection[] = selectedLoadCase ? [
    {
      id: "case",
      title: "Case",
      render: () => (
        <>
          <div className="loads-fields loads-fields-inline load-metadata-controls">
            <label>
              <span>Change</span>
              <select
                aria-label="Load case metadata field"
                data-testid="load-manager-metadata-field"
                onChange={(event) => setMetadataField(event.target.value as LoadMetadataField)}
                value={metadataField}
              >
                <option value="status">Status</option>
                <option value="kind">Kind</option>
              </select>
            </label>
            <label>
              <span>To</span>
              <select
                aria-label="Load case metadata value"
                data-testid="load-manager-metadata-value"
                onChange={(event) => setProposedMetadataValue(event.target.value)}
                value={metadataValue}
              >
                {metadataOptions.map((value) => (
                  <option key={value} value={value}>
                    {metadataOptionLabel(value)}
                  </option>
                ))}
              </select>
            </label>
            <button
              data-testid="queue-load-metadata-intent"
              disabled={!metadataIntent}
              onClick={() => metadataIntent && onQueueIntent(metadataIntent)}
              title="Queue load-case metadata operation"
              type="button"
            >
              Queue change
            </button>
            <button
              className="loads-danger-button"
              data-testid="queue-delete-load-case-intent"
              disabled={!loadCaseDeleteIntent}
              onClick={() => loadCaseDeleteIntent && onQueueIntent(loadCaseDeleteIntent)}
              title="Queue load-case delete operation"
              type="button"
            >
              <Trash2 size={14} aria-hidden="true" />
              Queue delete case
            </button>
          </div>
          {metadataStatus ? <p className="loads-status" data-testid="load-manager-metadata-preview">{metadataStatus}</p> : null}
          {loadCaseDeleteStatus ? <p className="loads-status" data-testid="load-manager-load-case-delete-preview">{loadCaseDeleteStatus}</p> : null}
          <More testId="load-manager-case-more">
            <label>
              <span>Change rationale</span>
              <input
                aria-label="Load case metadata rationale"
                data-testid="load-manager-metadata-rationale"
                onChange={(event) => setMetadataRationale(event.target.value)}
                value={metadataRationale}
              />
            </label>
            <label>
              <span>Delete rationale</span>
              <input
                aria-label="Load case delete rationale"
                data-testid="load-manager-load-case-delete-rationale"
                onChange={(event) => setLoadCaseDeleteRationale(event.target.value)}
                value={loadCaseDeleteRationale}
              />
            </label>
          </More>
        </>
      )
    },
    {
      id: "loads",
      title: "Loads",
      actions: (
        <button type="button" data-testid="load-manager-add-load" aria-expanded={addLoadOpen} onClick={() => openAddLoad(!addLoadOpen)}>
          <Plus size={14} aria-hidden="true" />
          Add load
        </button>
      ),
      render: () => (
        <>
          {caseLoads.length ? (
            <table className="loads-table" data-testid="load-case-manager-primitives">
              <thead>
                <tr>
                  <th scope="col">Type</th>
                  <th scope="col">Applied to</th>
                  <th scope="col">Direction</th>
                  <th scope="col" className="loads-number">Value</th>
                  <th scope="col">Unit</th>
                </tr>
              </thead>
              <tbody>
                {caseLoads.map((primitive) => {
                  const key = primitiveKey(primitive);
                  const open = editingPrimitive !== null && primitiveKey(editingPrimitive) === key;
                  return (
                    <Fragment key={key}>
                      <tr className={open ? "loads-row open" : "loads-row"} onClick={(event) => { if (!(event.target as HTMLElement).closest("button")) choosePrimitiveRow(primitive); }}>
                        <td>
                          <button
                            type="button"
                            className="loads-row-button"
                            aria-expanded={open}
                            aria-controls={open ? "load-manager-primitive-editor" : undefined}
                            data-testid={`load-manager-primitive-${primitiveId(primitive.load)}`}
                            title={primitiveId(primitive.load)}
                            onClick={() => choosePrimitiveRow(primitive)}
                          >
                            {categoryLabel(primitiveCategory(primitive.load))}
                          </button>
                        </td>
                        <td>{primitiveTargetLabel(primitive.load)}</td>
                        <td>{loadRowDirection(primitive.load.dimension, directionLabel(primitiveDirection(primitive.load)))}</td>
                        <td className="loads-number">{primitiveMagnitudeDisplay(primitive.load)}</td>
                        <td>{primitiveUnit(primitive.load)}</td>
                      </tr>
                      {open && selectedPrimitive ? (
                        <tr className="loads-row-editor">
                          <td colSpan={5}>
                            <section id="load-manager-primitive-editor" className="loads-inline-editor" aria-label="Primitive load magnitude editor" data-testid="load-manager-selected-primitive">
                              <p className="loads-ref">{primitiveId(selectedPrimitive.load)}</p>
                              <div className="loads-fields loads-fields-inline">
                                <label>
                                  <span>Magnitude ({selectedPrimitiveUnitBasis?.label ?? currentMagnitudeUnit})</span>
                                  <input
                                    aria-label="Primitive load magnitude"
                                    data-testid="load-manager-magnitude-value"
                                    inputMode="decimal"
                                    onChange={(event) => setProposedMagnitude(event.target.value)}
                                    value={proposedMagnitude}
                                  />
                                </label>
                                <label>
                                  <span>Unit</span>
                                  <select
                                    aria-label="Selected primitive load unit"
                                    data-testid="load-manager-magnitude-unit"
                                    onChange={(event) => setProposedMagnitudeUnit(event.target.value)}
                                    value={proposedMagnitudeUnit}
                                  >
                                    {selectedPrimitiveUnitOptions.map((option) => (
                                      <option key={option.symbol} value={option.symbol}>
                                        {option.label}
                                      </option>
                                    ))}
                                  </select>
                                </label>
                                <button
                                  data-testid="queue-load-magnitude-intent"
                                  disabled={!intent}
                                  onClick={() => intent && onQueueIntent(intent)}
                                  title="Queue load-magnitude operation"
                                  type="button"
                                >
                                  Queue magnitude
                                </button>
                                <button
                                  className="loads-danger-button"
                                  data-testid="queue-delete-primitive-load-intent"
                                  disabled={!primitiveDeleteIntent}
                                  onClick={() => primitiveDeleteIntent && onQueueIntent(primitiveDeleteIntent)}
                                  title="Queue primitive-load delete operation"
                                  type="button"
                                >
                                  <Trash2 size={14} aria-hidden="true" />
                                  Queue delete
                                </button>
                              </div>
                              {magnitudeStatus ? <p className="loads-status" data-testid="load-manager-edit-preview">{magnitudeStatus}</p> : null}
                              {primitiveDeleteStatus ? <p className="loads-status" data-testid="load-manager-primitive-delete-preview">{primitiveDeleteStatus}</p> : null}
                              <More testId="load-manager-primitive-more">
                                <label>
                                  <span>Rationale</span>
                                  <input
                                    aria-label="Load case edit rationale"
                                    data-testid="load-manager-rationale"
                                    onChange={(event) => setRationale(event.target.value)}
                                    value={rationale}
                                  />
                                </label>
                                <label>
                                  <span>Delete rationale</span>
                                  <input
                                    aria-label="Primitive load delete rationale"
                                    data-testid="load-manager-primitive-delete-rationale"
                                    onChange={(event) => setPrimitiveDeleteRationale(event.target.value)}
                                    value={primitiveDeleteRationale}
                                  />
                                </label>
                              </More>
                            </section>
                          </td>
                        </tr>
                      ) : null}
                    </Fragment>
                  );
                })}
              </tbody>
            </table>
          ) : (
            <p className="muted" data-testid="load-case-manager-empty">No loads in this case.</p>
          )}
          <CreateForm open={addLoadOpen} onOpenChange={openAddLoad} title="Add load" testId="load-manager-add-load-form" cancelTestId="load-manager-add-load-cancel">
            <section className="primitive-load-create-editor" aria-label="Create primitive load">
              <div className="loads-fields">
                <label>
                  <span>Type</span>
                  <select
                    aria-label="Primitive load category"
                    data-testid="load-manager-create-primitive-category"
                    onChange={(event) => updatePrimitiveLoadDraft("category", event.target.value)}
                    value={primitiveLoadDraft.category}
                  >
                    {PRIMITIVE_CATEGORY_CHOICES.map((category) => (
                      <option key={category} value={category}>{categoryLabel(category)}</option>
                    ))}
                  </select>
                </label>
                {/* A temperature has no direction: no choice is offered, and the draft keeps the
                    schema-required default (global_z) that a category change sets. */}
                {primitiveLoadDraft.category !== "thermal" ? (
                <label>
                  <span>Direction</span>
                  <select
                    aria-label="Primitive load direction"
                    data-testid="load-manager-create-primitive-direction"
                    onChange={(event) => updatePrimitiveLoadDraft("direction", event.target.value)}
                    value={primitiveLoadDraft.direction}
                  >
                    {primitiveLoadDirectionOptions(primitiveLoadDraft.category).map((direction) => (
                      <option key={direction} value={direction}>
                        {directionLabel(direction)}
                      </option>
                    ))}
                  </select>
                </label>
                ) : null}
                <label>
                  <span>Magnitude ({primitiveDraftUnitBasis.label})</span>
                  <input
                    aria-label="Primitive load magnitude"
                    data-testid="load-manager-create-primitive-magnitude"
                    inputMode="decimal"
                    onChange={(event) => updatePrimitiveLoadDraft("magnitude", event.target.value)}
                    value={primitiveLoadDraft.magnitude}
                  />
                </label>
                <label>
                  <span>Unit</span>
                  <select
                    aria-label="Primitive load unit"
                    data-testid="load-manager-create-primitive-unit"
                    onChange={(event) => updatePrimitiveLoadDraft("unit", event.target.value)}
                    value={primitiveLoadDraft.unit}
                  >
                    {primitiveDraftUnitOptions.map((option) => (
                      <option key={option.symbol} value={option.symbol}>
                        {option.label}
                      </option>
                    ))}
                  </select>
                  {primitiveUnitNotice ? <span className="loads-status" data-testid="load-manager-create-primitive-unit-notice">{primitiveUnitNotice}</span> : null}
                </label>
              </div>
              <div className="loads-picker">
                {primitiveLoadUsesSupportTarget(primitiveLoadDraft.category) ? (
                  <VirtualTargetPicker label="Primitive support target" testId="load-manager-create-primitive-support" options={supportOptions} value={primitiveLoadDraft.targetSupport} onChange={(value) => updatePrimitiveLoadDraft("targetSupport", value)} />
                ) : primitiveLoadUsesPipeTarget(primitiveLoadDraft.category) ? (
                  <VirtualTargetPicker label="Primitive element target pipe" testId="load-manager-create-primitive-pipe" options={pipeOptions} value={primitiveLoadDraft.targetPipe} onChange={(value) => updatePrimitiveLoadDraft("targetPipe", value)} />
                ) : (
                  <VirtualTargetPicker label="Concentrated force target node" testId="load-manager-create-primitive-node" options={nodeOptions} value={primitiveLoadDraft.targetNode} onChange={(value) => updatePrimitiveLoadDraft("targetNode", value)} />
                )}
              </div>
              {createPrimitiveStatus ? <p className="loads-status" data-testid="load-manager-create-primitive-preview">{createPrimitiveStatus}</p> : null}
              <More testId="load-manager-create-primitive-more">
                <div className="loads-picker">
                  <VirtualTargetPicker label="Primitive load case" testId="load-manager-create-primitive-load-case" options={loadCaseOptions} value={primitiveLoadDraft.loadCaseId} onChange={(value) => updatePrimitiveLoadDraft("loadCaseId", value)} />
                </div>
                <label>
                  <span>ID</span>
                  <input
                    aria-label="New primitive load id"
                    data-testid="load-manager-create-primitive-id"
                    onChange={(event) => updatePrimitiveLoadDraft("id", event.target.value)}
                    value={primitiveLoadDraft.id}
                  />
                </label>
                <label>
                  <span>Provenance</span>
                  <input
                    aria-label="Primitive load provenance"
                    data-testid="load-manager-create-primitive-provenance"
                    onChange={(event) => updatePrimitiveLoadDraft("provenance", event.target.value)}
                    value={primitiveLoadDraft.provenance}
                  />
                </label>
              </More>
              <div className="loads-form-actions">
                <button
                  className="loads-primary-button"
                  data-testid="queue-create-primitive-intent"
                  disabled={!createPrimitiveLoadIntent}
                  onClick={() => {
                    if (!createPrimitiveLoadIntent) return;
                    onQueueIntent(createPrimitiveLoadIntent);
                    setAddLoadOpen(false);
                  }}
                  title="Queue primitive load operation"
                  aria-describedby={createUnit.notOfferedReason ? "queue-create-primitive-intent-reason" : undefined}
                  type="button"
                >
                  <ListPlus size={14} aria-hidden="true" />
                  Queue load
                </button>
              </div>
              {createUnit.notOfferedReason ? (
                <p className="muted queue-disabled-reason" id="queue-create-primitive-intent-reason" data-testid="queue-create-primitive-intent-reason">{createUnit.notOfferedReason}</p>
              ) : null}
            </section>
          </CreateForm>
        </>
      )
    },
    {
      id: "pressure",
      title: "Pressure",
      summary: pressureSummary(selectedLoadCase),
      hasContent: (selectedLoadCase.pressure_regions?.length ?? 0) > 0 || pressureOpen?.id === selectedLoadCase.id,
      openRequest: pressureOpen?.id === selectedLoadCase.id ? pressureOpen.request : undefined,
      render: () => (
        <PressureRegionsEditor model={model} selection={selection} queuedIntents={queuedIntents} operationBusy={operationBusy} preparationEpoch={preparationEpoch} getPreparationEpoch={getPreparationEpoch} onQueueIntent={onQueueIntent} loadCase={selectedLoadCase} />
      )
    },
    {
      id: "hydrostatic-test",
      title: "Hydrostatic test",
      summary: describeTestCondition(selectedLoadCase.test_condition),
      hasContent: selectedLoadCase.test_condition !== undefined,
      render: () => (
        <HydrostaticTestControl model={model} queuedIntents={queuedIntents} operationBusy={operationBusy} preparationEpoch={preparationEpoch} getPreparationEpoch={getPreparationEpoch} onQueueIntent={onQueueIntent} loadCase={selectedLoadCase} />
      )
    },
    {
      id: "conditions",
      title: "Conditions",
      summary: describeUse(selectedLoadCase.condition_use),
      hasContent: selectedLoadCase.condition_use !== undefined,
      render: () => (
        <ConditionUseControl model={model} queuedIntents={queuedIntents} operationBusy={operationBusy} preparationEpoch={preparationEpoch} getPreparationEpoch={getPreparationEpoch} onQueueIntent={onQueueIntent} loadCase={selectedLoadCase} />
      )
    },
    {
      id: "reference-state",
      title: "Reference state",
      summary: referenceStateSummary(model, selectedLoadCase),
      hasContent: selectedLoadCase.analysis_state !== undefined && selectedLoadCase.analysis_state !== null,
      render: () => (
        <LoadReferenceStateInputs model={model} selection={selection} queuedIntents={queuedIntents} operationBusy={operationBusy} preparationEpoch={preparationEpoch} getPreparationEpoch={getPreparationEpoch} onQueueIntent={onQueueIntent} loadCase={selectedLoadCase} />
      )
    }
  ] : [];

  return (
    <section className="panel load-case-manager-panel" aria-label="Load case manager" data-testid="load-case-manager">
      <header className="loads-header">
        <div className="loads-title">
          <h2 className="panel-title">
            <Scale size={16} aria-hidden="true" />
            Loads
          </h2>
          <p className="muted" data-testid="load-case-manager-summary">
            {model.load_cases.length} load cases; {primitiveLoads.length} primitive loads; {model.combinations?.length ?? 0} combinations
          </p>
        </div>
        <div className="loads-commands" role="group" aria-label="Loads commands">
          <button type="button" data-testid="load-manager-new-case" aria-expanded={caseFormOpen} onClick={() => (caseFormOpen ? setCaseFormOpen(false) : openCreateLoadCase())}>
            <Plus size={14} aria-hidden="true" />
            New case
          </button>
          <button type="button" data-testid="load-manager-new-combination" aria-expanded={combinationFormOpen} onClick={() => (combinationFormOpen ? setCombinationFormOpen(false) : openCreateCombination())}>
            <Plus size={14} aria-hidden="true" />
            New combination
          </button>
          <div className="loads-menu" onKeyDown={(event) => { if (event.key === "Escape" && templatesMenuOpen) { event.preventDefault(); setTemplatesMenuOpen(false); templatesButtonRef.current?.focus(); } }}>
            <button
              ref={templatesButtonRef}
              type="button"
              data-testid="load-manager-templates"
              aria-expanded={templatesMenuOpen}
              aria-controls="load-manager-templates-menu"
              onClick={() => setTemplatesMenuOpen((open) => !open)}
            >
              Templates
              <ChevronDown size={14} aria-hidden="true" />
            </button>
            {templatesMenuOpen ? (
              <div className="loads-menu-list" id="load-manager-templates-menu" role="group" aria-label="Templates">
                <button type="button" data-testid="load-manager-template-seismic" onClick={() => { setTemplatesMenuOpen(false); openSeismicTemplate(); }}>
                  {SEISMIC_TEMPLATE_LABEL}
                </button>
                <button type="button" data-testid="load-manager-template-operating-difference" onClick={() => { setTemplatesMenuOpen(false); openCreateCombination("operating-difference"); }}>
                  {OPERATING_DIFFERENCE_TEMPLATE_LABEL}
                </button>
              </div>
            ) : null}
          </div>
        </div>
      </header>

      <div className="loads-layout">
        <nav className="loads-lists" aria-label="Cases and combinations">
          <h3 className="loads-list-title">Cases</h3>
          {model.load_cases.length ? (
            <VirtualList
              ariaLabel="Load cases"
              className="load-case-list"
              height={Math.min(440, Math.max(44, model.load_cases.length * 44))}
              itemKey={(loadCase) => loadCase.id}
              items={model.load_cases}
              renderItem={(loadCase) => {
                const current = !showCombination && selectedLoadCase?.id === loadCase.id;
                return (
                  <button
                    aria-current={current ? "true" : undefined}
                    className={selection.type === "load" && selection.id === loadCase.id ? "load-case-row loads-list-row active" : current ? "load-case-row loads-list-row current" : "load-case-row loads-list-row"}
                    data-testid={`load-manager-case-${loadCase.id}`}
                    key={loadCase.id}
                    onClick={() => handleSelectLoadCase(loadCase)}
                    title={loadCase.id}
                    type="button"
                  >
                    <strong>{loadCaseLabelDisplay(loadCase)}</strong>
                    <small>
                      {metadataDisplay(loadCase.kind)} · {plural(loadCase.primitive_loads?.length ?? 0, "load", "loads")}
                    </small>
                  </button>
                );
              }}
              role="list"
              rowHeight={44}
              testId="load-case-manager-cases"
            />
          ) : (
            <p className="muted">No load cases.</p>
          )}
          <h3 className="loads-list-title">Combinations</h3>
          {model.combinations?.length ? (
            <ul className="load-combination-list" aria-label="Combinations" data-testid="load-case-manager-combinations">
              {model.combinations.map((combination) => {
                const current = showCombination && selectedCombination?.id === combination.id;
                return (
                  <li className="load-combination-row" data-testid={`load-manager-combination-${combination.id}`} key={combination.id}>
                    <button
                      aria-current={current ? "true" : undefined}
                      className={current ? "combination-summary-row loads-list-row active" : "combination-summary-row loads-list-row"}
                      data-testid={`load-manager-combination-select-${combination.id}`}
                      onClick={() => handleSelectCombination(combination)}
                      title={combination.id}
                      type="button"
                    >
                      <strong>{combination.label || combination.id}</strong>
                      <small>{basisLabel(combination.basis)}</small>
                      <small className="loads-expression">{combinationExpression(combination)}</small>
                    </button>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p className="muted">No combinations.</p>
          )}
        </nav>

        <div className="loads-editor">
          <CreateForm ref={caseFormRef} open={caseFormOpen} onOpenChange={setCaseFormOpen} title="New load case" testId="load-manager-create-load-case-form" cancelTestId="load-manager-create-load-cancel">
            <section className="load-case-create-editor" aria-label="Create load case">
              <div className="loads-fields">
                <label>
                  <span>Label</span>
                  <input
                    aria-label="New load case label"
                    data-testid="load-manager-create-load-label"
                    ref={createLoadCaseLabelRef}
                    onChange={(event) => updateLoadCaseDraft("label", event.target.value)}
                    value={loadCaseDraft.label}
                  />
                </label>
                <label>
                  <span>Kind</span>
                  <input
                    aria-label="New load case kind"
                    data-testid="load-manager-create-load-kind"
                    list="load-manager-kind-suggestions"
                    onChange={(event) => updateLoadCaseDraft("kind", event.target.value)}
                    value={loadCaseDraft.kind}
                  />
                  <datalist id="load-manager-kind-suggestions" data-testid="load-manager-kind-suggestions">
                    {loadMetadataOptions(model, "kind", "").filter((value) => value !== "TBD").map((value) => <option key={value} value={value} />)}
                  </datalist>
                </label>
              </div>
              {createLoadCaseStatus ? <p className="loads-status" data-testid="load-manager-create-load-preview">{createLoadCaseStatus}</p> : null}
              <More testId="load-manager-create-load-more">
                <label>
                  <span>ID</span>
                  <input
                    aria-label="New load case id"
                    data-testid="load-manager-create-load-id"
                    onChange={(event) => updateLoadCaseDraft("id", event.target.value)}
                    value={loadCaseDraft.id}
                  />
                </label>
                <label>
                  <span>Status</span>
                  <input
                    aria-label="New load case status"
                    data-testid="load-manager-create-load-status"
                    onChange={(event) => updateLoadCaseDraft("status", event.target.value)}
                    value={loadCaseDraft.status}
                  />
                </label>
                <label>
                  <span>Provenance</span>
                  <input
                    aria-label="New load case provenance"
                    data-testid="load-manager-create-load-provenance"
                    onChange={(event) => updateLoadCaseDraft("provenance", event.target.value)}
                    value={loadCaseDraft.provenance}
                  />
                </label>
              </More>
              <div className="loads-form-actions">
                <button
                  className="loads-primary-button"
                  data-testid="queue-create-load-case-intent"
                  disabled={!createLoadCaseIntent}
                  onClick={() => {
                    if (!createLoadCaseIntent) return;
                    // Cleanup C1: on an exact-route document a new case is made with its empty region list, as one
                    // batch (one Apply, one undo checkpoint), so the case states that it carries no pressure.
                    const batch = isExactPressureContract(model) && onQueueBatch ? newExactLoadCaseBatch(createLoadCaseIntent) : null;
                    if (batch) void onQueueBatch!(batch);
                    else onQueueIntent(createLoadCaseIntent);
                    setCaseFormOpen(false);
                  }}
                  title="Queue load-case creation operation"
                  type="button"
                >
                  <ListPlus size={14} aria-hidden="true" />
                  Queue case
                </button>
              </div>
            </section>
          </CreateForm>

          <CreateForm ref={combinationFormRef} open={combinationFormOpen} onOpenChange={setCombinationFormOpen} title="New combination" testId="load-manager-create-combination-form" cancelTestId="load-manager-create-combination-cancel">
            <section className="combination-create-editor" aria-label="Create combination">
              <div className="loads-fields">
                <label>
                  <span>Label</span>
                  <input
                    aria-label="New combination label"
                    data-testid="load-manager-create-combination-label"
                    ref={createCombinationLabelRef}
                    onChange={(event) => updateCombinationDraft("label", event.target.value)}
                    value={combinationDraft.label}
                  />
                </label>
                <label>
                  <span>Basis</span>
                  <select
                    aria-label="New combination basis"
                    data-testid="load-manager-create-combination-basis"
                    onChange={(event) => updateCombinationDraft("basis", event.target.value)}
                    value={combinationDraft.basis}
                  >
                    {COMBINATION_BASIS_OPTIONS.map((basis) => (
                      <option key={basis} value={basis}>
                        {basisLabel(basis)}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              {combinationDraft.basis === "result_state_subtraction" ? (
                <>
                  <fieldset className="combination-template" data-testid="load-manager-operating-difference">
                    <legend>Template</legend>
                    <label>
                      <input
                        type="checkbox"
                        aria-label={OPERATING_DIFFERENCE_TEMPLATE_LABEL}
                        data-testid="load-manager-operating-difference-toggle"
                        checked={combinationDraft.operatingDifference}
                        disabled={!isPressureFree(model)}
                        aria-describedby={!isPressureFree(model) ? "load-manager-operating-difference-refused" : undefined}
                        onChange={(event) => updateCombinationDraftTemplate(event.target.checked)}
                      />
                      {OPERATING_DIFFERENCE_TEMPLATE_LABEL} (difference_basis {OPERATING_DIFFERENCE_BASIS})
                    </label>
                    {!isPressureFree(model) ? (
                      <p role="note" id="load-manager-operating-difference-refused" data-testid="load-manager-operating-difference-refused">
                        <strong>Refused: {OPERATING_DIFFERENCE_EXACT_REFUSAL.code}</strong> — {OPERATING_DIFFERENCE_EXACT_REFUSAL.text}
                      </p>
                    ) : combinationDraft.operatingDifference ? (
                      <p className="muted" data-testid="load-manager-operating-difference-note">
                        Choose the operating case as the minuend and the sustained case as the subtrahend; neither is chosen for you. {OPERATING_DIFFERENCE_SOLVE_NOTE}
                      </p>
                    ) : null}
                  </fieldset>
                  <div className="loads-picker-pair">
                    <VirtualTargetPicker label={combinationDraft.operatingDifference ? "Operating case (minuend)" : "Subtraction minuend (load case or combination)"} testId="load-manager-create-combination-minuend" options={combinationDraft.operatingDifference ? loadCaseOptions : referenceOptions} value={combinationDraft.minuendId} onChange={(value) => updateCombinationDraft("minuendId", value)} />
                    <VirtualTargetPicker label={combinationDraft.operatingDifference ? "Sustained case (subtrahend)" : "Subtraction subtrahend (load case or combination)"} testId="load-manager-create-combination-subtrahend" options={combinationDraft.operatingDifference ? loadCaseOptions : referenceOptions} value={combinationDraft.subtrahendId} onChange={(value) => updateCombinationDraft("subtrahendId", value)} />
                  </div>
                  <p className="muted" data-testid="load-manager-create-combination-resolved">
                    Minuend: {resolvedReferenceText(model, combinationDraft.minuendId)}. Subtrahend: {resolvedReferenceText(model, combinationDraft.subtrahendId)}.
                    {combinationDraft.operatingDifference ? ` A declared operating comparison names load cases only (${DIFFERENCE_BASIS_OPERAND_CODE}), so only load cases are offered.` : ""}
                  </p>
                </>
              ) : combinationDraft.basis === "range_envelope" ? (
                <>
                  <div className="loads-fields">
                    <label>
                      <span>Mode</span>
                      <select
                        aria-label="Range envelope mode"
                        data-testid="load-manager-create-combination-mode"
                        onChange={(event) => updateCombinationDraft("mode", event.target.value)}
                        value={combinationDraft.mode}
                      >
                        <option value="">Choose…</option>
                        {COMBINATION_RANGE_MODES.map((mode) => (
                          <option key={mode} value={mode}>
                            {mode}
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>
                  <div className="loads-picker">
                    <VirtualMultiTargetPicker label="Range envelope operands (load cases or combinations)" testId="load-manager-create-combination-operands" options={referenceOptions} values={combinationDraft.operandIds} onChange={(values) => updateCombinationDraftOperands([...values])} />
                  </div>
                  <p className="muted" data-testid="load-manager-create-combination-resolved">
                    Operands: {combinationDraft.operandIds.length ? combinationDraft.operandIds.map((id) => resolvedReferenceText(model, id)).join("; ") : "none chosen"}.
                  </p>
                </>
              ) : (
                <fieldset className="combination-terms" data-testid="load-manager-create-combination-terms">
                  <legend>Terms</legend>
                  {combinationDraft.terms.map((term, index) => {
                    const position = index + 1;
                    const kindOptions = term.kind === "combination"
                      ? combinationOptions.map((option) => {
                          const refusal = combinationOperandRefusal(model, combinationDraft.id.trim(), option.value);
                          return refusal ? { ...option, label: `${option.label} (refused: ${refusal})`, disabled: true } : option;
                        })
                      : loadCaseOptions;
                    return (
                      <div className="combination-term-draft" data-testid={`load-manager-create-combination-term-${index}`} key={index} role="group" aria-label={`Term ${position}`}>
                        <div className="loads-fields loads-fields-inline">
                          <label>
                            <span>Operand</span>
                            <select
                              aria-label={`Term ${position} operand kind`}
                              data-testid={`load-manager-create-combination-term-${index}-kind`}
                              onChange={(event) => updateCombinationDraftTerm(index, { kind: event.target.value === "combination" ? "combination" : "load_case" })}
                              value={term.kind}
                            >
                              <option value="load_case">Load case</option>
                              <option value="combination" disabled={!combinationOptions.length}>Combination</option>
                            </select>
                          </label>
                          <label>
                            <span>Factor</span>
                            <input
                              aria-label={index === 0 ? "New combination factor" : `Term ${position} factor`}
                              data-testid={index === 0 ? "load-manager-create-combination-factor" : `load-manager-create-combination-term-${index}-factor`}
                              inputMode="decimal"
                              onChange={(event) => updateCombinationDraftTerm(index, { factor: event.target.value })}
                              value={term.factor}
                            />
                          </label>
                          <button type="button" aria-label={`Move term ${position} up`} data-testid={`load-manager-create-combination-term-${index}-up`} disabled={index === 0} onClick={() => moveCombinationDraftTerm(index, -1)}>Up</button>
                          <button type="button" aria-label={`Move term ${position} down`} data-testid={`load-manager-create-combination-term-${index}-down`} disabled={index === combinationDraft.terms.length - 1} onClick={() => moveCombinationDraftTerm(index, 1)}>Down</button>
                          <button type="button" aria-label={`Remove term ${position}`} data-testid={`load-manager-create-combination-term-${index}-remove`} disabled={combinationDraft.terms.length === 1} title={combinationDraft.terms.length === 1 ? "A terms combination keeps at least one term." : undefined} onClick={() => removeCombinationDraftTerm(index)}>Remove</button>
                        </div>
                        <div className="loads-picker">
                          <VirtualTargetPicker
                            label={index === 0 && term.kind === "load_case" ? "New combination initial load case" : `Term ${position} ${term.kind === "combination" ? "combination" : "load case"}`}
                            testId={index === 0 && term.kind === "load_case" ? "load-manager-create-combination-load-case" : `load-manager-create-combination-term-${index}-${term.kind === "combination" ? "combination" : "load-case"}`}
                            options={kindOptions}
                            value={term.ref}
                            onChange={(value) => updateCombinationDraftTerm(index, { ref: value })}
                          />
                        </div>
                      </div>
                    );
                  })}
                  <button type="button" data-testid="load-manager-create-combination-add-term" onClick={addCombinationDraftTerm}>
                    <Plus size={14} aria-hidden="true" />
                    Add term
                  </button>
                  {combinationTermsGateNote(combinationDraft, constantEffortSupports, nonlinearSupports) ? (
                    <p className="muted" role="note" data-testid="load-manager-create-combination-gates">
                      {combinationTermsGateNote(combinationDraft, constantEffortSupports, nonlinearSupports)}
                    </p>
                  ) : null}
                </fieldset>
              )}
              {createCombinationStatus ? <p className="loads-status" data-testid="load-manager-create-combination-preview">{createCombinationStatus}</p> : null}
              <More testId="load-manager-create-combination-more">
                <label>
                  <span>ID</span>
                  <input
                    aria-label="New combination id"
                    data-testid="load-manager-create-combination-id"
                    onChange={(event) => updateCombinationDraft("id", event.target.value)}
                    value={combinationDraft.id}
                  />
                </label>
                <label>
                  <span>Provenance</span>
                  <input
                    aria-label="New combination provenance"
                    data-testid="load-manager-create-combination-provenance"
                    onChange={(event) => updateCombinationDraft("provenance", event.target.value)}
                    value={combinationDraft.provenance}
                  />
                </label>
                <label>
                  <span>Rationale</span>
                  <input
                    aria-label="New combination rationale"
                    data-testid="load-manager-create-combination-rationale"
                    onChange={(event) => updateCombinationDraft("rationale", event.target.value)}
                    value={combinationDraft.rationale}
                  />
                </label>
              </More>
              <div className="loads-form-actions">
                <button
                  className="loads-primary-button"
                  data-testid="queue-create-combination-intent"
                  disabled={!createCombinationIntent}
                  onClick={() => {
                    if (!createCombinationIntent) return;
                    onQueueIntent(createCombinationIntent);
                    setCombinationFormOpen(false);
                  }}
                  title="Queue combination creation operation"
                  type="button"
                >
                  <ListPlus size={14} aria-hidden="true" />
                  Queue combination
                </button>
              </div>
            </section>
          </CreateForm>

          <CreateForm ref={templateFormRef} open={templateOpen} onOpenChange={setTemplateOpen} title={SEISMIC_TEMPLATE_LABEL} testId="load-manager-seismic-template-form" cancelTestId="load-manager-seismic-template-cancel">
            <SeismicTemplateSection
              model={model}
              onQueueIntent={onQueueIntent}
              queuedIntents={queuedIntents}
              operationBusy={operationBusy}
              preparationEpoch={preparationEpoch}
              getPreparationEpoch={getPreparationEpoch}
              avoidIds={[combinationDraft.id.trim()]}
              onCreateLoadCase={openCreateLoadCase}
            />
          </CreateForm>

          {showCombination && selectedCombination ? (
            <section className="combination-basis-editor loads-entity" aria-label="Combination editor" data-testid="load-manager-selected-combination" data-entity-id={selectedCombination.id}>
              <div className="loads-entity-head">
                <h3>{selectedCombination.label || selectedCombination.id}</h3>
                <p className="muted">{shortRef(selectedCombination.id)} · {basisLabel(currentCombinationBasis)}</p>
              </div>
              <div className="loads-case-section">
                <div className="loads-section-head">
                  <h4>Terms</h4>
                  {canAddTerm ? (
                    <button type="button" data-testid="load-manager-add-term" aria-expanded={addTermOpen} onClick={() => openAddTerm(!addTermOpen)}>
                      <Plus size={14} aria-hidden="true" />
                      Add term
                    </button>
                  ) : null}
                </div>
                {storedReferenceIds(selectedCombination).length ? (
                  <p className="muted" data-testid={`load-manager-combination-resolved-${selectedCombination.id}`}>
                    {combinationReferenceLine(model, selectedCombination)}
                  </p>
                ) : null}
                {combinationDeclaredMembersText(selectedCombination) ? (
                  <p className="muted" data-testid="load-manager-combination-declared">{combinationDeclaredMembersText(selectedCombination).replace(/^; /, "")}</p>
                ) : null}
                {shownTerms.length ? (
                  <table className="loads-table" data-testid="load-manager-combination-terms">
                    <thead>
                      <tr>
                        <th scope="col">Operand</th>
                        <th scope="col" className="loads-number">Factor</th>
                      </tr>
                    </thead>
                    <tbody>
                      {shownTerms.map((term) => {
                        const key = combinationTermKey(term);
                        const open = editingTerm !== null && combinationTermKey(editingTerm) === key;
                        return (
                          <Fragment key={key}>
                            <tr className={open ? "loads-row open" : "loads-row"} onClick={(event) => { if (!(event.target as HTMLElement).closest("button")) chooseTermRow(term); }}>
                              <td>
                                <button
                                  type="button"
                                  className="loads-row-button"
                                  aria-expanded={open}
                                  aria-controls={open ? "load-manager-term-editor" : undefined}
                                  data-testid={`load-manager-combination-term-${safeToken(term.combination.id)}-${term.index}`}
                                  onClick={() => chooseTermRow(term)}
                                >
                                  {termOperandLabel(term.term)}
                                </button>
                              </td>
                              <td className="loads-number">{combinationTermFactorDisplay(term.term)}</td>
                            </tr>
                            {open && selectedCombinationTerm ? (
                              <tr className="loads-row-editor">
                                <td colSpan={2}>
                                  <section id="load-manager-term-editor" className="combination-factor-editor loads-inline-editor" aria-label="Combination term factor editor" data-testid="load-manager-selected-combination-term">
                                    <div className="loads-fields loads-fields-inline">
                                      <label>
                                        <span>Factor</span>
                                        <input
                                          aria-label="Combination term factor"
                                          data-testid="load-manager-combination-factor-value"
                                          inputMode="decimal"
                                          onChange={(event) => setProposedCombinationFactor(event.target.value)}
                                          value={proposedCombinationFactor}
                                        />
                                      </label>
                                      <button
                                        data-testid="queue-combination-factor-intent"
                                        disabled={!combinationIntent}
                                        onClick={() => combinationIntent && onQueueIntent(combinationIntent)}
                                        title="Queue combination-factor operation"
                                        type="button"
                                      >
                                        Queue factor
                                      </button>
                                      <button
                                        className="loads-danger-button"
                                        data-testid="queue-delete-combination-term-intent"
                                        disabled={!combinationDeleteIntent || termDeleteQueue.busy}
                                        onClick={() => {
                                          const termView = selectedCombinationTerm;
                                          const rationale = combinationDeleteRationale;
                                          void termDeleteQueue.submit(async (canonicalize: Canonicalize) =>
                                            buildDeleteCombinationTermIntent({ model, termView, rationale, before: await combinationTermDeleteBefore(termView.term, canonicalize) }));
                                        }}
                                        title="Queue combination-term delete operation"
                                        type="button"
                                      >
                                        <Trash2 size={14} aria-hidden="true" />
                                        Queue remove term
                                      </button>
                                    </div>
                                    {factorStatus ? <p className="loads-status" data-testid="load-manager-combination-factor-preview">{factorStatus}</p> : null}
                                    {termDeleteStatus ? <p className="loads-status" data-testid="load-manager-combination-delete-preview">{termDeleteStatus}</p> : null}
                                    <EngineFeedback error={termDeleteQueue.error} notice={termDeleteQueue.notice} diagnostics={termDeleteQueue.diagnostics} testId="load-manager-combination-delete-engine" />
                                    <More testId="load-manager-term-more">
                                      <label>
                                        <span>Rationale</span>
                                        <input
                                          aria-label="Combination term rationale"
                                          data-testid="load-manager-combination-factor-rationale"
                                          onChange={(event) => setCombinationRationale(event.target.value)}
                                          value={combinationRationale}
                                        />
                                      </label>
                                      <label>
                                        <span>Remove rationale</span>
                                        <input
                                          aria-label="Combination term delete rationale"
                                          data-testid="load-manager-combination-delete-rationale"
                                          onChange={(event) => setCombinationDeleteRationale(event.target.value)}
                                          value={combinationDeleteRationale}
                                        />
                                      </label>
                                    </More>
                                  </section>
                                </td>
                              </tr>
                            ) : null}
                          </Fragment>
                        );
                      })}
                    </tbody>
                  </table>
                ) : isTermsBasis(currentCombinationBasis) || !storedReferenceIds(selectedCombination).length ? (
                  <p className="muted">No terms.</p>
                ) : null}
                {canAddTerm ? (
                  <CreateForm open={addTermOpen} onOpenChange={openAddTerm} title="Add term" testId="load-manager-add-term-form" cancelTestId="load-manager-add-term-cancel">
                    <section className="combination-term-create-editor" aria-label="Create combination term">
                      <div className="loads-fields">
                        <label>
                          <span>Operand</span>
                          <select
                            aria-label="Combination term operand kind"
                            data-testid="load-manager-create-combination-term-kind"
                            onChange={(event) => updateCombinationTermDraft("operandKind", event.target.value)}
                            value={combinationTermDraft.operandKind}
                          >
                            <option value="load_case">Load case</option>
                            <option value="combination">Combination</option>
                          </select>
                        </label>
                        <label>
                          <span>Factor</span>
                          <input
                            aria-label="Combination term factor"
                            data-testid="load-manager-create-combination-term-factor"
                            inputMode="decimal"
                            onChange={(event) => updateCombinationTermDraft("factor", event.target.value)}
                            value={combinationTermDraft.factor}
                          />
                        </label>
                      </div>
                      <div className="loads-picker">
                        {combinationTermDraft.operandKind === "combination" ? (
                          <VirtualTargetPicker
                            label="Combination term operand combination"
                            testId="load-manager-create-combination-term-operand-combination"
                            options={combinationOptions.map((option) => {
                              const refusal = combinationTermOperandRefusal(model, combinationTermDraft.combinationId, option.value);
                              return refusal ? { ...option, label: `${option.label} (refused: ${refusal})`, disabled: true } : option;
                            })}
                            value={combinationTermDraft.combinationRef}
                            onChange={(value) => updateCombinationTermDraft("combinationRef", value)}
                          />
                        ) : (
                          <VirtualTargetPicker
                            label="Combination term load case"
                            testId="load-manager-create-combination-term-load-case"
                            options={loadCaseOptions.map((option) => {
                              const refusal = combinationTermLoadCaseRefusal(model, combinationTermDraft.combinationId, option.value);
                              return refusal ? { ...option, label: `${option.label} (refused: ${refusal})`, disabled: true } : option;
                            })}
                            value={combinationTermDraft.loadCaseId}
                            onChange={(value) => updateCombinationTermDraft("loadCaseId", value)}
                          />
                        )}
                        {termOperandRefusals.length ? (
                          // A refused option's row can be cut short; its reason is read here whole (DEL-07-03 REQ-016).
                          <div className="loads-status" data-testid="load-manager-create-combination-term-refused">
                            <p>Not offered as the new term's operand:</p>
                            <ul>
                              {termOperandRefusals.map((item) => (
                                <li key={item.value} data-testid={`load-manager-create-combination-term-refused-${item.value}`}>{item.label} ({item.value}): {item.reason}</li>
                              ))}
                            </ul>
                          </div>
                        ) : null}
                      </div>
                      {createTermStatus ? <p className="loads-status" data-testid="load-manager-create-combination-term-preview">{createTermStatus}</p> : null}
                      <More testId="load-manager-create-term-more">
                        <div className="loads-picker">
                          <VirtualTargetPicker label="Combination term target combination" testId="load-manager-create-combination-term-combination" options={combinationOptions} value={combinationTermDraft.combinationId} onChange={(value) => updateCombinationTermDraft("combinationId", value)} />
                        </div>
                        <label>
                          <span>Rationale</span>
                          <input
                            aria-label="Combination term creation rationale"
                            data-testid="load-manager-create-combination-term-rationale"
                            onChange={(event) => updateCombinationTermDraft("rationale", event.target.value)}
                            value={combinationTermDraft.rationale}
                          />
                        </label>
                      </More>
                      <div className="loads-form-actions">
                        <button
                          className="loads-primary-button"
                          data-testid="queue-create-combination-term-intent"
                          disabled={!createCombinationTermIntent}
                          onClick={() => {
                            if (!createCombinationTermIntent) return;
                            onQueueIntent(createCombinationTermIntent);
                            setAddTermOpen(false);
                          }}
                          title="Queue combination-term creation operation"
                          type="button"
                        >
                          <ListPlus size={14} aria-hidden="true" />
                          Queue term
                        </button>
                      </div>
                    </section>
                  </CreateForm>
                ) : null}
              </div>
              <div className="loads-case-section">
                <div className="loads-section-head">
                  <h4>Combination</h4>
                </div>
                {retainedCombinationMembers(selectedCombination).length ? (
                  <p className="muted" data-testid="load-manager-combination-retained">
                    Retained as stored (this editor does not edit them; a basis, factor or term edit writes only its own member):{" "}
                    {retainedCombinationMembers(selectedCombination).join(", ")}.
                  </p>
                ) : null}
                <div className="loads-fields loads-fields-inline combination-basis-controls">
                  <label>
                    <span>Basis</span>
                    <select
                      aria-label="Combination basis"
                      data-testid="load-manager-combination-basis-value"
                      onChange={(event) => setProposedCombinationBasis(event.target.value)}
                      value={proposedCombinationBasis}
                    >
                      {!COMBINATION_BASIS_OPTIONS.some((basis) => basis === currentCombinationBasis) && (
                        <option value={currentCombinationBasis}>{currentCombinationBasis} (stored)</option>
                      )}
                      {COMBINATION_BASIS_OPTIONS.map((basis) => (
                        <option key={basis} value={basis}>
                          {basisLabel(basis)}
                        </option>
                      ))}
                    </select>
                  </label>
                  <button
                    data-testid="queue-combination-basis-intent"
                    disabled={!combinationBasisIntent}
                    onClick={() => combinationBasisIntent && onQueueIntent(combinationBasisIntent)}
                    title="Queue combination-basis operation"
                    type="button"
                  >
                    Queue basis
                  </button>
                  <button
                    className="loads-danger-button"
                    data-testid="queue-delete-combination-intent"
                    disabled={!combinationEntityDeleteIntent || entityDeleteQueue.busy}
                    aria-describedby={entityDeleteReferences.length ? "load-manager-combination-entity-delete-references" : undefined}
                    onClick={() => {
                      const combination = selectedCombination;
                      const rationale = combinationEntityDeleteRationale;
                      void entityDeleteQueue.submit(async (canonicalize: Canonicalize) =>
                        buildDeleteCombinationIntent({ model, combination, rationale, before: await combinationDeleteBefore(combination, canonicalize) }));
                    }}
                    title="Queue combination delete operation"
                    type="button"
                  >
                    <Trash2 size={14} aria-hidden="true" />
                    Queue delete combination
                  </button>
                </div>
                {basisStatus ? <p className="loads-status" data-testid="load-manager-combination-basis-preview">{basisStatus}</p> : null}
                {entityDeleteReferences.length ? (
                  <p role="note" id="load-manager-combination-entity-delete-references" data-testid="load-manager-combination-entity-delete-references">
                    {combinationDeleteReferenceText(model, selectedCombination.id, entityDeleteReferences)}
                  </p>
                ) : null}
                {entityDeleteStatus ? <p className="loads-status" data-testid="load-manager-combination-entity-delete-preview">{entityDeleteStatus}</p> : null}
                <EngineFeedback error={entityDeleteQueue.error} notice={entityDeleteQueue.notice} diagnostics={entityDeleteQueue.diagnostics} testId="load-manager-combination-entity-delete-engine" />
                <More testId="load-manager-combination-more">
                  <label>
                    <span>Basis rationale</span>
                    <input
                      aria-label="Combination basis rationale"
                      data-testid="load-manager-combination-basis-rationale"
                      onChange={(event) => setCombinationBasisRationale(event.target.value)}
                      value={combinationBasisRationale}
                    />
                  </label>
                  <label>
                    <span>Delete rationale</span>
                    <input
                      aria-label="Combination delete rationale"
                      data-testid="load-manager-combination-entity-delete-rationale"
                      onChange={(event) => setCombinationEntityDeleteRationale(event.target.value)}
                      value={combinationEntityDeleteRationale}
                    />
                  </label>
                </More>
              </div>
            </section>
          ) : selectedLoadCase ? (
            <section className="load-metadata-editor loads-entity" aria-label="Load case editor" data-testid="load-manager-selected-case" data-entity-id={selectedLoadCase.id}>
              <div className="loads-entity-head">
                <h3>{loadCaseLabelDisplay(selectedLoadCase)}</h3>
                <p className="muted">{shortRef(selectedLoadCase.id)} · {metadataDisplay(selectedLoadCase.kind)} · {metadataDisplay(selectedLoadCase.status)}</p>
              </div>
              <CaseSectionList caseId={selectedLoadCase.id} sections={caseSections} />
            </section>
          ) : (
            <section className="loads-entity" aria-label="Load case editor">
              <p className="muted">No load cases. New case adds one.</p>
              {/* The reference configurations are model-wide, so they stay reachable before any case exists. */}
              <details className="loads-case-section loads-disclosure" data-testid="load-case-section-reference-state">
                <summary>
                  <span className="loads-disclosure-title">Reference state:</span> <span className="loads-disclosure-summary">{isLoadStateModel(model) ? "reference configurations" : "needs the current exact model"}</span>
                </summary>
                <div className="loads-disclosure-body">
                  <LoadReferenceStateInputs model={model} selection={selection} queuedIntents={queuedIntents} operationBusy={operationBusy} preparationEpoch={preparationEpoch} getPreparationEpoch={getPreparationEpoch} onQueueIntent={onQueueIntent} loadCase={null} />
                </div>
              </details>
            </section>
          )}
        </div>
      </div>

      <details className="loads-settings" data-testid="load-manager-analysis-settings">
        <summary>Analysis settings</summary>
        <PressureAuthoringPanel model={model} selection={selection} queuedIntents={queuedIntents} operationBusy={operationBusy} preparationEpoch={preparationEpoch} getPreparationEpoch={getPreparationEpoch} onQueueIntent={onQueueIntent} onQueueBatch={onQueueBatch}
          onSelect={(next) => { if (next.type === "load") setPressureOpen((current) => ({ id: next.id, request: (current?.request ?? 0) + 1 })); onSelect(next); }} />
      </details>
    </section>
  );
}

/** An absent (or non-text) label, kind or status reads as empty: the panel
 * shows it as not set and never writes a value for it (T1 WP3 addendum). */
function loadCaseMetadataValue(loadCase: LoadCase, field: LoadMetadataField): string {
  const value: unknown = loadCase[field];
  return typeof value === "string" ? value : "";
}

function metadataDisplay(value: unknown): string {
  return typeof value === "string" && value !== "" ? value : "not set";
}

/** Display only: an absent or empty label is shown as the case id. */
function loadCaseLabelDisplay(loadCase: LoadCase): string {
  const label: unknown = loadCase.label;
  return typeof label === "string" && label !== "" ? label : loadCase.id;
}

/** Mirrors the operation engine's delete before-display
 * (`load_case_delete_display`), which reads an absent text field as TBD. The
 * string is a comparison value only; nothing is written to the model. */
function engineMetadataText(value: unknown): string {
  return typeof value === "string" ? value : "TBD";
}

function loadCaseDisplay(loadCase: LoadCase): string {
  return `${loadCase.id}; ${engineMetadataText(loadCase.label)}; ${engineMetadataText(loadCase.kind)}; ${engineMetadataText(loadCase.status)}; primitives=${
    loadCase.primitive_loads?.length ?? 0
  }`;
}

/** An option's text collapses runs of white space, so a value whose white space is not single spaces between words
 * shows each white space character as ␣: two distinct values never read the same (round two of #649). */
function metadataOptionLabel(value: string): string {
  return value === value.trim().replace(/\s+/g, " ") ? value : `${value.replace(/\s/g, "␣")} (spacing as stored)`;
}

function loadMetadataOptions(model: PreviewModel, field: LoadMetadataField, currentValue: string): string[] {
  const values = new Set<string>();
  for (const loadCase of model.load_cases) {
    const value = loadCaseMetadataValue(loadCase, field).trim();
    if (value) values.add(value);
  }
  if (currentValue.trim()) values.add(currentValue.trim());
  values.add("TBD");
  if (field === "status") values.add("preview_only");
  if (field === "kind") {
    values.add("primitive_user_load");
    // Model document 0.9.0 §2.3: a suggestion only; `kind` stays a free string the solver
    // ignores, and `operating` implies no composition or other meaning.
    values.add("operating");
  }
  return Array.from(values).sort((left, right) => {
    if (left === currentValue) return -1;
    if (right === currentValue) return 1;
    if (left === "TBD") return 1;
    if (right === "TBD") return -1;
    return left.localeCompare(right);
  });
}

function defaultLoadCaseDraft(id: string): LoadCaseDraft {
  return {
    id,
    label: "User load case",
    kind: "primitive_user_load",
    status: "draft",
    provenance: "user_entered_local_preview"
  };
}

function defaultPrimitiveLoadDraft(model: PreviewModel, loadCaseId: string): PrimitiveLoadDraft {
  const category = "concentrated_force";
  const direction = defaultPrimitiveLoadDirection(category);
  return {
    loadCaseId,
    id: nextPrimitiveLoadIdentifier(model, loadCaseId, category),
    category,
    targetNode: model.nodes[0]?.id ?? "",
    targetPipe: model.pipe_segments[0]?.id ?? "",
    targetSupport: model.supports[0]?.id ?? "",
    direction,
    magnitude: "250",
    unit: primitiveLoadDefaultUnit(model, category, direction),
    unitSource: "default",
    provenance: "user_entered_local_preview"
  };
}

function defaultCombinationTermDraft(model: PreviewModel): CombinationTermDraft {
  const combinationId = model.combinations?.[0]?.id ?? "";
  return {
    combinationId,
    operandKind: "load_case",
    // Every operand and factor is entered by the person: blank means not chosen.
    loadCaseId: "",
    combinationRef: "",
    factor: "",
    rationale: "user_entered_combination_term_preview_change"
  };
}

function defaultCombinationDraft(model: PreviewModel, id: string): CombinationDraft {
  return {
    id,
    label: "User mechanics combination",
    basis: "mechanics",
    // No operand, factor or mode is proposed (no first case, no factor 1): blank means not chosen.
    terms: [{ kind: "load_case", ref: "", factor: "" }],
    minuendId: "",
    subtrahendId: "",
    operandIds: [],
    mode: "",
    provenance: "user_entered_local_preview",
    rationale: "user_entered_combination_create_preview_change",
    operatingDifference: false
  };
}

function nextLoadCaseIdentifier(model: PreviewModel): string {
  const used = new Set(model.load_cases.map((loadCase) => loadCase.id));
  for (let index = 300; index < 1000; index += 1) {
    const candidate = `load:L-${index}`;
    if (!used.has(candidate)) return candidate;
  }
  return `load:L-${model.load_cases.length + 1}`;
}

function nextCombinationIdentifier(model: PreviewModel): string {
  const used = new Set((model.combinations ?? []).map((combination) => combination.id));
  for (let index = 300; index < 1000; index += 1) {
    const candidate = `combination:C-${index}`;
    if (!used.has(candidate)) return candidate;
  }
  return `combination:C-${(model.combinations?.length ?? 0) + 1}`;
}

function isLoadCaseDraftReady(model: PreviewModel, draft: LoadCaseDraft): boolean {
  const id = draft.id.trim();
  return Boolean(
    id &&
      draft.label.trim() &&
      draft.kind.trim() &&
      draft.status.trim() &&
      draft.provenance.trim() &&
      !model.load_cases.some((loadCase) => loadCase.id === id)
  );
}

function isPrimitiveLoadDraftReady(model: PreviewModel, draft: PrimitiveLoadDraft): boolean {
  const id = draft.id.trim();
  const magnitude = parseFiniteNumber(draft.magnitude);
  const targetExists =
    primitiveLoadUsesSupportTarget(draft.category)
      ? model.supports.some((support) => support.id === draft.targetSupport)
      : primitiveLoadUsesPipeTarget(draft.category)
      ? model.pipe_segments.some((pipe) => pipe.id === draft.targetPipe)
      : model.nodes.some((node) => node.id === draft.targetNode);
  return Boolean(
    draft.loadCaseId &&
      model.load_cases.some((loadCase) => loadCase.id === draft.loadCaseId) &&
      id &&
      !primitiveLoadExists(model, id) &&
      targetExists &&
      primitiveLoadDirectionOptions(draft.category).includes(draft.direction) &&
      magnitude !== null &&
      magnitude !== 0 &&
      draft.provenance.trim() &&
      draft.unit.trim() &&
      draft.unit.trim() !== "TBD"
  );
}

function isCombinationDraftReady(model: PreviewModel, draft: CombinationDraft): boolean {
  const id = draft.id.trim();
  const common = Boolean(
    id &&
      draft.label.trim() &&
      draft.provenance.trim() &&
      draft.rationale.trim() &&
      !(model.combinations ?? []).some((combination) => combination.id === id)
  );
  if (!common) return false;
  // A bare reference resolves to a load case, else a combination; a
  // declared operating comparison names load cases only.
  const resolvesTo = (ref: string) => resolveReference(model, ref).kind;
  if (draft.basis === "result_state_subtraction") {
    const admitted = (ref: string) => (draft.operatingDifference ? resolvesTo(ref) === "load_case" : resolvesTo(ref) !== "unknown");
    return Boolean(
      draft.minuendId &&
        draft.subtrahendId &&
        draft.minuendId !== draft.subtrahendId &&
        admitted(draft.minuendId) &&
        admitted(draft.subtrahendId)
    );
  }
  if (draft.basis === "range_envelope") {
    return Boolean(
      draft.operandIds.length > 0 &&
        new Set(draft.operandIds).size === draft.operandIds.length &&
        draft.operandIds.every((ref) => resolvesTo(ref) !== "unknown") &&
        COMBINATION_RANGE_MODES.includes(draft.mode as (typeof COMBINATION_RANGE_MODES)[number])
    );
  }
  return isTermsBasis(draft.basis) && termsDraftProblem(model, draft.terms, id) === null;
}

function isCombinationTermDraftReady(model: PreviewModel, draft: CombinationTermDraft): boolean {
  if (draft.operandKind === "combination") {
    return Boolean(
      draft.combinationId &&
        model.combinations?.some((combination) => combination.id === draft.combinationId) &&
        draft.combinationRef &&
        model.combinations?.some((combination) => combination.id === draft.combinationRef) &&
        combinationTermOperandRefusal(model, draft.combinationId, draft.combinationRef) === null &&
        parseFiniteNumber(draft.factor) !== null &&
        draft.rationale.trim()
    );
  }
  return Boolean(
    draft.combinationId &&
      model.combinations?.some((combination) => combination.id === draft.combinationId) &&
      draft.loadCaseId &&
      model.load_cases.some((loadCase) => loadCase.id === draft.loadCaseId) &&
      combinationTermLoadCaseRefusal(model, draft.combinationId, draft.loadCaseId) === null &&
      parseFiniteNumber(draft.factor) !== null &&
      draft.rationale.trim()
  );
}

/** A new case on an exact-route document (cleanup C1): its create, then `update_load` stating an empty
 * pressure-region list, as one batch the person applies once and undoes once. */
function newExactLoadCaseBatch(create: EditorOperationIntent): OperationBatch {
  const id = create.target.ref;
  const regions = makeRichIntent({ object_type: "Load", ref: id }, "update_load", "pressure_regions", "not_present", [], "Pressure regions");
  return { batch_id: `batch:new-load-case:${id}`, operations: [create, regions] };
}

function buildCreateLoadCaseIntent({
  model,
  draft
}: {
  model: PreviewModel;
  draft: LoadCaseDraft;
}): EditorOperationIntent {
  const payload = {
    id: draft.id.trim(),
    label: draft.label.trim(),
    kind: draft.kind.trim(),
    status: draft.status.trim(),
    provenance: draft.provenance.trim(),
    primitive_loads: []
  };
  const operationToken = `create-${operationIdToken(payload.id)}`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "create",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Load",
      ref: payload.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "create_load_case",
      field_label: "Load case",
      field_path: "load_cases",
      before: "not_present",
      after: JSON.stringify(payload),
      unit: "none",
      dimension: "dimensionless",
      source_note: "explicit user-entered empty load-case shell; primitive loads are not inferred"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: DIMENSIONLESS_UNIT_VALIDATION_STATUS,
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: `load-case creation intent for ${model.project.id}`
  };
}

function combinationCreatePayload(draft: CombinationDraft): Record<string, unknown> {
  const common = {
    id: draft.id.trim(),
    label: draft.label.trim(),
    basis: draft.basis,
    provenance: draft.provenance.trim()
  };
  if (draft.basis === "result_state_subtraction") {
    return {
      ...common,
      minuend_id: draft.minuendId,
      subtrahend_id: draft.subtrahendId,
      terms: [],
      // Written only when the person chose the template; never subtrahend_support_state.
      ...(draft.operatingDifference ? { difference_basis: OPERATING_DIFFERENCE_BASIS } : {})
    };
  }
  if (draft.basis === "range_envelope") {
    return {
      ...common,
      operand_ids: draft.operandIds,
      mode: draft.mode,
      terms: []
    };
  }
  // mechanics, absolute_sum, srss: the typed terms in authored order, nothing else.
  return {
    ...common,
    terms: draft.terms.map(termPayload)
  };
}

function buildCreateCombinationIntent({
  model,
  draft
}: {
  model: PreviewModel;
  draft: CombinationDraft;
}): EditorOperationIntent {
  return createCombinationIntent({
    model,
    payload: combinationCreatePayload(draft) as Record<string, unknown> & { id: string },
    rationale: draft.rationale,
    sourceNote: `explicit user-entered ${draft.basis} combination; no code/rule combination default inferred`
  });
}

function buildCreatePrimitiveLoadIntent({
  model,
  draft,
  unitCatalogRoute
}: {
  model: PreviewModel;
  draft: PrimitiveLoadDraft;
  unitCatalogRoute: UnitCatalogRoute | null;
}): EditorOperationIntent {
  const unit = draft.unit.trim() || "TBD";
  const dimension = primitiveLoadDraftDimension(draft.category, draft.direction);
  const magnitude = parseFiniteNumber(draft.magnitude) ?? 0;
  const payload = {
    id: draft.id.trim(),
    category: draft.category,
    target:
      primitiveLoadUsesSupportTarget(draft.category)
        ? { type: "support", support: draft.targetSupport, dof: draft.direction }
        : primitiveLoadUsesPipeTarget(draft.category)
        ? { type: "element", pipe: draft.targetPipe }
        : { type: "node", node: draft.targetNode },
    direction: draft.direction,
    magnitude: { value: magnitude, unit },
    dimension,
    provenance: draft.provenance.trim()
  };
  const operationToken = `${operationIdToken(draft.loadCaseId)}-${operationIdToken(payload.id)}-primitive`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "create",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Load",
      ref: draft.loadCaseId
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "create_primitive_load",
      field_label: primitiveLoadFieldLabel(draft.category),
      field_path: "primitive_loads",
      before: "not_present",
      after: JSON.stringify(payload),
      unit,
      dimension,
      source_note: primitiveLoadSourceNote(draft.category)
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: primitiveUnitValidationStatus(unitCatalogRoute, unit, dimension),
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: `${draft.category} primitive-load creation intent for ${model.project.id}`
  };
}

function buildCreateCombinationTermIntent({
  model,
  draft
}: {
  model: PreviewModel;
  draft: CombinationTermDraft;
}): EditorOperationIntent {
  const combination = model.combinations?.find((item) => item.id === draft.combinationId);
  const termIndex = combination?.terms?.length ?? 0;
  const factor = parseFiniteNumber(draft.factor) ?? 0;
  // A load-case term writes exactly {"load_case", "factor"}; a combination term exactly {"combination", "factor"}.
  const payload = draft.operandKind === "combination" ? { combination: draft.combinationRef, factor } : { load_case: draft.loadCaseId, factor };
  const operationToken = `${operationIdToken(draft.combinationId)}-term-${termIndex}-create`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "create",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Combination",
      ref: draft.combinationId
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "create_combination_term",
      field_label: "Combination term",
      field_path: "terms",
      before: "not_present",
      after: JSON.stringify(payload),
      unit: "none",
      dimension: "dimensionless",
      source_note: "explicit user-entered combination term; no code/rule combination default inferred"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: DIMENSIONLESS_UNIT_VALIDATION_STATUS,
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: draft.rationale.trim() || `combination term creation intent for ${model.project.id}`
  };
}

function buildLoadMetadataIntent({
  model,
  loadCase,
  field,
  proposedValue,
  rationale
}: {
  model: PreviewModel;
  loadCase: LoadCase;
  field: LoadMetadataField;
  proposedValue: string;
  rationale: string;
}): EditorOperationIntent {
  const operationToken = `${operationIdToken(loadCase.id)}-${field}`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "modify",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Load",
      ref: loadCase.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "update_load",
      field_label: `Load case ${field}`,
      field_path: field,
      before: loadCaseMetadataValue(loadCase, field),
      after: proposedValue.trim() || "TBD",
      unit: "none",
      dimension: "dimensionless",
      source_note: "explicit user-entered load-case metadata"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: DIMENSIONLESS_UNIT_VALIDATION_STATUS,
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: rationale.trim() || `load case metadata edit intent for ${model.project.id}`
  };
}

function buildDeleteLoadCaseIntent({
  model,
  loadCase,
  rationale
}: {
  model: PreviewModel;
  loadCase: LoadCase;
  rationale: string;
}): EditorOperationIntent {
  const operationToken = `${operationIdToken(loadCase.id)}-delete`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "delete",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Load",
      ref: loadCase.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "delete_load_case",
      field_label: `${loadCaseLabelDisplay(loadCase)} load case`,
      field_path: "load_cases",
      before: loadCaseDisplay(loadCase),
      after: "not_present",
      unit: "none",
      dimension: "dimensionless",
      source_note: "explicit user-entered load-case deletion; whole load-case entity only"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: DIMENSIONLESS_UNIT_VALIDATION_STATUS,
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: rationale.trim() || `load-case delete intent for ${model.project.id}`
  };
}

function combinationTermViews(model: PreviewModel): CombinationTermView[] {
  return (model.combinations ?? []).flatMap((combination) =>
    (combination.terms ?? []).map((term, index) => ({
      index,
      term,
      combination
    }))
  );
}

function buildCombinationBasisIntent({
  model,
  combination,
  proposedBasis,
  rationale
}: {
  model: PreviewModel;
  combination: Combination;
  proposedBasis: string;
  rationale: string;
}): EditorOperationIntent {
  const operationToken = `${operationIdToken(combination.id)}-basis`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "modify",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Combination",
      ref: combination.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "update_load",
      field_label: `${combination.label} combination basis`,
      field_path: "basis",
      before: combination.basis,
      after: proposedBasis.trim() || "TBD",
      unit: "none",
      dimension: "dimensionless",
      source_note: "explicit user-entered combination basis label; no code/rule combination default inferred"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: DIMENSIONLESS_UNIT_VALIDATION_STATUS,
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: rationale.trim() || `combination basis edit intent for ${model.project.id}`
  };
}

function buildDeleteCombinationIntent({
  model,
  combination,
  rationale,
  before
}: {
  model: PreviewModel;
  combination: Combination;
  rationale: string;
  /** From the stored record only: `combinationDeleteBefore`. */
  before: string;
}): EditorOperationIntent {
  const operationToken = `${operationIdToken(combination.id)}-delete`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "delete",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Combination",
      ref: combination.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "delete_combination",
      field_label: `${combination.label} combination`,
      field_path: "combinations",
      before,
      after: "not_present",
      unit: "none",
      dimension: "dimensionless",
      source_note: "explicit user-entered combination deletion; whole combination entity only"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: DIMENSIONLESS_UNIT_VALIDATION_STATUS,
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: rationale.trim() || `combination delete intent for ${model.project.id}`
  };
}

function buildCombinationFactorIntent({
  model,
  termView,
  proposedFactor,
  rationale
}: {
  model: PreviewModel;
  termView: CombinationTermView;
  proposedFactor: string;
  rationale: string;
}): EditorOperationIntent {
  const fieldPath = `terms.${termView.index}.factor`;
  const operationToken = `${operationIdToken(termView.combination.id)}-term-${termView.index}-factor`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "modify",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Combination",
      ref: termView.combination.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "update_load",
      field_label: `${combinationTermLoadCase(termView.term)} combination factor`,
      field_path: fieldPath,
      before: combinationTermFactorDisplay(termView.term),
      after: proposedFactor.trim() || combinationTermFactorDisplay(termView.term),
      unit: "none",
      dimension: "dimensionless",
      source_note: "explicit user-entered combination term factor; existing term only"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: DIMENSIONLESS_UNIT_VALIDATION_STATUS,
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: rationale.trim() || `combination factor edit intent for ${model.project.id}`
  };
}

function buildDeleteCombinationTermIntent({
  model,
  termView,
  rationale,
  before
}: {
  model: PreviewModel;
  termView: CombinationTermView;
  rationale: string;
  /** From the stored term only: `combinationTermDeleteBefore`. */
  before: string;
}): EditorOperationIntent {
  const fieldPath = `terms.${termView.index}`;
  const operationToken = `${operationIdToken(termView.combination.id)}-term-${termView.index}-delete`;
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "delete",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Combination",
      ref: termView.combination.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "delete_combination_term",
      field_label: `${combinationTermLoadCase(termView.term)} combination term`,
      field_path: fieldPath,
      before,
      after: "not_present",
      unit: "none",
      dimension: "dimensionless",
      source_note: "explicit user-entered combination term deletion; existing indexed term only"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: DIMENSIONLESS_UNIT_VALIDATION_STATUS,
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: rationale.trim() || `combination term delete intent for ${model.project.id}`
  };
}

function primitiveLoadViews(model: PreviewModel): PrimitiveLoadView[] {
  return model.load_cases.flatMap((loadCase) =>
    (loadCase.primitive_loads ?? []).map((load, index) => ({
      index,
      load,
      loadCase
    }))
  );
}

function nextPrimitiveLoadIdentifier(
  model: PreviewModel,
  loadCaseId: string,
  category: PrimitiveLoadCategory = "concentrated_force"
): string {
  const suffix =
    category === "distributed_force"
      ? "D"
      : category === "concentrated_moment"
        ? "M"
        : category === "thermal"
          ? "T"
          : category === "imposed_displacement"
            ? "I"
            : "F";
  for (let index = 300; index < 1000; index += 1) {
    const candidate = loadCaseId ? `${loadCaseId}-${suffix}${index}` : `load:${suffix}-${index}`;
    if (!primitiveLoadExists(model, candidate)) return candidate;
  }
  return `${loadCaseId || `load:${suffix}`}-${primitiveLoadViews(model).length + 1}`;
}

function primitiveLoadExists(model: PreviewModel, id: string): boolean {
  return primitiveLoadViews(model).some((primitive) => primitiveId(primitive.load) === id);
}

function buildLoadMagnitudeIntent({
  model,
  primitive,
  proposedMagnitude,
  proposedUnit,
  unitCatalogRoute,
  rationale
}: {
  model: PreviewModel;
  primitive: PrimitiveLoadView;
  proposedMagnitude: number;
  proposedUnit: string;
  unitCatalogRoute: UnitCatalogRoute | null;
  rationale: string;
}): EditorOperationIntent {
  const fieldPath = `primitive_loads.${primitive.index}.magnitude.value`;
  const operationToken = `${operationIdToken(primitive.loadCase.id)}-${operationIdToken(primitiveId(primitive.load))}-magnitude`;
  const unit = proposedUnit.trim() || primitiveUnit(primitive.load);
  const dimension = primitiveDimension(primitive.load);
  const after = JSON.stringify({ value: proposedMagnitude, unit });
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "modify",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Load",
      ref: primitive.loadCase.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "update_load",
      field_label: `${primitiveCategory(primitive.load)} primitive magnitude`,
      field_path: fieldPath,
      before: primitiveMagnitudeDisplay(primitive.load),
      after,
      unit,
      dimension,
      source_note: "unit metadata required"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: primitiveUnitValidationStatus(unitCatalogRoute, unit, dimension),
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: rationale.trim() || `load magnitude edit intent for ${model.project.id}`
  };
}

function primitiveUnitValidationStatus(
  route: UnitCatalogRoute | null,
  unit: string,
  dimension: string
): string {
  const normalizedUnit = unit.trim();
  const normalizedDimension = dimension.trim();
  if (!normalizedUnit || normalizedUnit === "TBD" || !normalizedDimension || normalizedDimension === "TBD") {
    return "missing_unit_or_dimension";
  }
  const basis = describeUnitBasis(route, normalizedUnit, normalizedDimension);
  switch (basis.source) {
    case "dec018_catalog_accepted":
      return "dec018_catalog_dimension_match";
    case "dec018_catalog_unreviewed":
      return `dec018_catalog_${basis.review_status ?? "unreviewed"}_dimension_match`;
    case "dec018_catalog_miss":
      return "dec018_catalog_dimension_mismatch";
    case "browser_preview_model_metadata":
      return "model_metadata_unit_dimension_declared_catalog_unavailable_browser_preview";
    case "catalog_loading":
      return "catalog_loading_unit_dimension_declared";
    default:
      return "unit_dimension_status_unknown";
  }
}

function buildDeletePrimitiveLoadIntent({
  model,
  primitive,
  unitCatalogRoute,
  rationale
}: {
  model: PreviewModel;
  primitive: PrimitiveLoadView;
  unitCatalogRoute: UnitCatalogRoute | null;
  rationale: string;
}): EditorOperationIntent {
  const fieldPath = `primitive_loads.${primitive.index}`;
  const operationToken = `${operationIdToken(primitive.loadCase.id)}-${operationIdToken(primitiveId(primitive.load))}-delete`;
  const unit = primitiveUnit(primitive.load);
  const dimension = primitiveDimension(primitive.load);
  return {
    operation_id: `op:load-manager-${operationToken}`,
    operation_kind: "delete",
    operation_status: "proposed",
    author_type: "user",
    source: {
      source_ref: "load_case_manager",
      source_channel: "local_desktop_preview",
      source_role: "gui_editor"
    },
    target: {
      object_type: "Load",
      ref: primitive.loadCase.id
    },
    change: {
      change_id: `change:load-manager-${operationToken}`,
      change_kind: "delete_primitive_load",
      field_label: `${primitiveCategory(primitive.load)} primitive load`,
      field_path: fieldPath,
      before: primitiveLoadDisplay(primitive.load),
      after: "not_present",
      unit,
      dimension,
      source_note: "explicit user-entered primitive load deletion; existing indexed primitive only"
    },
    validation: {
      schema_validation: "not_run",
      constraint_validation: "not_run",
      unit_validation: primitiveUnitValidationStatus(unitCatalogRoute, unit, dimension),
      diff_preview_status: "not_generated",
      application_status: "not_applied"
    },
    audit_boundary: {
      mutation_route: "structured_operations_only",
      direct_model_mutation_allowed: false,
      requires_user_acceptance: true,
      mutates_accepted_model_state: false
    },
    professional_boundary: {
      human_review_required: true,
      software_makes_compliance_claim: false,
      software_makes_certification_claim: false,
      software_makes_sealing_claim: false,
      software_makes_approval_claim: false,
      software_makes_authentication_claim: false
    },
    rationale: rationale.trim() || `primitive-load delete intent for ${model.project.id}`
  };
}

function primitiveKey(primitive: PrimitiveLoadView): string {
  return `${primitive.loadCase.id}::${primitive.index}::${primitiveId(primitive.load)}`;
}

function combinationTermKey(termView: CombinationTermView): string {
  return `${termView.combination.id}::${termView.index}::${combinationTermLoadCase(termView.term)}`;
}

// A load-case term shows its id as the engine's displays do; a combination term
// names itself as a combination (model document 0.9.0).
function combinationTermLoadCase(term: CombinationTerm): string {
  return combinationTermOperand(term);
}

function combinationTermFactorDisplay(term: CombinationTerm): string {
  return String(term.factor);
}


function combinationBasisFromValue(value: string): CombinationBasis {
  return COMBINATION_BASIS_OPTIONS.find((basis) => basis === value) ?? "mechanics";
}



function combinationDraftHelpText(model: PreviewModel, draft: CombinationDraft): string {
  const basis = draft.basis;
  const missing = combinationDraftMissing(model, draft);
  if (basis === "result_state_subtraction") {
    const base = "select distinct minuend/subtrahend load cases and complete id/label/provenance/rationale to queue a subtraction combination";
    return missing ? `${base}; ${missing}` : base;
  }
  if (basis === "range_envelope") {
    const base = "select at least one operand load case and a mode and complete id/label/provenance/rationale to queue a range envelope combination";
    return missing ? `${base}; ${missing}` : base;
  }
  const base = basis === "mechanics"
    ? "complete id/label/load case/finite factor/provenance/rationale to queue a mechanics combination"
    : `complete id/label, at least one term with a finite factor and no repeated operand, and provenance/rationale to queue an ${basis} combination`;
  const problem = termsDraftProblem(model, draft.terms, draft.id.trim());
  return problem ? `${base}; ${problem}` : base;
}

/** What a subtraction or envelope draft still needs the person to choose, or null. */
function combinationDraftMissing(model: PreviewModel, draft: CombinationDraft): string | null {
  if (draft.basis === "result_state_subtraction") {
    if (!draft.minuendId) return "not chosen: the minuend";
    if (!draft.subtrahendId) return "not chosen: the subtrahend";
    if (draft.minuendId === draft.subtrahendId) return "the minuend and subtrahend are the same";
    return null;
  }
  if (draft.basis === "range_envelope") {
    if (!draft.operandIds.length) return "not chosen: any operand";
    if (!draft.mode) return "not chosen: the mode";
    return null;
  }
  return termsDraftProblem(model, draft.terms, draft.id.trim());
}

/** The solve's known gates for a terms combination being drafted, or null. */
function combinationTermsGateNote(draft: CombinationDraft, constantEffort: readonly string[], nonlinear: readonly string[]): string | null {
  if (isUnsignedBasis(draft.basis)) {
    const loadCaseTerms = draft.terms.filter((term) => term.kind === "load_case" && term.ref).map((term) => term.ref);
    return [
      UNSIGNED_ROW_TEXT,
      UNSIGNED_GATE_TEXT,
      loadCaseTerms.length ? `This draft names load case${loadCaseTerms.length > 1 ? "s" : ""} ${loadCaseTerms.join(", ")} directly (κ = 1): where a fixed-load source applies, the solve withholds it.` : "",
      constantEffort.length ? `This model carries constant-effort support${constantEffort.length > 1 ? "s" : ""} ${constantEffort.join(", ")}; the solve decides whether it consumes ${constantEffort.length > 1 ? "them" : "it"}.` : ""
    ].filter(Boolean).join(" ");
  }
  if (draft.basis === "mechanics" && nonlinear.length) return `This model carries nonlinear support${nonlinear.length > 1 ? "s" : ""} ${nonlinear.join(", ")}. ${NONLINEAR_MECHANICS_TEXT}`;
  return null;
}

/** A stored combination's bare references, as authored. */
function storedReferenceIds(combination: Combination): string[] {
  return [combination.minuend_id, combination.subtrahend_id, ...(combination.operand_ids ?? [])].filter((ref): ref is string => typeof ref === "string");
}

/** Why combination `targetId` cannot take a term naming combination `operandId`, or null. */
function combinationTermOperandRefusal(model: PreviewModel, targetId: string, operandId: string): string | null {
  const refusal = combinationOperandRefusal(model, targetId, operandId);
  if (refusal) return refusal;
  const target = model.combinations?.find((combination) => combination.id === targetId);
  if (target?.terms?.some((term) => term.combination === operandId)) return `${operandId} is already a term of ${targetId} (one factor per operand)`;
  return null;
}

/** A load case already a term of the target, as the engine reads a repeated operand (product_physics validation,
 * LOAD_COMBINATION_DUPLICATE_TERM): a direct term naming the same load case, not one reached through a combination
 * operand; a combination operand with the same id is another operand. */
function combinationTermLoadCaseRefusal(model: PreviewModel, targetId: string, loadCaseId: string): string | null {
  const target = model.combinations?.find((combination) => combination.id === targetId);
  if (target?.terms?.some((term) => !term.combination && term.load_case === loadCaseId)) return `${loadCaseId} is already a term of ${targetId} (one factor per operand)`;
  return null;
}

function combinationTermDraftProblem(model: PreviewModel, draft: CombinationTermDraft): string | null {
  if (draft.operandKind === "combination") {
    if (!draft.combinationRef) return "not chosen: the combination the new term names";
    const refusal = combinationTermOperandRefusal(model, draft.combinationId, draft.combinationRef);
    if (refusal) return refusal;
  } else if (!draft.loadCaseId) {
    return "not chosen: the load case the new term names";
  } else {
    const refusal = combinationTermLoadCaseRefusal(model, draft.combinationId, draft.loadCaseId);
    if (refusal) return refusal;
  }
  if (!draft.factor.trim()) return "not entered: the factor";
  return null;
}

/** The paths that still name a combination, shown before a delete is attempted. */
function combinationDeleteReferenceText(model: PreviewModel, combinationId: string, paths: readonly string[]): string {
  const referencers = [...new Set(paths.map((path) => path.slice(0, path.lastIndexOf(path.includes(".operand_ids.") ? ".operand_ids." : path.includes(".terms.") ? ".terms." : "."))))];
  const fromTemplate = referencers.some((id) => model.combinations?.find((combination) => combination.id === id)?.provenance === SEISMIC_TEMPLATE_PROVENANCE);
  return `Named by ${paths.join(", ")}. The operation engine refuses deleting it while another combination names it (${DELETE_REFERENCED_CODE}); nothing is deleted with it. ` +
    (fromTemplate
      ? "This is part of a three-axis static seismic template set: delete top-down: the unsigned combination first."
      : `Delete top-down: delete or change ${referencers.join(", ")} first.`);
}

/** A before value built only from the stored value: `historical` when it applies, else the
 * stored value's canonical JSON from the wasm engine (null until it is ready). Null as well
 * when the historical display needs the engine's number text and the engine is not loaded:
 * then no delete is built (`unavailable`). */
function useStoredBefore<T>(stored: T | null, historical: (value: T) => string | null): { before: string | null; unavailable: boolean } {
  const [canonical, setCanonical] = useState<{ stored: T; value: string } | null>(null);
  let sync: string | null = null;
  let unavailable = false;
  if (stored !== null) {
    try {
      sync = historical(stored);
    } catch (error) {
      if (!(error instanceof NumberDisplayUnavailable)) throw error;
      unavailable = true;
    }
  }
  const needsCanonical = stored !== null && sync === null && !unavailable;
  useEffect(() => {
    if (!needsCanonical || stored === null) return;
    let live = true;
    void canonicalJsonString(stored).then((value) => { if (live) setCanonical({ stored, value }); }).catch(() => undefined);
    return () => { live = false; };
  }, [stored, needsCanonical]);
  if (stored === null || unavailable) return { before: null, unavailable };
  return { before: sync ?? (canonical?.stored === stored ? canonical.value : null), unavailable };
}


function primitiveId(load: PrimitiveLoad): string {
  return stringField(load, "id");
}

function primitiveCategory(load: PrimitiveLoad): string {
  return stringField(load, "category");
}

function primitiveDirection(load: PrimitiveLoad): string {
  return stringField(load, "direction");
}

function primitiveDimension(load: PrimitiveLoad): string {
  return stringField(load, "dimension");
}

function primitiveTarget(load: PrimitiveLoad): string {
  const target = load.target;
  if (!target || typeof target !== "object" || Array.isArray(target)) return "target:TBD";
  const record = target as Record<string, unknown>;
  const type = stringField(record, "type");
  const pipe = optionalString(record.pipe);
  const node = optionalString(record.node);
  const support = optionalString(record.support);
  if (pipe) return `${type}:${pipe}`;
  if (node) return `${type}:${node}`;
  if (support) return `${type}:${support}`;
  return `${type}:TBD`;
}

function primitiveLoadDisplay(load: PrimitiveLoad): string {
  return `${primitiveId(load)}; ${primitiveCategory(load)}; ${primitiveTarget(load)}; ${primitiveDirection(load)}; ${primitiveMagnitudeDisplay(load)} ${primitiveUnit(load)}; ${primitiveDimension(load)}`;
}

function primitiveMagnitudeDisplay(load: PrimitiveLoad): string {
  const magnitude = load.magnitude;
  if (!magnitude || typeof magnitude !== "object" || Array.isArray(magnitude)) return "TBD";
  const value = (magnitude as Record<string, unknown>).value;
  return typeof value === "number" || typeof value === "string" ? String(value) : "TBD";
}

function primitiveUnit(load: PrimitiveLoad): string {
  const magnitude = load.magnitude;
  if (!magnitude || typeof magnitude !== "object" || Array.isArray(magnitude)) return "TBD";
  return optionalString((magnitude as Record<string, unknown>).unit) ?? "TBD";
}

/**
 * The Add load form's unit, read once: the draft with the unit it holds (the project's default while it follows
 * the default, otherwise the person's choice), the Unit control's options and whether that unit is one the form
 * offers for the load's dimension. The options always hold the draft's own unit, shown as itself, so the control
 * can never fall back to another option; a unit the form does not offer is marked so and cannot be queued.
 * A held unit is matched to an option as the operation engine reads a unit symbol: surrounding spaces trimmed,
 * then the exact symbol (core/model_operations/operation_applier reads `magnitude.unit` with `.trim()`, and
 * core/units `unit_by_symbol` compares symbols exactly); a match takes that option's own spelling, the one
 * without surrounding spaces where there is one. The queued change carries the unit trimmed, as it always has.
 */
export function primitiveUnitField(model: PreviewModel, state: PrimitiveLoadDraft, route: UnitCatalogRoute | null): {
  draft: PrimitiveLoadDraft;
  dimension: string;
  options: UnitOption[];
  offered: boolean;
  notOfferedReason: string | null;
  defaultNotice: string | null;
} {
  const dimension = primitiveLoadDraftDimension(state.category, state.direction);
  const defaultChoice = primitiveLoadDefaultUnitChoice(model, state.category, state.direction, route);
  const offeredOptions = unitOptions(route, dimension, defaultChoice.symbol);
  const held = state.unitSource === "default" ? defaultChoice.symbol : state.unit;
  const match = offeredOptions.find((option) => option.symbol === held.trim())
    ?? offeredOptions.find((option) => option.symbol === held)
    ?? offeredOptions.find((option) => option.symbol.trim() === held.trim());
  const unit = match ? match.symbol : held;
  const offered = Boolean(match) && unit.trim() !== "";
  const options = match
    ? offeredOptions
    : [{ symbol: held, label: held === "" ? "Choose a unit" : `${held} (not among the units offered for this load)` }, ...offeredOptions];
  const notOfferedReason = !match && held.trim() !== ""
    ? `${held} is not among the units this form offers for a ${dimension.replace(/_/g, " ")} load; choose one of them to queue the load.`
    : null;
  return { draft: unit === state.unit ? state : { ...state, unit }, dimension, options, offered, notOfferedReason, defaultNotice: defaultChoice.notice };
}

function unitOptions(route: UnitCatalogRoute | null, dimensionId: string, fallbackSymbol: string): UnitOption[] {
  // "" is an unselected default: offer a placeholder and the catalog, nothing in its place.
  const fallback = fallbackSymbol === ""
    ? { symbol: "", label: "Choose a unit" }
    : { symbol: fallbackSymbol, label: `${fallbackSymbol} (model metadata)` };
  // An undeclared project unit (TBD) has no default; with the catalog loaded the
  // field still offers its catalog units to choose from (W-17 §2.4: the moment
  // default is project.units.moment, never composed).
  if (route?.route !== "tauri_unit_catalog" || !Array.isArray(route.catalog?.entries)) return [fallback];
  const options = acceptedUnits(route.catalog)
    .filter((entry) => unitEntryMatchesDimension(entry, dimensionId))
    .map((entry) => ({
      symbol: entry.symbol,
      label: `${entry.symbol}${entry.canonical ? " (DEC-018 canonical)" : " (DEC-018 display)"}`
    }));
  if (!options.some((option) => option.symbol === fallbackSymbol)) options.unshift(fallback);
  return options;
}


function primitiveLoadFieldLabel(category: PrimitiveLoadCategory): string {
  if (category === "distributed_force") return "Distributed force primitive load";
  if (category === "concentrated_moment") return "Concentrated moment primitive load";
  if (category === "thermal") return "Thermal primitive load";
  if (category === "imposed_displacement") return "Imposed displacement primitive load";
  return "Concentrated force primitive load";
}

function primitiveLoadSourceNote(category: PrimitiveLoadCategory): string {
  if (category === "distributed_force") {
    return "explicit user-entered distributed element force; no concentrated moments, pressure, temperature, or imposed displacements inferred";
  }
  if (category === "concentrated_moment") {
    return "explicit user-entered concentrated nodal moment; no pressure, temperature, or imposed displacements inferred";
  }
  if (category === "thermal") {
    return "explicit user-entered temperature-interval primitive; no pressure or imposed displacements inferred";
  }
  if (category === "imposed_displacement") {
    return "explicit user-entered support-target imposed displacement; no support coordinate policy or hidden restraint defaults inferred";
  }
  return "explicit user-entered concentrated node force; no distributed loads, moments, or imposed displacements inferred";
}

function parseFiniteNumber(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(trimmed)) return null;
  const parsed = Number.parseFloat(trimmed);
  return Number.isFinite(parsed) ? parsed : null;
}

function stringField(record: Record<string, unknown>, key: string): string {
  return optionalString(record[key]) ?? "TBD";
}

/** A test-id token only (display); operation ids use `operationIdToken`. */
function safeToken(value: string): string {
  return value.replace(/[^A-Za-z0-9_.:-]+/g, "-");
}

/** What the case's pressure-region declaration holds, for the Pressure section's summary. */
function pressureSummary(loadCase: LoadCase): string {
  const regions = loadCase.pressure_regions;
  if (regions === undefined) return CASE_REGIONS_NOT_GIVEN_SUMMARY;
  return regions.length ? plural(regions.length, "region", "regions") : CASE_NO_PRESSURE_SUMMARY;
}

/** What the case's load/reference state holds, for its section's summary. */
function referenceStateSummary(model: PreviewModel, loadCase: LoadCase): string {
  if (!isLoadStateModel(model)) return "needs the current exact model";
  const state = loadCase.analysis_state;
  return state === undefined ? "none" : state === null ? "explicit null" : "analysis state applied";
}

/** A combination as an expression a person reads: "L-100 × 1 + L-200 × 0.5", "L-1 − L-2",
 * "max of L-1, L-2". Display only; nothing absent is filled in. */
function combinationExpression(combination: Combination): string {
  if (combination.basis === "result_state_subtraction") {
    return `${combination.minuend_id ? shortRef(combination.minuend_id) : "minuend not set"} − ${combination.subtrahend_id ? shortRef(combination.subtrahend_id) : "subtrahend not set"}`;
  }
  if (combination.basis === "range_envelope") {
    const operands = combination.operand_ids?.length ? combination.operand_ids.map(shortRef).join(", ") : "no operands";
    return combination.mode ? `${combination.mode} of ${operands}` : `mode not set; ${operands}`;
  }
  if (!combination.terms?.length) return "no terms";
  return combination.terms.map((term) => `${shortRef(term.load_case ?? term.combination ?? "")} × ${String(term.factor)}`).join(" + ");
}

/** A subtraction's or envelope's stored references, each resolved as the engine resolves it. */
function combinationReferenceLine(model: PreviewModel, combination: Combination): string {
  if (combination.basis === "result_state_subtraction") {
    return `Minuend: ${resolvedReferenceText(model, combination.minuend_id ?? "")}. Subtrahend: ${resolvedReferenceText(model, combination.subtrahend_id ?? "")}.`;
  }
  return `References: ${storedReferenceIds(combination).map((id) => resolvedReferenceText(model, id)).join("; ")}`;
}

function termOperandLabel(term: CombinationTerm): string {
  return term.load_case ? shortRef(term.load_case) : `${shortRef(term.combination ?? "")} (combination)`;
}

/** Where a primitive load applies, as a person reads it: the target's id without its type prefix. */
function primitiveTargetLabel(load: PrimitiveLoad): string {
  const target = load.target;
  if (!target || typeof target !== "object" || Array.isArray(target)) return "not set";
  const record = target as Record<string, unknown>;
  const ref = optionalString(record.pipe) ?? optionalString(record.node) ?? optionalString(record.support);
  return ref ? shortRef(ref) : "not set";
}

/** The Load Case Manager's create paths (default drafts and intent builders),
 * for the desktop emission golden that drives each authoring path. */
export const loadCaseAuthoringPaths = {
  defaultLoadCaseDraft,
  buildCreateLoadCaseIntent,
  newExactLoadCaseBatch,
  defaultPrimitiveLoadDraft,
  buildCreatePrimitiveLoadIntent,
  defaultCombinationDraft,
  buildCreateCombinationIntent
};
