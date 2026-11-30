import type { ReportComposition } from "../report/reportComposition";
import { currentSemanticContract, readerDispatch } from "../results/resultReader";
import { numericalResultStanding, reportStanding, type NumericalStanding } from "../results/resultStanding";
import { nativeSupportStates, recoveredCaseIds, supportStatesFor } from "../results/integrityStatus";
import { numericalHealthHold, numericalHealthView, readNumericalHealth, type NumericalHealthHold } from "../results/numericalHealth";
import { isFreshSemanticResult } from "../results/knownSemanticLimitations";
import { takesReportAdmission } from "../report/exactReportAdmission";
import { renderableReportSource, STANDING_FINDINGS } from "../report/renderableReportSource";
import { packageStandingGround as standingGroundOf, type PackageStandingGround } from "../report/reportPackageRequest";
import { useMemo, useRef, useState } from "react";
import { useSequencedState } from "./reportSourceSequence";
import type { CurrentSessionInputManifestEvidence } from "../../services/inputManifestService";
import { hasNativeMechanicsInvocation } from "../../services/previewService";
import { jsonTextKeepingNegativeZero } from "../../services/jsonText";
import { nativeCustodyOf, type SessionAnalysisRun, type SessionResult } from "../../services/nativeResult";
import { parseNumericalHealth } from "../results/numericalHealth";
import type { PreviewSolverMode } from "../../services/previewService";
import type { ReportPackageSaveRoute } from "../../services/reportPackageSaveService";
import type { RuleCheckStatus } from "../../services/ruleCheckService";
import type { SessionRuleCheckRun } from "../report/renderableReportInput";
import type {
  AgentProposal,
  AnalysisRunEnvelope,
  MechanicsResult,
  SelectedReviewTarget,
  SolveJobAuditState
} from "../../types";
import type { ControlledRouteExport } from "../redaction-controls/redactionExportControls";
import type { HistoricalRunContext } from "../results/HistoricalRunContext";
import { RuleRevisionGenerationGate, SolveRunGenerationGate } from "./solveGates";
import { initialSolveJob } from "./solveJobAudit";
import {
  droppedBases,
  fixedPairComparison,
  packagedComparison,
  resolveWithinRun,
  withinRunBasisOptions,
  type HeldWithinRunSelection
} from "../comparison/withinRunComparison";
import type { SolveProofEvidence } from "./solveProof";

/**
 * Every independent Current requirement other than numerical eligibility: the
 * fresh semantic identity, the analysis-run record, the input manifest, the producer
 * and the native invocation with its record binding. `currentSolvedResult` is this
 * conjunction and numerical eligibility; the numerical health indicator reads the same
 * conjunction to tell a result held back by its verdict alone (DEL-07-05 numerical
 * health §3). It admits nothing by itself.
 */
export function currentRequirementsExceptNumericalEligibility({ result, analysisRun, inputManifest }: {
  result: SessionResult | null;
  analysisRun: SessionAnalysisRun | null;
  inputManifest: CurrentSessionInputManifestEvidence | null;
}): boolean {
  const currentSolver = inputManifest?.manifest.solver_basis;
  const currentRecord = analysisRun?.analysis_run;
  const currentContract = currentSemanticContract(result);
  return Boolean(result && currentContract && isFreshSemanticResult(result) && analysisRun?.schema_version === "0.3.0"
    && currentRecord?.run_id === result.run_id
    && inputManifest?.manifest.model_basis.model_ref === result.model_ref
    && currentRecord.reproducibility.input_manifest_refs.length === 1
    && currentRecord.reproducibility.input_manifest_refs[0].ref === inputManifest?.manifest_ref.ref
    && currentRecord.reproducibility.input_manifest_hashes.length === 1
    && currentRecord.reproducibility.input_manifest_hashes[0].value === inputManifest?.manifest_sha256
    && currentRecord.reproducibility.semantic_contract?.id === currentContract.id
    && currentRecord.reproducibility.semantic_contract?.sha256 === currentContract.sha256
    && currentSolver?.solver_name === result.producer?.component_name
    && currentSolver?.solver_version === result.producer?.component_version
    && currentRecord.solver_version?.solver_name === currentSolver?.solver_name
    && currentRecord.solver_version?.solver_version === currentSolver?.solver_version
    && currentRecord.solver_version?.build_ref.ref === currentSolver?.solver_build_ref
    && hasNativeMechanicsInvocation(result, inputManifest?.manifest.model_basis.model_payload, currentSolver?.solver_mode));
}

/**
 * The results cells of the workspace session: the result, the historical run,
 * the analysis run and the input manifest; the two basis refs with their
 * render-time bumps; the rule-check aggregate; the proposal and the selected
 * review target, which are review context cleared and saved with the results;
 * the solve job, the solve proof, the running flag and the solver mode; the
 * report-package cells and refs; the two generation gates; the current-result,
 * current-manifest, rule-check aggregate and rule-check run refs with their
 * render-time assignments; the active
 * solve job, the cancellation tombstones, the comparison and the "Within this
 * run" choice (W-12 S3c) with its view. It declares no
 * effect and no handler.
 *
 * Called only by the session, which is `useWorkspaceSession` in
 * `workspaceSession.ts`. Apart from the two run options (`setSolverMode`,
 * `setReportPackagePrivateIntent`), its setters are not for components: a
 * result is published or cleared only by the session's solve, rule-check,
 * operation, undo, redo and project handlers.
 *
 * DEL-08-01 REQ-022: the report-bound cells (the result, the historical and analysis runs,
 * the input manifest, the rule-check aggregate and run, the report composition and the
 * within-run choice) advance the report source sequence (`advanceReportSource`) in the same
 * synchronous step as each change; a derived adjustment made while rendering does not.
 */
export function useResultsSessionState(advanceReportSource?: () => number) {
  const [result, setResult] = useSequencedState<SessionResult | null>(null, advanceReportSource);
  const [historicalRun, setHistoricalRun] = useSequencedState<HistoricalRunContext | null>(null, advanceReportSource);
  const [analysisRun, setAnalysisRun] = useSequencedState<SessionAnalysisRun | null>(null, advanceReportSource);
  // C2 interim (DEL-04-05 `c1-native-custody-plan.md` slice 4): a native result's full copy,
  // loaded only when a C2 consumer asks for it (at or under 64 MiB). Comparisons read it.
  const [fullResultCopy, setFullResultCopy] = useState<{ of: SessionResult; copy: MechanicsResult } | null>(null);
  // Drop the actual reference, not only its visibility: disposal releases its
  // native custody lease when this source result is replaced or edited away.
  if (fullResultCopy !== null && fullResultCopy.of !== result) setFullResultCopy(null);
  const resultBasisRef = useRef<{ value: SessionResult | null; sequence: number }>({ value: null, sequence: 0 });
  if (resultBasisRef.current.value !== result) resultBasisRef.current = { value: result, sequence: resultBasisRef.current.sequence + 1 };
  const analysisBasisRef = useRef<{ value: SessionAnalysisRun | null; sequence: number }>({ value: null, sequence: 0 });
  if (analysisBasisRef.current.value !== analysisRun) analysisBasisRef.current = { value: analysisRun, sequence: analysisBasisRef.current.sequence + 1 };
  const [inputManifest, setInputManifest] =
    useSequencedState<CurrentSessionInputManifestEvidence | null>(null, advanceReportSource);
  const native = nativeCustodyOf(result);
  // A native standing is the one read natively with the manifest's model text; any other model
  // text has no standing here (fail closed) until the session reads it.
  const manifestModel = inputManifest?.manifest.model_basis.model_payload;
  const manifestModelText = useMemo(() => {
    try { return native && manifestModel ? jsonTextKeepingNegativeZero(manifestModel) : null; } catch { return null; }
  }, [native, manifestModel]);
  let standing: NumericalStanding | null = null;
  if (native) {
    standing = native.binding.standing && manifestModelText === native.binding.standingModelText
      ? { contract: native.verdict.standing.route, status: native.verdict.standing.status, eligible: native.binding.standing.eligible, findings: [...native.binding.standing.findings], integrity_bound: native.verdict.standing.integrity_bound }
      : null;
  } else {
    try { standing = result ? numericalResultStanding(result as MechanicsResult, manifestModel) : null; }
    catch { /* Malformed retained carriers remain inspectable, never Current. */ }
  }
  const numericallyEligible = !!standing?.eligible;
  // Release exit criterion 18: the reader verdict's `integrity_bound` for the held result, also where
  // no standing is bound (a verdict states it on every route).
  const integrityBound = useMemo(() => {
    if (standing) return standing.integrity_bound;
    if (!result) return null;
    if (native) return native.verdict.standing.integrity_bound ?? null;
    try { return readerDispatch(result as MechanicsResult).standing.integrity_bound ?? null; } catch { return null; }
  }, [standing, result, native]);
  const otherCurrentRequirementsHold = currentRequirementsExceptNumericalEligibility({ result, analysisRun, inputManifest });
  // T0R: Current only for the static fresh-identity set with Current standing;
  // other identities stay readable, never Current.
  const currentSolvedResult = result && otherCurrentRequirementsHold && numericallyEligible ? result : null;
  // DEL-08-01 REQ-017, REQ-024: the rendered report (and its print view) also takes an
  // exact-route or pressure-free Timoshenko result (the two whose render the native host
  // binds to the delivered result, `takesReportAdmission`) that meets every other Current
  // requirement, whose mechanics are solved and whose standing names only standing findings,
  // whatever that standing is: a candidate, which the build step and the native host each
  // read in full before any render (`renderableReportSource`). The report package and the
  // user release take this same source (DEL-08-01 REQ-024, "Package and user release"); on
  // the pressure-free routes they carry `currentSolvedResult` alone and refuse any other
  // (`reportPackageSourceUnavailableReason`). Every other output keeps `currentSolvedResult`.
  const renderableSolvedResult = renderableReportSource({
    current: currentSolvedResult,
    result,
    otherCurrentRequirementsHold,
    boundRoute: result !== null && takesReportAdmission(result as MechanicsResult),
    mechanicsSolved: result?.status?.mechanics === "MECHANICS_SOLVED",
    standing
  });
  // DEL-08-01 REQ-024, LIM-016: why a solved result that meets every other Current requirement,
  // and whose findings all state its standing, is not numerically eligible ("health" or
  // "record", `packageStandingGround`); null for every other result, an eligible one included.
  // The package refusals' words follow it; it admits nothing.
  const packageStandingGround: PackageStandingGround | null = result && !numericallyEligible && otherCurrentRequirementsHold
    && result.status?.mechanics === "MECHANICS_SOLVED" && standing !== null && standing.findings.length > 0
    && standing.findings.every((finding) => STANDING_FINDINGS.includes(finding))
    ? standingGroundOf(result as Pick<MechanicsResult, "numerical_quality">)
    : null;
  // DEL-07-05 numerical health: the Rust indicator for this result with the reader's
  // findings from the standing above. Presentation only; it reads nothing back into
  // Current standing or any output gate.
  const standingFindingsKey = standing ? JSON.stringify(standing.findings) : null;
  const numericalHealth = useMemo(
    () => {
      if (!result || standingFindingsKey === null) return null;
      // S's numerical health was computed natively with the bound standing's findings.
      if (native) return native.binding.standing && JSON.stringify(native.binding.standing.findings) === standingFindingsKey ? parseNumericalHealth(native.summary.header.numerical_health) : null;
      return readNumericalHealth(result as MechanicsResult, JSON.parse(standingFindingsKey) as string[]);
    },
    [result, native, standingFindingsKey]
  );
  const verdictHold = numericalHealthHold({ isCurrent: currentSolvedResult !== null, otherCurrentRequirementsHold, health: numericalHealth });
  // Release exit criterion 18: each nonlinear case's support-state line, from the reader's standing
  // record (a native result's summary carries it, read natively with the bound model). Fail closed:
  // no line only where the manifest's model is known to have no nonlinear support or the record gives
  // the case an outcome that takes none; with no model, or no record read, every case says its
  // confirmation record could not be read.
  const supportStates = useMemo(() => {
    if (!result || standingFindingsKey === null) return undefined;
    if (native) return nativeSupportStates(native.summary.header.support_confirmations, native.supportConfirmations, manifestModel ?? null);
    return supportStatesFor(manifestModel ?? null, () => {
      if (!manifestModel) return null;
      const reading = reportStanding(result as MechanicsResult, manifestModel);
      return reading.readability.readable && reading.readability.solved ? reading.numerical_standing : null;
    });
  }, [result, native, manifestModel, standingFindingsKey]);
  // The pressure-source route's cases whose values come from the producer's recovery (the method the
  // result records for each case); an ordinary companion's do not.
  const recoveredCases = useMemo(() => recoveredCaseIds(result as MechanicsResult | null), [result]);
  const numericalHealthPresentation = useMemo(
    () => numericalHealthView(numericalHealth, { eligible: numericallyEligible, verdictHold, supportStates, recoveredCases, documentStatus: (result as MechanicsResult | null)?.numerical_quality?.status, findings: standingFindingsKey === null ? [] : JSON.parse(standingFindingsKey) as string[] }),
    [numericalHealth, numericallyEligible, verdictHold, supportStates, recoveredCases, result, standingFindingsKey]
  );
  const numericalHealthHoldView: NumericalHealthHold | null = verdictHold && numericalHealthPresentation
    ? { headline: numericalHealthPresentation.headline, shortHeadline: numericalHealthPresentation.shortHeadline, outputSentence: numericalHealthPresentation.outputSentence }
    : null;
  // Pack rule-check aggregate from the GUI run panel, lifted so it can be
  // recorded in the app-held analysis-run envelope (TP-C4-APPAGG-001).
  const [ruleCheckAggregate, setRuleCheckAggregate] = useSequencedState<RuleCheckStatus | null>(null, advanceReportSource);
  // The rule-check run (loaded pack + outcomes) behind the lifted aggregate,
  // for the rendered report's §19.2 rule-check content. It is exposed only
  // while its aggregate is the session's current aggregate, so every path that
  // retires the aggregate also retires it.
  const [heldRuleCheckRun, setRuleCheckReportRun] = useSequencedState<SessionRuleCheckRun | null>(null, advanceReportSource);
  const ruleCheckReportRun =
    heldRuleCheckRun && ruleCheckAggregate !== null && heldRuleCheckRun.result.aggregate_status === ruleCheckAggregate
      ? heldRuleCheckRun
      : null;
  // Render-time refs of the aggregate and the exposed run, for a stale-work guard
  // whose awaited build outlives the render closure (the report-package save).
  const ruleCheckAggregateRef = useRef<RuleCheckStatus | null>(null);
  const ruleCheckReportRunRef = useRef<SessionRuleCheckRun | null>(null);
  ruleCheckAggregateRef.current = ruleCheckAggregate;
  ruleCheckReportRunRef.current = ruleCheckReportRun;
  const [proposal, setProposal] = useState<AgentProposal | null>(null);
  const [selectedReviewTarget, setSelectedReviewTarget] = useState<SelectedReviewTarget | null>(null);
  const [solveJob, setSolveJob] = useState<SolveJobAuditState>(() => initialSolveJob());
  const [solveProof, setSolveProof] = useState<SolveProofEvidence | null>(null);
  const [running, setRunning] = useState(false);
  const [solverMode, setSolverMode] = useState<PreviewSolverMode>("sparse_interactive");
  const [reportComposition, setReportComposition] = useSequencedState<ReportComposition | null>(null, advanceReportSource);
  const reportCompositionRef = useRef(reportComposition);
  reportCompositionRef.current = reportComposition;
  const [reportPackagePrivateIntent, setReportPackagePrivateIntent] = useState(false);
  const [reportPackageBusy, setReportPackageBusy] = useState(false);
  const [reportPackageRedaction, setReportPackageRedaction] = useState<ControlledRouteExport | null>(null);
  const [reportPackageRoute, setReportPackageRoute] = useState<ReportPackageSaveRoute | null>(null);
  const reportPackageRequestGenerationRef = useRef(0);
  const reportPackageBusyGenerationRef = useRef<number | null>(null);
  const solveRunGate = useRef(new SolveRunGenerationGate());
  const ruleRevisionGate = useRef(new RuleRevisionGenerationGate());
  const currentSolvedResultRef = useRef<SessionResult | null>(null);
  const currentInputManifestRef = useRef<CurrentSessionInputManifestEvidence | null>(null);
  currentSolvedResultRef.current = currentSolvedResult;
  currentInputManifestRef.current = inputManifest;
  const activeSolveJob = useRef<{
    generation: number;
    job: SolveJobAuditState;
    cancellation_dispatched: boolean;
  } | null>(null);
  const solveCancellationTombstones = useRef(new Map<number, {
    requested: boolean;
    dispatched: boolean;
  }>());
  // The fixed pair's comparison (or its unavailable record, when a basis has no result
  // rows or the builder refuses it): what the packages carry without a choice. Nothing
  // (no record, no notice) when neither fixed basis is in the solved model, has rows or
  // was withheld by the solve (Agent 0's absent-pair rule).
  // A native result's comparisons read its C2 full copy, once loaded (never at first paint).
  const comparedResult: MechanicsResult | null = currentSolvedResult && nativeCustodyOf(currentSolvedResult)
    ? (fullResultCopy?.of === currentSolvedResult ? fullResultCopy.copy : null)
    : currentSolvedResult as MechanicsResult | null;
  const comparedRun = comparedResult ? analysisRun : null;
  const solvedModel = inputManifest?.manifest.model_basis.model_payload ?? null;
  const fixedPair = useMemo(() => fixedPairComparison(comparedResult, comparedRun, solvedModel), [comparedRun, comparedResult, solvedModel]);
  // "Within this run" (W-12 S3c): the user's load case and combination. The choice
  // stays across solves, edits and replacements and is revalidated against each
  // Current run; when that run does not offer one of its bases, it is dropped here,
  // in the render that first shows the run, and the dropped bases are named until
  // the next choice (never silently carried or reset).
  const [heldWithinRunSelection, setHeldWithinRunSelection, dropWithinRunSelection] = useSequencedState<HeldWithinRunSelection | null>(null, advanceReportSource);
  const [droppedWithinRunBases, setDroppedWithinRunBases] = useState<string[] | null>(null);
  // The held choice as the latest render has it, for a report-package save's currency
  // check across its awaits (`workspaceSession.ts` `handleSaveReportPackage`).
  const heldWithinRunSelectionRef = useRef<HeldWithinRunSelection | null>(heldWithinRunSelection);
  heldWithinRunSelectionRef.current = heldWithinRunSelection;
  const withinRunOptions = useMemo(
    () => (comparedResult && comparedRun ? withinRunBasisOptions(comparedResult, solvedModel) : null),
    [comparedRun, comparedResult, solvedModel]
  );
  const dropped = heldWithinRunSelection && withinRunOptions ? droppedBases(heldWithinRunSelection, withinRunOptions) : [];
  if (dropped.length > 0) {
    // Derived from the new result, whose own change already advanced the sequence.
    dropWithinRunSelection(null);
    setDroppedWithinRunBases(dropped);
  }
  const heldForRun = dropped.length > 0 ? null : heldWithinRunSelection;
  const resolvedWithinRun = useMemo(
    () => resolveWithinRun({ result: comparedResult, analysisRun: comparedRun, options: withinRunOptions, held: heldForRun, fixedPair }),
    [comparedRun, comparedResult, fixedPair, heldForRun, withinRunOptions]
  );
  const withinRun = resolvedWithinRun.view;
  // The report, handoff and export packages: the choice's comparison (or its
  // unavailable record) when a choice applies, else the fixed pair's.
  const packagedWithinRun = packagedComparison(resolvedWithinRun, fixedPair);
  const comparison = packagedWithinRun?.comparison ?? null;
  const comparisonUnavailable = packagedWithinRun?.unavailable ?? null;
  return {
    result, setResult,
    fullResultCopy, setFullResultCopy,
    historicalRun, setHistoricalRun,
    currentSolvedResult,
    /** The result the rendered report takes (see above); never an input to any other output. */
    renderableSolvedResult,
    /** Why `result`, solved and current in every other respect, is not numerically eligible, for
     * the package refusals' words; null otherwise. */
    packageStandingGround,
    /** The reader's numerical standing of `result` (`standing.eligible`), for the viewport's
     * result overlays; it admits nothing by itself. */
    numericallyEligible,
    /** The reader verdict's `integrity_bound` for `result` (not verified on every verdict in v1.0). */
    integrityBound,
    numericalHealth: numericalHealthPresentation,
    numericalHealthHold: numericalHealthHoldView,
    analysisRun, setAnalysisRun,
    resultBasisRef,
    analysisBasisRef,
    inputManifest, setInputManifest,
    ruleCheckAggregate, setRuleCheckAggregate,
    ruleCheckReportRun, heldRuleCheckRun, setRuleCheckReportRun,
    ruleCheckAggregateRef, ruleCheckReportRunRef,
    proposal, setProposal,
    selectedReviewTarget, setSelectedReviewTarget,
    solveJob, setSolveJob,
    solveProof, setSolveProof,
    running, setRunning,
    solverMode, setSolverMode,
    reportComposition, setReportComposition, reportCompositionRef,
    reportPackagePrivateIntent, setReportPackagePrivateIntent,
    reportPackageBusy, setReportPackageBusy,
    reportPackageRedaction, setReportPackageRedaction,
    reportPackageRoute, setReportPackageRoute,
    reportPackageRequestGenerationRef,
    reportPackageBusyGenerationRef,
    solveRunGate,
    ruleRevisionGate,
    currentSolvedResultRef,
    currentInputManifestRef,
    activeSolveJob,
    solveCancellationTombstones,
    comparison,
    comparisonUnavailable,
    packagedWithinRun,
    withinRun,
    droppedWithinRunBases: withinRunOptions ? droppedWithinRunBases : null,
    heldWithinRunSelection,
    heldWithinRunSelectionRef,
    setHeldWithinRunSelection,
    setDroppedWithinRunBases
  };
}
