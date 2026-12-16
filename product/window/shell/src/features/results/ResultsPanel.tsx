import { isNativeAnalysisRun, isNativeResult, lookupNativeRows, nativeCustody, resultRowCount, resultUnits as resultUnitsOf, type SessionAnalysisRun, type SessionResult } from "../../services/nativeResult";
import { pressureElongationLabel } from "./pressureElongationLabel";
import { testCaseMarkText, testCaseMarks, withTestCaseMark, type TestCaseMark } from "./hydrostaticTestMark";
import { viewFingerprint, viewIdentityText } from "./viewIdentity";
import { NativeResultsPanel } from "./NativeResultsPanel";
import { PhysicsSourceEvidencePanel } from "./PhysicsSourceEvidencePanel";
import { isRetainedRoute } from "./numericalResultQuality";
import { displayRoute } from "./resultReader";
import { recordedTableLabel, type RecordedBinding } from "../../services/recordedPreRtA4";
import { KnownSemanticNotices } from "./KnownSemanticNotices";
import { resultRowLabel } from "./knownSemanticLimitations";
import { componentBodyNotice } from "./componentBody";
import { ResultQualifications } from "./ResultQualifications";
import { retainedPrecisionStandingText } from "./retainedPrecisionStanding";
import type { ReactNode } from "react";
import { QuantityReadout, useDisplayQuantityResolver, type DisplaySourceQuantity } from "../display-units";
import { CsvExportControl, type CsvExport } from "../result-export/CsvExportControl";
import { CSV_SOFTWARE_VERSION, csvAnalysisRoute, csvModelHash, csvResultHash } from "../result-export/csvProvenance";
import { CSV_NOT_RECORDED, type CsvProvenance } from "../result-export/csvTable";
import { ENDPOINT_PAIR_CSV_KIND, displayConversionBasis, endpointPairCsv, resultGroupCsv, resultGroupCsvKind, type ResultRowsCsvRow } from "./resultRowsCsv";
import { semanticDimension, semanticLabels, type RowLabels } from "./resultSemantics";
import { ChevronLeft, ChevronRight, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { AnalysisRunEnvelope, DesignKnowledge, MechanicsGap, MechanicsResult, PreviewModel, ResultInterpretation } from "../../types";
import { buildResultInterpretation, mechanicsGaps } from "./resultInterpretation";
import type { EntityRef } from "../../types";
import { numericalResultStanding, recordedResultStanding, reportStanding } from "./resultStanding";
import { rowHealthCell, rowStandingCell, rowStandingWords } from "./summaryStanding";
import { gatedState, locationText, numericalHealthView, readNumericalHealth, rowStatedCase, type NumericalHealthBadge, type NumericalHealthLocation, type NumericalHealthView } from "./numericalHealth";
import { BOUNDARY_SENTENCE, DETAIL_SECTION_LABEL, LOCATED_CAUSES_LABEL, SHOW_SOLVER_DIAGNOSTIC } from "./numericalHealthText";
import { numericalHealthLead, ordinarySolveLead, recoveredCaseIds, supportStatesFor } from "./integrityStatus";
import { SECTION_BASIS_HEADLINES, WITHHELD_SECTION_BASIS_HEADLINE } from "../report/exactReportSections";
import { canSurfaceRevealNow } from "../workspace/surfaceReveal";
import {
  ALL_CASES,
  NAVIGATOR_KEYS,
  firstRowOf,
  isNavigatorExcludedTarget,
  navigatorCases,
  navigatorEntities,
  navigatorKeyStep,
  rowCaseKey,
  rowCaseLabel,
  stepIndex,
  type NavigatorAxis,
  type NavigatorCase
} from "./resultsNavigator";
import { RotationGroupNote } from "./sectionRotationNote";
import { sortResultRows, type ResultSortOrder } from "./resultSort";
import { BreakableRef, ResultExactValueNote, ResultSortControl, ResultStandingDisclosure, ResultValueReadout, resultPageText, storedValueText } from "./resultTableParts";

export const RESULT_PAGE_SIZE_OPTIONS = [50, 100, 200] as const;
export const DEFAULT_RESULT_PAGE_SIZE = RESULT_PAGE_SIZE_OPTIONS[0];
type ResultFamily = "rotation" | "displacement" | "reaction" | "force" | "moment" | "stress" | "ratio" | "other";
export type ResultFamilyFilter = "all" | ResultFamily;
type ResultFamilyCounts = Record<ResultFamily, number> & { total: number };
export const RESULT_FAMILY_OPTIONS: { id: ResultFamilyFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "displacement", label: "Displacement" },
  { id: "rotation", label: "Rotation" },
  { id: "reaction", label: "Reaction" },
  { id: "force", label: "Force" },
  { id: "moment", label: "Moment" },
  { id: "stress", label: "Stress" },
  { id: "ratio", label: "Ratio" },
  { id: "other", label: "Other" }
];
const EMPTY_RESULT_FAMILY_COUNTS: ResultFamilyCounts = {
  total: 0,
  displacement: 0,
  rotation: 0,
  reaction: 0,
  force: 0,
  moment: 0,
  stress: 0,
  ratio: 0,
  other: 0
};
const RESULT_UNIT_DISPLAY_ORDER = ["MPa", "N", "N*m", "mm", "rad"];

/** A view of the results table another surface asks for (A6): the rows of one exact kind for one
 * run, with the rows the asking surface's standing withholds and its reason for each. The run is
 * named by `viewKey`, the view's `resultViewIdentity(result, runIdentityKey)` as the panel showing
 * it computes it (issue 588: distinct runs share a run id, so `runId` is descriptive only and never
 * admits a request). */
export type ResultsViewRequest = Readonly<{ serial: number; runId: string; viewKey: string; kind: string; standings: Readonly<Record<string, string>> }>;

const resultContentKeys = new WeakMap<object, string>();
let unreadableResults = 0;

/** The identity a results panel holds its transient view state (page, kind filter, navigator
 * entity) under (issue 588). The engine publishes one fixed run id for distinct runs, so a bare
 * `run_id` would carry one run's view onto another's rows. A caller that knows the run's stored
 * identity passes it (`runIdentityKey`, `HistoricalRunContext.viewKey`); otherwise a native handle
 * is its own job id, and a full result is its content (`viewIdentityText`, read once per object): a
 * re-delivery of the same run as a new object keeps its view, and a run with any other content
 * (a signed zero included), its run id the same or not, has its own. */
export function resultViewIdentity(result: SessionResult | null, runIdentityKey?: string | null): string | null {
  if (!result) return null;
  if (runIdentityKey) return `run:${runIdentityKey}`;
  if (isNativeResult(result)) return `native-handle:${nativeCustody(result).jobId}`;
  let key = resultContentKeys.get(result);
  if (!key) {
    try { key = `result-content:${viewFingerprint(viewIdentityText(result))}`; }
    catch { unreadableResults += 1; key = `result-unreadable:${unreadableResults}`; }
    resultContentKeys.set(result, key);
  }
  return key;
}

/** The results panel: a native result's (C1, `NativeResultsPanel`: S's counts and bounded native
 * pages) or a full result's (historical, reference) as before. */
export function ResultsPanel(props: Parameters<typeof FullResultsPanel>[0] extends infer P ? Omit<P, "result" | "analysisRun" | "exportAnalysisRun"> & { result: SessionResult | null; analysisRun: SessionAnalysisRun | null; exportAnalysisRun?: SessionAnalysisRun | null } : never) {
  if (props.result && isNativeResult(props.result)) return <NativeResultsPanel {...props} result={props.result} />;
  return <FullResultsPanel {...props} result={props.result as MechanicsResult | null} analysisRun={isNativeAnalysisRun(props.analysisRun) ? null : props.analysisRun} exportAnalysisRun={isNativeAnalysisRun(props.exportAnalysisRun) ? null : props.exportAnalysisRun ?? null} />;
}

function FullResultsPanel({
  result,
  knowledge,
  analysisRun,
  selectedResultId,
  onSelectResult,
  numericalHealth,
  resolveCauseLocation,
  onSelectCauseLocation,
  onShowDiagnostic,
  selectedEntity = null,
  viewRequest = null,
  model = null,
  exportAnalysisRun = null,
  recordedTableRead = null,
  runIdentityKey = null,
  supportModel = null,
  headline = null
}: {
  result: MechanicsResult | null;
  /** The headline numbers (`ResultsHeadline`), shown under the numerical-health line, above the
   * standing statement's disclosure; none for a historical run. */
  headline?: ReactNode;
  /** a reopened run recorded before RT-A4 names the registry table it was
   * read under; the panel then classifies and states it as read under that table,
   * labelled as-recorded (historical evidence only, never a current standing). Absent
   * (every current caller), the current reader classifies it. */
  recordedTableRead?: RecordedBinding | null;
  knowledge: DesignKnowledge | null;
  analysisRun: AnalysisRunEnvelope | null;
  selectedResultId: string | null;
  onSelectResult: (resultId: string) => void;
  /** The session's numerical health presentation for this result. Absent (a reopened
   * run), the panel reads it with no model, so no verdict-only hold applies. */
  numericalHealth?: NumericalHealthView | null;
  resolveCauseLocation?: (location: NumericalHealthLocation) => EntityRef | null;
  onSelectCauseLocation?: (entity: EntityRef) => void;
  onShowDiagnostic?: (diagnosticId: string) => void;
  /** The workspace's primary selection. With "Selected entity only" on, the
   * table shows only the rows stated for it. */
  selectedEntity?: EntityRef | null;
  /** A6: once per `serial`, for the result it names (`viewKey`), shows only the
   * rows of exactly `kind`, marks the rows it lists with their standing, and returns every other filter to its
   * default. A request for another run is ignored. The user clears the kind filter. */
  viewRequest?: ResultsViewRequest | null;
  /** RT-R6: the model the result is shown with, for the CSV preamble's model hash. */
  model?: PreviewModel | null;
  /** RT-R6: the result's own analysis-run record (the current solved run's), for the CSV
   * preamble's result hash; null for any other result. */
  exportAnalysisRun?: AnalysisRunEnvelope | null;
  /** Issue 588: the run's stored identity (`HistoricalRunContext.viewKey`), under which the
   * panel's view state is held; absent, `resultViewIdentity` derives one. Never the bare run id. */
  runIdentityKey?: string | null;
  /** Release exit criterion 18: the model a reopened or bundled result is read with (the saved,
   * recorded or bundled model), for its own indicator's support-state lines only. It is read for
   * nothing else: no standing, admission or use of the result changes with it. */
  supportModel?: PreviewModel | null;
}) {
  // Read only by the group's and the endpoint pair's Export CSV, which convert for the person's press (DEL-07-07, PR 689's
  // final repair, item 3): the person's act. The view's readouts convert through their own.
  const exportResolver = useDisplayQuantityResolver({ act: true });
  const [filterText, setFilterText] = useState("");
  const [selectionOnly, setSelectionOnly] = useState(false);
  const [frameFilter, setFrameFilter] = useState<string>(ALL_FRAMES);
  const selectionEntityId = selectedEntity && selectedEntity.type !== "project" ? selectedEntity.id : null;
  const selectionFilterId = selectionOnly ? selectionEntityId : null;
  // With "Selected entity only" on and no model entity selected, the table shows no rows and
  // says so; the restriction is never dropped silently. Turning the toggle off removes the
  // selection restriction; the text, family and frame filters still apply.
  const selectionOnlyWithoutEntity = selectionOnly && selectionEntityId === null;
  const [familyFilter, setFamilyFilter] = useState<ResultFamilyFilter>("all");
  // The page is the user's position in one run's rows, held with that run's view identity
  // (issue 588: never its run id, which distinct runs share). Any other run reads as page 1 in
  // the very render that first shows it. A reset effect would run only after commit, so a click
  // landing in between (a busy main thread) had its page change undone by the late reset.
  const viewKey = resultViewIdentity(result, runIdentityKey);
  const [pagePosition, setPagePosition] = useState<{ viewKey: string | null; index: number }>({ viewKey, index: 0 });
  const pageIndex = pagePosition.viewKey === viewKey ? pagePosition.index : 0;
  function setPageIndex(next: number | ((current: number) => number)) {
    setPagePosition((current) => {
      const index = current.viewKey === viewKey ? current.index : 0;
      return { viewKey, index: typeof next === "function" ? next(index) : next };
    });
  }
  const [pageSize, setPageSize] = useState<number>(DEFAULT_RESULT_PAGE_SIZE);
  // The table's order (`resultSort.ts`): a view of the admitted rows, never a filter; the CSV
  // keeps publication order.
  const [sortOrder, setSortOrder] = useState<ResultSortOrder>("publication");
  const [appliedRequest, setAppliedRequest] = useState<number | null>(null);
  // Held with the view it was asked for, as the page is: another run shows every kind.
  const [requestedKind, setKindFilter] = useState<{ viewKey: string | null; kind: string; standings: Readonly<Record<string, string>> } | null>(null);
  const kindFilter = requestedKind && requestedKind.viewKey === viewKey ? requestedKind : null;
  // One reading of the source's row semantics per result, for every row.
  const labels = useMemo(() => (result ? semanticLabels(result, recordedTableRead) : null), [result, recordedTableRead]);
  const familyCounts = useMemo(
    () => (result && labels ? countResultFamilies(result.results, labels) : EMPTY_RESULT_FAMILY_COUNTS),
    [result, labels]
  );
  const frameCounts = useMemo(() => (result ? countResultFrames(result.results) : new Map<string, number>()), [result]);
  const activeFrame = frameFilter !== ALL_FRAMES && frameCounts.has(frameFilter) ? frameFilter : ALL_FRAMES;
  // A1: the case filter's list is every case the result's rows
  // state, so it does not change with the other filters; a run without the chosen case shows all.
  const cases = useMemo(() => (result ? navigatorCases(result.results) : []), [result]);
  // DEL-05-01 REQ-014: the result's own marks of its hydrostatic test cases.
  const testMarks = useMemo(() => testCaseMarks(result?.contract_evidence), [result]);
  const [caseFilter, setCaseFilter] = useState<string>(ALL_CASES);
  // Applied during render, as a filter change would be, so the first render that shows the
  // request already shows its rows.
  // A request names the view it was made for (never the run id distinct runs share), so a request
  // made for another run or stored identity, seen or unseen, is ignored.
  if (viewRequest && viewRequest.serial !== appliedRequest && viewRequest.viewKey === viewKey) {
    setAppliedRequest(viewRequest.serial);
    setKindFilter({ viewKey, kind: viewRequest.kind, standings: viewRequest.standings });
    setFilterText("");
    setFamilyFilter("all");
    setCaseFilter(ALL_CASES);
    setFrameFilter(ALL_FRAMES);
    setSelectionOnly(false);
    setPagePosition({ viewKey, index: 0 });
  }
  const activeCase = caseFilter !== ALL_CASES && cases.some((item) => item.key === caseFilter) ? caseFilter : ALL_CASES;
  // The rows every filter but "Selected entity only" admits: the navigator's supports and elements.
  const navigatorRows = useMemo(
    () => (result && labels ? rowsUnderFilters(result.results, labels, { filterText, familyFilter, frame: activeFrame, caseKey: activeCase, kind: kindFilter?.kind ?? null }) : []),
    [activeCase, activeFrame, familyFilter, filterText, result, labels, kindFilter]
  );
  const filteredResults = useMemo(() => {
    if (selectionOnlyWithoutEntity) return [];
    return navigatorRows.filter((item) => selectionFilterId === null || item.entity_ref === selectionFilterId);
  }, [navigatorRows, selectionFilterId, selectionOnlyWithoutEntity]);
  const orderedResults = useMemo(() => sortResultRows(filteredResults, sortOrder), [filteredResults, sortOrder]);
  const page = useMemo(
    () => paginateResults(orderedResults, pageIndex, pageSize),
    [orderedResults, pageIndex, pageSize]
  );
  const groups = result && labels ? groupResults(page.items, labels) : [];
  // Dispatch once per render; the row labels apply to preview-physics-2 and its successor only.
  // RT-A4 §10.4: a run recorded before RT-A4 is classified under its recorded table.
  const contractOf = (source: MechanicsResult): string => displayRoute(source, recordedTableRead);
  const labelSource = useMemo(() => {
    try { return result && ["preview_physics", "retained_preview_physics", "retained_physics"].includes(contractOf(result)) ? result : null; } catch { return null; }
  }, [result, recordedTableRead]);
  const interpretation = result
    ? buildResultInterpretation({ result, resultId: selectedResultId, knowledge, analysisRun, recordedTableRead })
    : null;
  const ownHealth = useMemo(() => (numericalHealth === undefined && result ? standaloneNumericalHealth(result, recordedTableRead, supportModel) : null), [numericalHealth, result, recordedTableRead, supportModel]);
  const route = result ? contractOf(result) : "unsupported";
  const health = routeHealth(route, numericalHealth === undefined ? ownHealth : numericalHealth);
  // RT-R6: what a CSV export of these tables states.
  const csvProvenance = async (): Promise<CsvProvenance> => ({
    modelHash: model ? await csvModelHash(model) : CSV_NOT_RECORDED,
    resultHash: csvResultHash(result, exportAnalysisRun),
    analysisRoutes: [csvAnalysisRoute(result)]
  });
  const csvFilters = [
    `case: ${activeCase}`, `family: ${familyFilter}`, `frame: ${activeFrame}`, `text: ${filterText.trim() || "none"}`,
    `kind: ${kindFilter?.kind ?? "any"}`, `selected entity only: ${selectionOnly ? selectionEntityId ?? "none selected" : "off"}`
  ].join("; ");
  const csvRows = async (items: MechanicsResult["results"]): Promise<ResultRowsCsvRow[]> => Promise.all(items.map(async (item) => {
    const quantity: DisplaySourceQuantity = { value: item.value, unit: item.unit, dimension_id: labels!.dimension(item) ?? "unknown" };
    const stated = rowStatedCase(health, item);
    return {
      id: item.id,
      category: labels!.category(item),
      label: (labelSource && resultRowLabel(item, labelSource, recordedTableRead)) || "",
      health: rowHealthCell(stated, kindFilter?.standings[item.id]),
      standing: rowStandingCell(stated, kindFilter?.standings[item.id]),
      componentBody: item.component_body ? `reference section of component body ${item.component_body.component_ref}` : "",
      entity: item.entity_ref,
      caseLabel: rowCaseLabel(item),
      location: item.metadata?.location ?? "summary",
      frame: frameLabel(resultFrame(item)),
      quantity,
      display: await exportResolver.resolve(quantity)
    };
  }));
  const exportGroup = async (title: string) => {
    // Every row the filters admit, across all pages, grouped as the table groups them.
    const allGroups = result && labels ? groupResults(filteredResults, labels) : [];
    const rows = await csvRows(allGroups.find((group) => group.title === title)?.items ?? []);
    return resultGroupCsv({
      title, rows, provenance: await csvProvenance(), softwareVersion: CSV_SOFTWARE_VERSION,
      unitBasis: await displayConversionBasis({ preference: exportResolver.preference, rows, convertRaw: exportResolver.convertRaw }),
      caseOrFilter: `group: ${title}; ${csvFilters}`,
      caseQualifier: activeCase !== ALL_CASES ? activeCase : undefined
    });
  };
  useEffect(() => {
    setPageIndex((current) => Math.min(current, page.pageCount - 1));
  }, [page.pageCount]);
  // A new selected entity starts its rows at page 1, unless a navigator step chose that entity and
  // the page its row is on in the table's order (`follow`).
  const stepPage = useRef<{ entity: string; page: number } | null>(null);
  useEffect(() => {
    if (selectionFilterId === null) return;
    const pending = stepPage.current;
    stepPage.current = null;
    setPageIndex(pending && pending.entity === selectionFilterId ? pending.page : 0);
  }, [selectionFilterId]);

  function handleFilterChange(value: string) {
    setFilterText(value);
    setPageIndex(0);
  }

  function handleFamilyFilterChange(value: ResultFamilyFilter) {
    setFamilyFilter(value);
    setPageIndex(0);
  }

  function handlePageSizeChange(value: number) {
    setPageSize(value);
    setPageIndex(0);
  }

  /* ---- A1: the results navigator ---- */
  const kindIds = RESULT_FAMILY_OPTIONS
    .filter((option) => option.id === "all" || familyCounts[option.id as ResultFamily] > 0)
    .map((option) => option.id);
  const caseKeys = [ALL_CASES, ...cases.map((item) => item.key)];
  // The navigator's support or element: the one a step chose, else the session's. A newly
  // selected result row, or a new selection, made anywhere moves it; a new run clears it.
  const selectedRow = selectedResultId && result ? result.results.find((row) => row.id === selectedResultId) ?? null : null;
  // `fromSelection`: the entity is the model selection made elsewhere, not a step or a result row,
  // so where it has no rows the stepper shows none chosen rather than that selection.
  const [tracked, setTracked] = useState(() => ({ entity: selectedRow?.entity_ref ?? selectionEntityId, fromSelection: !selectedRow, selection: selectionEntityId, resultId: selectedResultId, viewKey }));
  let navEntity = tracked.entity;
  let navFromSelection = tracked.fromSelection;
  if (tracked.selection !== selectionEntityId || tracked.resultId !== selectedResultId || tracked.viewKey !== viewKey) {
    let entity = tracked.viewKey !== viewKey ? null : tracked.entity;
    let fromSelection = tracked.viewKey !== viewKey ? false : tracked.fromSelection;
    if (tracked.resultId !== selectedResultId && selectedRow) { entity = selectedRow.entity_ref; fromSelection = false; }
    else if (tracked.selection !== selectionEntityId) { entity = selectionEntityId; fromSelection = true; }
    navEntity = entity;
    navFromSelection = fromSelection;
    setTracked({ entity, fromSelection, selection: selectionEntityId, resultId: selectedResultId, viewKey });
  }
  const entities = useMemo(() => navigatorEntities(navigatorRows), [navigatorRows]);
  const currentRow = selectedRow && selectedRow.entity_ref === navEntity && navigatorRows.includes(selectedRow)
    ? selectedRow
    : firstRowOf(navigatorRows, navEntity);
  const [endNotice, setEndNotice] = useState<string | null>(null);
  const [reveal, setReveal] = useState<{ rowId: string; focus: boolean } | null>(null);
  const panelRef = useRef<HTMLElement>(null);

  /** The step's target position on each axis; null where the axis cannot move. */
  function stepTarget(axis: NavigatorAxis, delta: 1 | -1): number | null {
    if (axis === "kind") return stepIndex(kindIds.length, kindIds.indexOf(familyFilter), delta);
    if (axis === "case") return stepIndex(caseKeys.length, caseKeys.indexOf(activeCase), delta);
    return stepIndex(entities.length, navEntity === null ? -1 : entities.indexOf(navEntity), delta);
  }

  /** Shows `entity`'s first row of `rows`: its page, its row in view, and the session's
   * selection of it (through `onSelectResult`, as a click on the row). Nothing else changes.
   * `focus` is the key step that came from a result row: focus moves to the new current row, or,
   * when the destination has none, to that step's own button, which stays mounted and focusable,
   * so focus never leaves the panel with the row being left. */
  function follow(entity: string | null, rows: MechanicsResult["results"], focus: NavigatorStep | null) {
    const at = entity === null ? -1 : rows.findIndex((row) => row.entity_ref === entity);
    if (at < 0) {
      setPageIndex(0);
      if (focus) {
        panelRef.current?.querySelector<HTMLElement>(`[data-testid="results-navigator-${focus.axis}-${focus.delta > 0 ? "next" : "previous"}"]`)?.focus();
      }
      return;
    }
    setTracked((current) => ({ ...current, entity, fromSelection: false }));
    // The row's page in the table's order (publication order, or by value). With "Selected entity
    // only" the table lists the entity's rows alone (the selection moves to it with the row).
    const listed = selectionOnly ? rows.filter((row) => row.entity_ref === entity) : rows;
    const position = sortOrder === "publication" ? listed.indexOf(rows[at]) : sortResultRows(listed, sortOrder).indexOf(rows[at]);
    const page = Math.floor(position / pageSize);
    if (selectionOnly) stepPage.current = { entity: entity!, page };
    setPageIndex(page);
    setReveal({ rowId: rows[at].id, focus: focus !== null });
    onSelectResult(rows[at].id);
  }

  function rowsFor(family: ResultFamilyFilter, caseKey: string) {
    return result && labels ? rowsUnderFilters(result.results, labels, { filterText, familyFilter: family, frame: activeFrame, caseKey, kind: kindFilter?.kind ?? null }) : [];
  }

  function chooseCase(caseKey: string, focus: NavigatorStep | null = null) {
    setEndNotice(null);
    setCaseFilter(caseKey);
    follow(navEntity, rowsFor(familyFilter, caseKey), focus);
  }

  function navigate(axis: NavigatorAxis, delta: 1 | -1, fromRow = false) {
    const focus = fromRow ? { axis, delta } : null;
    const target = stepTarget(axis, delta);
    if (target === null) {
      setEndNotice(`${delta > 0 ? "Last" : "First"} ${NAVIGATOR_AXIS_NOUN[axis]} reached.`);
      return;
    }
    setEndNotice(null);
    if (axis === "kind") {
      const family = kindIds[target];
      setFamilyFilter(family);
      follow(navEntity, rowsFor(family, activeCase), focus);
    } else if (axis === "case") {
      chooseCase(caseKeys[target], focus);
    } else {
      follow(entities[target], navigatorRows, focus);
    }
  }

  function handleNavigatorKeyDown(event: KeyboardEvent<HTMLElement>) {
    if (event.defaultPrevented || isNavigatorExcludedTarget(event.target)) return;
    const step = navigatorKeyStep(event);
    if (!step) return;
    event.preventDefault();
    // From a result row, focus moves with the current row so the row being left can unmount.
    const fromRow = event.target instanceof Element && event.target.closest("tr[data-testid^='result-row-']") !== null;
    navigate(step.axis, step.delta, fromRow);
  }

  useEffect(() => {
    if (!reveal) return;
    const row = [...(panelRef.current?.querySelectorAll<HTMLElement>("tr[data-testid^='result-row-']") ?? [])]
      .find((element) => element.dataset.testid === `result-row-${reveal.rowId}`);
    if (!row) return;
    if (canSurfaceRevealNow(row)) row.scrollIntoView?.({ block: "nearest" });
    if (reveal.focus) row.focus();
    setReveal(null);
  }, [reveal, page]);

  return (
    <section className="panel results-panel" aria-label="Results" data-testid="results-panel" ref={panelRef} onKeyDown={handleNavigatorKeyDown}>
      <div className="panel-title">Results</div>
      {result ? (
        <>
          {health ? (
            <p className="numerical-health-header-line" data-testid="numerical-health-header-line"><NumericalHealthBadgeText badge={health.badge} text={health.headline} testId="numerical-health-header" />{health.outputSentence ? <>. <span data-testid="numerical-health-output-sentence">{health.outputSentence}</span></> : null}</p>
          ) : null}
          {health ? <NumericalHealthDetail health={health} resolveCauseLocation={resolveCauseLocation} onSelectCauseLocation={onSelectCauseLocation} onShowDiagnostic={onShowDiagnostic} /> : null}
          {headline}
          {/* REQ-006: what qualifies the listed numbers stays in view, with or without a headline. */}
          <ResultQualifications result={result as never} />
          <ResultStandingDisclosure fold={!recordedTableRead && route !== "unsupported" && !isRetainedRoute(route)} limitations={result.formulation_basis?.limitations?.length ?? null}>
          <p className="result-standing" data-testid="numerical-result-standing">{recordedTableRead ? `${recordedTableLabel(recordedTableRead)}. ` : null}{route === "unsupported" ? "Unsupported numerical contract; historical values only. Needs recompute." : isRetainedRoute(route) ? retainedPrecisionStandingText(result) : route === "pressure_source" ? <StandingStatement lead={`${ordinarySolveLead(result, gatedState(health))} Producer recovery receipt: ${(result.source_block_recovery as {body:{status:string}}).body.status}.`} limitations={result.formulation_basis!.limitations} close="Current use is checked separately against the actual invocation and complete result evidence. Numerical checks do not establish engineering correctness." /> : <StandingStatement lead={numericalHealthLead(result, gatedState(health))} limitations={result.formulation_basis!.limitations} close="Numerical checks do not establish engineering correctness." />}</p>
          </ResultStandingDisclosure>
          {/* REQ-023: where no indicator is shown, the line standing in its place carries the boundary sentence once. */}
          {!health && route !== "unsupported" && !isRetainedRoute(route) ? <p data-testid="numerical-health-boundary">{BOUNDARY_SENTENCE}</p> : null}
          <KnownSemanticNotices result={result} testIdPrefix="results" recordedTableRead={recordedTableRead} />
          <SectionBasisHeadlines result={result} />
          <PhysicsSourceEvidencePanel result={result} health={health} />
          <ResultControls
            familyCounts={familyCounts}
            familyFilter={familyFilter}
            filterText={filterText}
            filteredCount={filteredResults.length}
            result={result}
            totalCount={result.results.length}
            page={page}
            pageSize={pageSize}
            onFamilyFilterChange={handleFamilyFilterChange}
            onFilterChange={handleFilterChange}
            onPageSizeChange={handlePageSizeChange}
            onPreviousPage={() => setPageIndex((current) => Math.max(0, current - 1))}
            onNextPage={() => setPageIndex((current) => Math.min(page.pageCount - 1, current + 1))}
            selectionEntityId={selectionEntityId}
            selectionOnly={selectionOnly}
            onSelectionOnlyChange={(value) => { setSelectionOnly(value); setPageIndex(0); }}
            frameCounts={frameCounts}
            frameFilter={activeFrame}
            onFrameFilterChange={(value) => { setFrameFilter(value); setPageIndex(0); }}
            sortOrder={sortOrder}
            onSortOrderChange={(value) => { setSortOrder(value); setPageIndex(0); }}
          />
          {kindFilter ? (
            <p className="results-kind-filter" data-testid="results-kind-filter">
              Showing only rows of kind <code>{kindFilter.kind}</code>.{" "}
              <button type="button" data-testid="results-kind-filter-clear" onClick={() => { setKindFilter(null); setPageIndex(0); }}>Show all kinds</button>
            </p>
          ) : null}
          <ResultsNavigator
            kinds={kindIds}
            kind={familyFilter}
            cases={cases}
            caseKey={activeCase}
            entities={entities}
            entity={navEntity}
            entityFromSelection={navFromSelection}
            currentRowId={currentRow?.id ?? null}
            rowCount={filteredResults.length}
            selectionOnlyWithoutEntity={selectionOnlyWithoutEntity}
            health={health}
            endNotice={endNotice}
            canStep={(axis, delta) => stepTarget(axis, delta) !== null}
            onStep={(axis, delta) => navigate(axis, delta)}
            onChooseCase={(caseKey) => chooseCase(caseKey)}
            contractEvidence={result?.contract_evidence ?? null}
          />
          <ResultDetail interpretation={interpretation} result={result} recordedTableRead={recordedTableRead} exportEndpointPair={async (values) => {
            const rows = await Promise.all(values.map(async (item) => {
              const row = result?.results.find((candidate) => candidate.id === item.result_id) ?? null;
              const quantity = row ? { value: row.value, unit: row.unit, dimension_id: semanticDimension(row, result ?? undefined, recordedTableRead) ?? "unknown" } : null;
              return { location: item.location, resultId: item.result_id, fallback: item.value_label, quantity, display: quantity ? await exportResolver.resolve(quantity) : null };
            }));
            const held = rows.flatMap((row) => (row.quantity && row.display ? [{ quantity: row.quantity, display: row.display }] : []));
            return endpointPairCsv({
              rows, provenance: await csvProvenance(), softwareVersion: CSV_SOFTWARE_VERSION,
              unitBasis: await displayConversionBasis({ preference: exportResolver.preference, rows: held, convertRaw: exportResolver.convertRaw }),
              caseOrFilter: `endpoint pair of ${interpretation?.result_id ?? "the selected result"}`
            });
          }} />
          <GoverningRatioState ratioCount={0} />
          <div className="result-groups">
            {groups.length > 0 ? (
              groups.map((group) => (
                <section
                  key={group.title}
                  className="result-group"
                  aria-label={`${group.title} results`}
                  data-testid={`result-group-${group.title.toLowerCase()}`}
                >
                  <h3>{group.title}</h3>
                  <RotationGroupNote group={group.title} result={result} />
                  <CsvExportControl tableLabel={`${group.title} results`} testId={`result-group-${group.title.toLowerCase()}-export-csv`} build={() => exportGroup(group.title)} />
                  <ResultExactValueNote />
                  <table data-csv-export={resultGroupCsvKind(group.title)}>
                    <thead>
                      <tr>
                        <th>ID</th>
                        <th>Entity</th>
                        <th title="The load case or combination the row belongs to">Case</th>
                        <th>Location</th>
                        <th title="The coordinate frame the row's value is stated in, as the row states it">Frame</th>
                        <th className="result-value-cell" title="Six significant digits, in the display units chosen; the exact stored value is in Entered source">Value</th>
                        <th className="result-entered-col">Entered source</th>
                      </tr>
                    </thead>
                    <tbody>
                      {group.items.map((item) => (
                        <tr
                          key={item.id}
                          aria-selected={item.id === selectedResultId}
                          className={item.id === selectedResultId ? "selected-result-row" : ""}
                          data-testid={`result-row-${item.id}`}
                          onClick={() => onSelectResult(item.id)}
                          onKeyDown={(event) => {
                            if (event.key === "Enter" || event.key === " ") {
                              event.preventDefault();
                              onSelectResult(item.id);
                            }
                          }}
                          tabIndex={0}
                        >
                          <td className="result-id-cell"><BreakableRef text={item.id} /><small> {labels!.category(item)}</small>{labelSource && resultRowLabel(item, labelSource, recordedTableRead) ? <small data-testid={`result-row-label-${item.id}`}> {resultRowLabel(item, labelSource, recordedTableRead)}</small> : null}<RowHealthBadge health={health} item={item} />{rowStandingWords(kindFilter?.standings[item.id], rowStatedCase(health, item)) ? <small data-testid={`result-row-standing-${item.id}`}> {kindFilter!.standings[item.id]}</small> : null}{item.component_body ? <small data-testid={`result-row-component-body-${item.id}`}> reference section of component body {item.component_body.component_ref}</small> : null}</td>
                          <td className="result-entity-cell"><BreakableRef text={item.entity_ref} /></td>
                          <td className="result-case-cell" data-testid={`result-row-case-${item.id}`}><BreakableRef text={withTestCaseMark(rowCaseLabel(item), testMarks, item.basis_ref)} colons={false} /></td>
                          <td>{item.metadata?.location ?? "summary"}</td>
                          <td data-testid={`result-row-frame-${item.id}`}>{frameLabel(resultFrame(item))}</td>
                          <td className="result-value-cell" data-testid={`result-row-value-${item.id}`}>
                            <ResultValueReadout quantity={{ value: item.value, unit: item.unit, dimension_id: labels!.dimension(item) ?? "unknown" }} />
                          </td>
                          <td className="dual-unit-cell result-entered-col" data-testid={`result-row-dual-${item.id}`}>
                            <span>Entered: <span className="result-entered-value">{storedValueText(item.value)} {item.unit}</span></span>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </section>
              ))
            ) : (
              <p className="muted" data-testid="result-filter-empty">
                No computed preview result rows match this filter.
              </p>
            )}
            <MechanicsGapLedger gaps={mechanicsGaps()} />
          </div>
        </>
      ) : (
        <p className="muted">Run the bounded preview mechanics path to populate result summaries.</p>
      )}
    </section>
  );
}


/** T4-U6 (D-5): an exact-contract result's stress headline on each section basis,
 * labelled by its basis. Shown only when the result carries the per-basis keys
 * (pressure-free results do not). A view in this panel, not an output surface: it
 * never picks a governing basis; each output surface keeps its own policy decision. */
export function SectionBasisHeadlines({ result }: { result: MechanicsResult }) {
  const present = SECTION_BASIS_HEADLINES.filter((headline) => Object.hasOwn(result.summary, headline.key));
  if (present.length === 0) return null;
  return (
    <section className="result-detail-panel" aria-label="Stress headlines by section basis" data-testid="section-basis-headlines">
      <h3>Stress Headline per Section Basis</h3>
      <dl>
        {present.map((headline) => {
          const quantity = result.summary[headline.key];
          return (
            <div key={headline.key} data-testid={`section-basis-headline-${headline.basis}`}>
              <dt>{headline.label}</dt>
              <dd>
                {quantity === null
                  ? WITHHELD_SECTION_BASIS_HEADLINE
                  : quantity && typeof quantity.value === "number" && typeof quantity.unit === "string"
                    ? <SectionBasisValue result={result} quantity={quantity} basis={headline.basis} />
                    : "not readable"}
              </dd>
            </div>
          );
        })}
      </dl>
      <small>Each section basis has its own maximum; no governing basis is chosen.</small>
    </section>
  );
}

/** An entity reference as an engineer names it: "pipe:RS-P010" reads "pipe RS-P010". */
export function placeName(ref: unknown): string {
  if (typeof ref !== "string") return "an unstated place";
  const at = ref.indexOf(":");
  return at > 0 ? `${ref.slice(0, at).replace(/_/g, " ")} ${ref.slice(at + 1)}` : ref;
}

/** One section basis's stress headline: the value by the display rule, where it is, its case where
 * the shown rows state it, and the result row it is read from last. */
function SectionBasisValue({ result, quantity, basis }: { result: MechanicsResult; quantity: { value: number; unit: string; location_ref?: unknown; result_ref?: unknown }; basis: string }) {
  // The row the headline is read from, for its case: found among the rows held here, or, for a
  // native handle (which holds no rows here), by one bounded native lookup of its id.
  const ref = typeof quantity.result_ref === "string" ? quantity.result_ref : null;
  const native = isNativeResult(result);
  const rows = !native && Array.isArray(result.results) ? result.results : null;
  const held = rows && ref ? rows.find((item) => item.id === ref) ?? null : null;
  const [looked, setLooked] = useState<{ of: unknown; ref: string; row: MechanicsResult["results"][number] | null } | null>(null);
  useEffect(() => {
    if (!native || !ref) return;
    let live = true;
    lookupNativeRows(result as never, { ids: [ref], match: "first" }).then(
      (found) => { if (live) setLooked({ of: result, ref, row: found.ids[0]?.row ?? null }); },
      () => { if (live) setLooked({ of: result, ref, row: null }); }
    );
    return () => { live = false; };
  }, [native, result, ref]);
  const row = native ? (looked && looked.of === result && looked.ref === ref ? looked.row : null) : held;
  return (
    <>
      <ResultValueReadout quantity={{ value: quantity.value, unit: quantity.unit, dimension_id: "stress" }} />
      {" at "}<span data-testid={`section-basis-headline-place-${basis}`}>{placeName(quantity.location_ref)}</span>
      {row ? <>{", "}<span data-testid={`section-basis-headline-case-${basis}`}>{withTestCaseMark(rowCaseLabel(row), testCaseMarks(result.contract_evidence), row.basis_ref)}</span></> : null}
      {" "}<small className="muted result-row-ref" data-testid={`section-basis-headline-row-${basis}`}>(row {String(quantity.result_ref)})</small>
    </>
  );
}

export function GoverningRatioState({ ratioCount }: { ratioCount: number }) {
  const available = ratioCount > 0;
  return (
    <section aria-label="Governing ratio state" className="result-detail-panel" data-testid="governing-ratio-state">
      <h3>Governing Ratio</h3>
      <p data-testid="governing-ratio-status">
        {available
          ? `available; ${ratioCount} user-rule ratio row${ratioCount === 1 ? "" : "s"}; human review required`
          : "unavailable; no user-rule ratio rows are present in this result envelope; mechanics results remain reviewable but no governing rule-check ratio is inferred"}
      </p>
      <small>
        This view reports supplied ratio rows only; it does not synthesize allowables or code criteria.
      </small>
    </section>
  );
}

export function ResultControls({
  familyCounts,
  familyFilter,
  filterText,
  filteredCount,
  result,
  totalCount,
  page,
  pageSize,
  onFamilyFilterChange,
  onFilterChange,
  onPageSizeChange,
  onPreviousPage,
  onNextPage,
  selectionEntityId,
  selectionOnly,
  onSelectionOnlyChange,
  frameCounts,
  frameFilter,
  onFrameFilterChange,
  sortOrder = "publication",
  onSortOrderChange
}: {
  familyCounts: ResultFamilyCounts;
  familyFilter: ResultFamilyFilter;
  filterText: string;
  filteredCount: number;
  result: SessionResult;
  totalCount: number;
  page: ResultPage;
  pageSize: number;
  onFamilyFilterChange: (value: ResultFamilyFilter) => void;
  onFilterChange: (value: string) => void;
  onPageSizeChange: (value: number) => void;
  onPreviousPage: () => void;
  onNextPage: () => void;
  selectionEntityId: string | null;
  selectionOnly: boolean;
  onSelectionOnlyChange: (value: boolean) => void;
  frameCounts: ReadonlyMap<string, number>;
  frameFilter: string;
  onFrameFilterChange: (value: string) => void;
  /** The table's order; with no handler, no order is offered. */
  sortOrder?: ResultSortOrder;
  onSortOrderChange?: (value: ResultSortOrder) => void;
}) {
  const visibleFamilyOptions = RESULT_FAMILY_OPTIONS.filter(
    (option) => option.id === "all" || familyCounts[option.id as ResultFamily] > 0
  );
  const unitPolicy = buildResultUnitPolicy(result);

  return (
    <section className="result-controls" aria-label="Result filtering" data-testid="result-controls">
      <div className="report-line" data-testid="result-unit-policy">
        <span>Source result units</span>
        <strong>
          {unitPolicy.result_units.length > 0 ? unitPolicy.result_units.join(", ") : "none"} · {unitPolicy.result_row_count} rows ·
          entered units preserved; displayed quantities follow the display preference where available
        </strong>
      </div>
      <div className="result-family-row" role="group" aria-label="Result family filter">
        {visibleFamilyOptions.map((option) => {
          const count = option.id === "all" ? familyCounts.total : familyCounts[option.id as ResultFamily];
          const isActive = option.id === familyFilter;
          return (
            <button
              aria-pressed={isActive}
              className={isActive ? "result-family-active" : undefined}
              data-testid={`result-family-${option.id}`}
              key={option.id}
              onClick={() => onFamilyFilterChange(option.id)}
              type="button"
            >
              <span>{option.label}</span>
              <strong data-testid={`result-family-count-${option.id}`}>{count}</strong>
            </button>
          );
        })}
      </div>
      {frameCounts.size > 1 ? (
        <div className="result-family-row" role="group" aria-label="Result frame filter" data-testid="result-frame-filter">
          {[ALL_FRAMES, ...frameCounts.keys()].map((frame) => {
            const isActive = frame === frameFilter;
            const count = frame === ALL_FRAMES ? [...frameCounts.values()].reduce((sum, value) => sum + value, 0) : frameCounts.get(frame) ?? 0;
            return (
              <button
                aria-pressed={isActive}
                className={isActive ? "result-family-active" : undefined}
                data-testid={`result-frame-${frame}`}
                key={frame}
                onClick={() => onFrameFilterChange(frame)}
                title={frame === ALL_FRAMES ? "Rows in every frame" : `Only rows stated in the ${frameLabel(frame).toLowerCase()} frame; values are shown as published, never re-projected`}
                type="button"
              >
                <span>{frame === ALL_FRAMES ? "All frames" : frameLabel(frame)}</span>
                <strong>{count}</strong>
              </button>
            );
          })}
        </div>
      ) : null}
      <div className="result-filter-row">
        <label>
          <Search size={14} aria-hidden="true" />
          <span>Filter results</span>
          <input
            aria-label="Filter result rows"
            data-testid="result-filter-input"
            onChange={(event) => onFilterChange(event.target.value)}
            placeholder="ID, entity, component, location, or basis"
            type="search"
            value={filterText}
          />
        </label>
        <span data-testid="result-filter-summary">
          {filteredCount} of {totalCount} results match filter
        </span>
        <button
          aria-label="Clear result filter"
          data-testid="clear-result-filter"
          disabled={!filterText}
          onClick={() => onFilterChange("")}
          type="button"
        >
          <X size={14} aria-hidden="true" />
        </button>
        <button
          aria-pressed={selectionOnly}
          className={selectionOnly ? "result-family-active" : undefined}
          data-testid="result-selection-only"
          disabled={!selectionEntityId && !selectionOnly}
          onClick={() => onSelectionOnlyChange(!selectionOnly)}
          title={selectionEntityId ? `Show only the rows stated for ${selectionEntityId}; the table follows the selection` : "Select a model entity to show its rows"}
          type="button"
        >
          Selected entity only{selectionOnly ? `: ${selectionEntityId ?? "none selected"}` : ""}
        </button>
      </div>
      {onSortOrderChange ? <ResultSortControl order={sortOrder} onChange={onSortOrderChange} /> : null}
      {selectionOnly && !selectionEntityId ? (
        <p role="status" className="muted" data-testid="result-selection-only-empty">
          No model entity is selected, so no rows are shown. Select an entity, or turn off "Selected entity only" to remove the selection restriction; the other table filters still apply.
        </p>
      ) : null}
      <div className="result-page-row" aria-label="Result page controls">
        <label className="result-page-size">
          <span>Rows</span>
          <select
            aria-label="Rows per result page"
            data-testid="result-page-size"
            onChange={(event) => onPageSizeChange(Number(event.target.value))}
            value={pageSize}
          >
            {RESULT_PAGE_SIZE_OPTIONS.map((option) => (
              <option key={option} value={option}>
                {option}
              </option>
            ))}
          </select>
        </label>
        <span data-testid="result-page-summary">{resultPageText(page, filteredCount)}</span>
        <div className="result-page-actions">
          <button
            aria-label="Previous result page"
            data-testid="previous-result-page"
            disabled={page.pageIndex === 0}
            onClick={onPreviousPage}
            type="button"
          >
            <ChevronLeft size={14} aria-hidden="true" />
            Previous
          </button>
          <button
            aria-label="Next result page"
            data-testid="next-result-page"
            disabled={page.pageIndex >= page.pageCount - 1}
            onClick={onNextPage}
            type="button"
          >
            Next
            <ChevronRight size={14} aria-hidden="true" />
          </button>
        </div>
      </div>
    </section>
  );
}

function buildResultUnitPolicy(result: SessionResult) {
  const resultUnits = [...new Set(resultUnitsOf(result))].sort(compareResultUnits);

  return {
    evidence_id: "unit-policy-evidence:result-view-preview",
    unit_system_ref: "unit-system:dec-018-si-dual-display",
    source_result_ref: result.run_id,
    storage_convention: "entered_units_preserved",
    result_units: resultUnits,
    result_row_count: resultRowCount(result),
    conversion_policy: "result_view_preserves_result_row_units_without_conversion",
    conversion_performed: false,
    decision_basis_refs: ["DEC-018", "DEL-02-02", "DEL-07-05"],
    private_payload_included: false,
    protected_content_included: false
  };
}

function compareResultUnits(left: string, right: string) {
  const leftIndex = RESULT_UNIT_DISPLAY_ORDER.indexOf(left);
  const rightIndex = RESULT_UNIT_DISPLAY_ORDER.indexOf(right);
  if (leftIndex >= 0 && rightIndex >= 0) return leftIndex - rightIndex;
  if (leftIndex >= 0) return -1;
  if (rightIndex >= 0) return 1;
  return left.localeCompare(right);
}

type EndpointPairExport = (values: NonNullable<ResultInterpretation["endpoint_pair"]>["values"]) => Promise<CsvExport>;

function ResultDetail({ interpretation, result, recordedTableRead, exportEndpointPair }: { interpretation: ResultInterpretation | null; result: MechanicsResult | null; recordedTableRead: RecordedBinding | null; exportEndpointPair?: EndpointPairExport }) {
  if (!interpretation) {
    return (
      <section className="result-detail-panel" aria-label="Result detail" data-testid="result-detail-panel">
        <h3>Result Detail</h3>
        <p className="muted">Select a computed result row to inspect recovery context and review boundary.</p>
      </section>
    );
  }

  return (
    <section className="result-detail-panel" aria-label="Result detail" data-testid="result-detail-panel">
      <h3>Result Detail</h3>
      <dl>
        <DetailLine label="Result" value={interpretation.result_id} testId="selected-result-id" />
        <DetailLine label="Family" value={interpretation.family} />
        <DetailLine label="Entity ref" value={interpretation.entity_ref} testId="selected-result-entity-ref" />
        <DetailLine label="Value" value={<SemanticResultQuantity result={result} recordedTableRead={recordedTableRead} id={interpretation.result_id} fallback={interpretation.value_label} />} />
        {(() => {
          // The exact value as stored, in its stored unit, whatever the display units (a stored -0 stays -0).
          const row = result?.results.find((item) => item.id === interpretation.result_id);
          return row ? <DetailLine label="Stored value" value={`${storedValueText(row.value)} ${row.unit}`} testId="selected-result-stored-value" /> : null;
        })()}
        <DetailLine label="Component" value={interpretation.component} testId="selected-result-component" />
        <DetailLine label="Coordinate system" value={interpretation.coordinate_system} testId="selected-result-coordinate-system" />
        <DetailLine label="Location" value={interpretation.location} testId="selected-result-location" />
        <DetailLine label="Recovery basis" value={interpretation.recovery_basis} testId="selected-result-recovery-basis" />
        <DetailLine label="Sign convention" value={interpretation.sign_convention} testId="selected-result-sign-convention" />
        {(() => {
          // W-15 slice d (DEL-03-05 Design §5): a component body's row is a reference-section stress.
          const body = result?.results.find((row) => row.id === interpretation.result_id)?.component_body;
          return body ? <DetailLine label="Component body" value={componentBodyNotice(interpretation.entity_ref, body)} testId="selected-result-component-body" /> : null;
        })()}
        <DetailLine
          label="Source results"
          value={
            interpretation.source_result_refs.length > 0
              ? interpretation.source_result_refs.join(", ")
              : "not a combined result"
          }
          testId="selected-result-source-refs"
        />
        <DetailLine
          label="Diagnostics"
          value={
            interpretation.linked_diagnostics.length > 0
              ? interpretation.linked_diagnostics.map((item) => item.id ?? item.code).join(", ")
              : "none linked"
          }
        />
        <DetailLine
          label="Knowledge"
          value={
            interpretation.linked_knowledge.length > 0
              ? interpretation.linked_knowledge.map((item) => item.id).join(", ")
              : "none linked"
          }
        />
        <DetailLine
          label="Source run"
          value={`${interpretation.source_run.audit_ref}; ${interpretation.source_run.run_id}; ${interpretation.source_run.result_hash_count} result value hashes`}
        />
        <DetailLine
          label="Envelope hash"
          value={interpretation.source_run.envelope_hash_available ? "available" : "not available"}
        />
        <DetailLine label="Boundary" value={interpretation.professional_boundary} />
      </dl>
      {interpretation.endpoint_pair ? <EndpointPairTable interpretation={interpretation} result={result} recordedTableRead={recordedTableRead} exportEndpointPair={exportEndpointPair} /> : null}
    </section>
  );
}

function EndpointPairTable({ interpretation, result, recordedTableRead, exportEndpointPair }: { interpretation: ResultInterpretation; result: MechanicsResult | null; recordedTableRead: RecordedBinding | null; exportEndpointPair?: EndpointPairExport }) {
  if (!interpretation.endpoint_pair) return null;
  const values = interpretation.endpoint_pair.values;

  return (
    <section className="endpoint-pair" aria-label="Endpoint pair results" data-testid="endpoint-pair-table">
      <h4>Endpoint Pair</h4>
      {exportEndpointPair ? <CsvExportControl tableLabel="Endpoint pair results" testId="endpoint-pair-export-csv" build={() => exportEndpointPair(values)} /> : null}
      <table data-csv-export={ENDPOINT_PAIR_CSV_KIND}>
        <thead>
          <tr>
            <th>Location</th>
            <th>Result</th>
            <th>Value</th>
          </tr>
        </thead>
        <tbody>
          {interpretation.endpoint_pair.values.map((item) => (
            <tr key={item.result_id}>
              <td>{item.location}</td>
              <td>{item.result_id}</td>
              <td><SemanticResultQuantity result={result} recordedTableRead={recordedTableRead} id={item.result_id} fallback={item.value_label} /></td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

function DetailLine({ label, value, testId }: { label: string; value: ReactNode; testId?: string }) {
  return (
    <div data-testid={testId}>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}

export function MechanicsGapLedger({ gaps }: { gaps: MechanicsGap[] }) {
  return (
    <section className="mechanics-gap-ledger" aria-label="Mechanics gap ledger" data-testid="mechanics-gap-ledger">
      <h3>Mechanics Gap Ledger</h3>
      <div className="gap-list">
        {gaps.map((gap) => (
          <article key={gap.id} data-testid={gap.id}>
            <strong>{gap.capability}</strong>
            <small>{gap.status.replaceAll("_", " ")}</small>
            <p>{gap.review_note}</p>
          </article>
        ))}
      </div>
    </section>
  );
}

export type NavigatorStep = Readonly<{ axis: NavigatorAxis; delta: 1 | -1 }>;
export const NAVIGATOR_AXIS_NOUN: Readonly<Record<NavigatorAxis, string>> = Object.freeze({
  kind: "table kind",
  case: "load case or combination",
  entity: "support or element"
});
const NAVIGATOR_AXIS_LABEL: Readonly<Record<NavigatorAxis, string>> = Object.freeze({
  kind: "Table",
  case: "Case",
  entity: "Support or element"
});

function kindLabel(kind: ResultFamilyFilter): string {
  return kind === "all" ? "All kinds" : RESULT_FAMILY_OPTIONS.find((option) => option.id === kind)?.label ?? kind;
}

/** A case's label with its stated numerical health (`statedCase`, REQ-023) where the table badges
 * rows and the case is not stated as one whose solver checks found no problem, so a stepped-to case
 * never reads as passed when it is not. */
function navigatorCaseText(item: NavigatorCase | null, health: NumericalHealthView | null, marks: ReadonlyMap<string, TestCaseMark> = new Map()): string {
  if (!item) return "All cases";
  const stated = item.basis ? rowStatedCase(health, { basis_ref: item.basis }) : null;
  const label = withTestCaseMark(item.label, marks, item.basis);
  return stated && !stated.passed ? `${label} (numerical health: ${stated.words})` : label;
}

/** DEL-05-01 REQ-014: under the case selector, the chosen test case's mark in words; with every
 * case shown, which cases are test cases. Nothing about the test's acceptance is said. */
function TestCaseNote({ chosen, marks }: { chosen: NavigatorCase | null; marks: ReadonlyMap<string, TestCaseMark> }) {
  if (marks.size === 0) return null;
  const mark = chosen?.basis?.ref_type === "load_case" ? marks.get(chosen.basis.ref_id) ?? null : null;
  if (mark) {
    return (
      <p className="results-test-case-note" data-testid="results-navigator-case-test">
        <strong>Hydrostatic test case.</strong> {testCaseMarkText(mark)} These results are the mechanics of the case under the test condition.
      </p>
    );
  }
  if (chosen) return null;
  // Ids as the record gives them: stripping a prefix can make distinct cases look alike.
  const ids = [...marks.keys()];
  return (
    <p className="muted" data-testid="results-navigator-case-test">
      {ids.length === 1 ? `${ids[0]} is a hydrostatic test case` : `${ids.join(", ")} are hydrostatic test cases`}; choose {ids.length === 1 ? "it" : "one"} to read its test condition.
    </p>
  );
}

/** A1: the results navigator's three steppers and its live position line (Design
 * `results-navigator.md` §2 to §5). Each Previous and Next button is the visible route of its
 * key chord; at an end the button stays focusable, is marked unavailable and does nothing. */
export function ResultsNavigator({
  kinds, kind, cases, caseKey, entities, entity, entityFromSelection = false, currentRowId, rowCount, selectionOnlyWithoutEntity, health, endNotice, canStep, onStep, onChooseCase, entitiesReading = null, rowsReading = false, contractEvidence = null
}: {
  kinds: readonly ResultFamilyFilter[];
  kind: ResultFamilyFilter;
  cases: readonly NavigatorCase[];
  caseKey: string;
  entities: readonly string[];
  entity: string | null;
  /** The entity is the model selection made elsewhere (not a step or a chosen result row): where it
   * has no rows in this table the stepper shows none chosen and the status names the selection. */
  entityFromSelection?: boolean;
  currentRowId: string | null;
  rowCount: number;
  selectionOnlyWithoutEntity: boolean;
  health: NumericalHealthView | null;
  endNotice: string | null;
  canStep: (axis: NavigatorAxis, delta: 1 | -1) => boolean;
  onStep: (axis: NavigatorAxis, delta: 1 | -1) => void;
  onChooseCase: (caseKey: string) => void;
  /** A native result's entity list while it is read or refused (null: the list is the one given). */
  entitiesReading?: string | null;
  /** A native result's rows are still being read: the position line says so, not "no rows". */
  rowsReading?: boolean;
  /** The result's `contract_evidence`, from which a chosen load case states its pressure
   * elongation (RT-L2); a combination states nothing of its own. */
  contractEvidence?: unknown;
}) {
  const chosenCase = cases.find((item) => item.key === caseKey) ?? null;
  const elongation = pressureElongationLabel(contractEvidence, chosenCase?.basis ?? null);
  const marks = useMemo(() => testCaseMarks(contractEvidence), [contractEvidence]);
  const caseText = navigatorCaseText(chosenCase, health, marks);
  const entityIndex = entity === null ? -1 : entities.indexOf(entity);
  // A selection made elsewhere with no rows here is not this table's position: none is chosen.
  const selectionWithoutRows = entity !== null && entityFromSelection && entitiesReading === null && entityIndex < 0;
  const positions: Readonly<Record<NavigatorAxis, string>> = {
    kind: `${kindLabel(kind)} (${kinds.indexOf(kind) + 1} of ${kinds.length})`,
    case: `${caseText} (${caseKey === ALL_CASES ? 1 : cases.indexOf(chosenCase!) + 2} of ${cases.length + 1})`,
    entity: entitiesReading !== null
      ? `${entity ?? "None chosen"}; ${entitiesReading}`
      : entity === null || selectionWithoutRows
        ? `None chosen; ${entities.length} in this table`
        : entityIndex < 0 ? `${entity}: no rows in this table` : `${entity} (${entityIndex + 1} of ${entities.length})`
  };
  const table = `${kindLabel(kind)}, ${caseText}`;
  const where = selectionOnlyWithoutEntity
    ? "No model entity is selected, so no rows are shown."
    : rowsReading
      ? `${table}: reading the rows natively…`
      : rowCount === 0
      ? `No rows of ${kind === "all" ? "any kind" : kindLabel(kind)} are stated for ${caseKey === ALL_CASES ? "any case" : caseText} under the current filters.`
      : entity === null
        ? `${table}: ${rowCount} rows.`
        : selectionWithoutRows
          ? `${table}: ${rowCount} rows. The model selection ${entity} has no rows in this table.`
        : currentRowId
          ? `${table}: ${entity}, row ${currentRowId}.`
          : `${table}: ${entity} has no rows here.`;
  const stepper = (axis: NavigatorAxis, control?: ReactNode) => {
    const button = (delta: 1 | -1) => {
      const available = canStep(axis, delta);
      const name = `${delta > 0 ? "Next" : "Previous"} ${NAVIGATOR_AXIS_NOUN[axis]}`;
      const keys = delta > 0 ? NAVIGATOR_KEYS[axis].next : NAVIGATOR_KEYS[axis].previous;
      return (
        <button
          type="button"
          aria-label={name}
          aria-keyshortcuts={keys}
          aria-disabled={available ? undefined : true}
          data-testid={`results-navigator-${axis}-${delta > 0 ? "next" : "previous"}`}
          title={available ? `${name} (${keys})` : `${delta > 0 ? "Last" : "First"} ${NAVIGATOR_AXIS_NOUN[axis]} already shown (${keys})`}
          onClick={() => onStep(axis, delta)}
        >
          {delta > 0 ? <ChevronRight size={14} aria-hidden="true" /> : <ChevronLeft size={14} aria-hidden="true" />}
        </button>
      );
    };
    return (
      <div className="results-navigator-axis" role="group" aria-label={NAVIGATOR_AXIS_LABEL[axis]} data-testid={`results-navigator-${axis}`}>
        <span className="results-navigator-axis-label">{NAVIGATOR_AXIS_LABEL[axis]}</span>
        {button(-1)}
        {control}
        <span data-testid={`results-navigator-${axis}-position`}>{positions[axis]}</span>
        {button(1)}
      </div>
    );
  };
  return (
    <section className="result-controls results-navigator" aria-label="Results navigator" data-testid="results-navigator">
      {stepper("kind")}
      {stepper("case", cases.length > 0 ? (
        <select aria-label="Load case or combination" data-testid="results-navigator-case-select" value={caseKey} onChange={(event) => onChooseCase(event.target.value)}>
          <option value={ALL_CASES}>All cases</option>
          {cases.map((item) => <option key={item.key} value={item.key}>{navigatorCaseText(item, health, marks)}</option>)}
        </select>
      ) : null)}
      {elongation ? <p className="muted" data-testid="results-navigator-case-pressure-elongation">{elongation}</p> : null}
      {cases.length > 0 ? <TestCaseNote chosen={chosenCase} marks={marks} /> : null}
      {stepper("entity")}
      <p className="muted" role="status" data-testid="results-navigator-status">{endNotice ? `${endNotice} ` : ""}{where}</p>
    </section>
  );
}

/** The rows the text, family, frame and case filters admit, in result order. Exported as the
 * oracle of the native detail query's filter (`resultDetailParity.test.ts`). */
export function rowsUnderFilters(
  rows: MechanicsResult["results"],
  labels: RowLabels,
  filters: Readonly<{ filterText: string; familyFilter: ResultFamilyFilter; frame: string; caseKey: string; kind?: string | null }>
): MechanicsResult["results"] {
  return filterResults(rows, filters.filterText, filters.familyFilter, labels).filter((item) =>
    (!filters.kind || item.kind === filters.kind) &&
    (filters.frame === ALL_FRAMES || resultFrame(item) === filters.frame) &&
    (filters.caseKey === ALL_CASES || rowCaseKey(item) === filters.caseKey));
}

export function groupResults(resultItems: MechanicsResult["results"], labels: RowLabels) {
  const specs: { title: string; family: ResultFamily }[] = [
    { title: "Displacement", family: "displacement" },
    { title: "Rotation", family: "rotation" },
    { title: "Reaction", family: "reaction" },
    { title: "Force", family: "force" },
    { title: "Moment", family: "moment" },
    { title: "Stress", family: "stress" },
    { title: "Ratio", family: "ratio" },
    { title: "Other", family: "other" }
  ];

  return specs
    .map((spec) => ({
      title: spec.title,
      items: resultItems.filter((item) => resultFamilyKey(item, labels) === spec.family)
    }))
    .filter((group) => group.items.length > 0);
}

type ResultPage = {
  items: MechanicsResult["results"];
  pageIndex: number;
  pageCount: number;
  start: number;
  end: number;
};

/** Exported as the oracle of the native detail query's pages (`resultDetailParity.test.ts`). */
export function paginateResults(resultItems: MechanicsResult["results"], pageIndex: number, pageSize: number): ResultPage {
  const pageCount = Math.max(1, Math.ceil(resultItems.length / pageSize));
  const safePageIndex = Math.min(Math.max(pageIndex, 0), pageCount - 1);
  const startIndex = safePageIndex * pageSize;
  const endIndex = Math.min(startIndex + pageSize, resultItems.length);

  return {
    items: resultItems.slice(startIndex, endIndex),
    pageIndex: safePageIndex,
    pageCount,
    start: resultItems.length === 0 ? 0 : startIndex + 1,
    end: endIndex
  };
}

/** Exported as the oracle of the native summary's counts (`resultSummaryParity.test.ts`). */
export function countResultFamilies(resultItems: MechanicsResult["results"], labels: RowLabels): ResultFamilyCounts {
  const counts: ResultFamilyCounts = { ...EMPTY_RESULT_FAMILY_COUNTS, total: resultItems.length };
  for (const item of resultItems) {
    counts[resultFamilyKey(item, labels)] += 1;
  }
  return counts;
}

export const ALL_FRAMES = "all";
const UNSTATED_FRAME = "unstated";
const FRAME_LABELS: Readonly<Record<string, string>> = {
  element_local: "Element local",
  global: "Global",
  pipe_section: "Pipe section",
  connector_axes_q: "Connector axes",
  reduced_system: "Reduced system",
  solver_iteration: "Solver iteration",
  [UNSTATED_FRAME]: "Not stated"
};

/** The frame a row states its value in (`metadata.coordinate_system`); rows that state none
 * are "unstated". Read from the row, never inferred from its kind. */
export function resultFrame(item: MechanicsResult["results"][number]): string {
  const frame = item.metadata?.coordinate_system;
  return typeof frame === "string" && frame.trim() ? frame : UNSTATED_FRAME;
}

export function frameLabel(frame: string): string {
  return FRAME_LABELS[frame] ?? frame;
}

/** Row counts per frame, element local and global first, then the others by name. */
export function countResultFrames(items: MechanicsResult["results"]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const item of items) counts.set(resultFrame(item), (counts.get(resultFrame(item)) ?? 0) + 1);
  const order = (frame: string) => frame === "element_local" ? 0 : frame === "global" ? 1 : frame === UNSTATED_FRAME ? 3 : 2;
  return new Map([...counts].sort(([a], [b]) => order(a) - order(b) || a.localeCompare(b)));
}

function filterResults(
  resultItems: MechanicsResult["results"],
  filterText: string,
  familyFilter: ResultFamilyFilter,
  labels: RowLabels
): MechanicsResult["results"] {
  const query = filterText.trim().toLowerCase();

  return resultItems.filter((item) => {
    if (familyFilter !== "all" && resultFamilyKey(item, labels) !== familyFilter) return false;
    if (!query) return true;
    const searchable = [
      item.id,
      item.kind,
      item.entity_ref,
      item.unit,
      String(item.value),
      item.basis_ref?.ref_type,
      item.basis_ref?.ref_id,
      item.metadata?.component,
      item.metadata?.coordinate_system,
      item.metadata?.location,
      item.metadata?.basis,
      item.metadata?.sign_convention,
      ...(item.source_result_refs ?? [])
    ]
      .filter((value): value is string => Boolean(value))
      .join(" ")
      .toLowerCase();
    return searchable.includes(query);
  });
}

function resultFamilyKey(result: MechanicsResult["results"][number], labels: RowLabels): ResultFamily {
  return labels.family(result) as ResultFamily;
}
/** A row's readout, its dimension read under the run's table (RT-A4 §10.4: a reopened run recorded
 * before RT-A4 passes its recorded table; a current result passes none). */
function SemanticResultQuantity({result,recordedTableRead,id,fallback}:{result:MechanicsResult|null;recordedTableRead:RecordedBinding|null;id:string;fallback:string}) {
  const row=result?.results.find(x=>x.id===id);
  return row?<QuantityReadout quantity={{value:row.value,unit:row.unit,dimension_id:semanticDimension(row, result ?? undefined, recordedTableRead)??"unknown"}}/>:<span>{fallback}</span>;
}

function hasResultSemanticToken(value: string, expected: string): boolean {
  return value.split(/[^a-z0-9]+/).includes(expected);
}

/* -------------------------------------------------------------------------- *
 * Numerical health
 * -------------------------------------------------------------------------- */
/** A reopened run's indicator: read with the reader's findings for the result alone (no
 * model, so the verdict-only flag cannot hold) and no hold. Release exit criterion 18: with the model
 * the result is read with (`supportModel`), each nonlinear case's support-state line, from the
 * reader's standing record, as the live path shows it; without one, none. */
export function standaloneNumericalHealth(result: MechanicsResult, recordedTableRead: RecordedBinding | null, supportModel: PreviewModel | null = null): NumericalHealthView | null {
  let findings: readonly string[] | null = null, eligible = false;
  try { const standing = recordedTableRead ? recordedResultStanding(result, recordedTableRead) : numericalResultStanding(result); findings = standing.findings; eligible = standing.eligible; } catch { return null; }
  // Release exit criterion 18, fail closed: no line only where the model is known to have no nonlinear
  // support or the reader's record gives the case an outcome that takes none. Confirmations are read
  // with today's reader, which refuses a run recorded under an older formulation; such a run, and one
  // read with no model, shows the could-not-be-read line.
  const supportStates = supportStatesFor(supportModel, () => {
    if (!supportModel) return null;
    const reading = reportStanding(result, supportModel);
    return reading.readability.readable && reading.readability.solved ? reading.numerical_standing : null;
  });
  // Read without a model: the findings this reading raises of itself are the reading's (REQ-023).
  return numericalHealthView(readNumericalHealth(result, findings), { eligible, verdictHold: false, supportStates, recoveredCases: recoveredCaseIds(result), documentStatus: result.numerical_quality?.status, findings: findings ?? [], readWithoutModel: true });
}
/** The indicator only where its route agrees with the result's route; otherwise none
 * (today's text). */
export function routeHealth(route: string, health: NumericalHealthView | null | undefined): NumericalHealthView | null {
  if (!health) return null;
  if (health.route === "pressure_source") return route === "pressure_source" ? health : null;
  return route === "preview_physics" || route === "pressure" ? health : null;
}

export function NumericalHealthBadgeText({ badge, text, testId }: { badge: NumericalHealthBadge; text: string; testId?: string }) {
  return <span className={`numerical-health-badge numerical-health-${badge}`} data-badge={badge} data-testid={testId}>{text}</span>;
}

export function RowHealthBadge({ health, item }: { health: NumericalHealthView | null; item: MechanicsResult["results"][number] }) {
  // No row badge on the pressure-source route: those rows' values are the producer's recovery.
  // No mark on a row whose case is stated as one the solver's checks found no problem with; a row
  // whose case is sensitive, unresolved, failed, not assessed or not numerically eligible keeps its
  // mark (`statedCase`, REQ-023).
  const stated = rowStatedCase(health, item);
  if (!stated || stated.passed) return null;
  return <small> <NumericalHealthBadgeText badge={stated.badge} text={stated.words} testId={`result-row-health-${item.id}`} /></small>;
}

export function NumericalHealthDetail({ health, resolveCauseLocation, onSelectCauseLocation, onShowDiagnostic }: {
  health: NumericalHealthView;
  resolveCauseLocation?: (location: NumericalHealthLocation) => EntityRef | null;
  onSelectCauseLocation?: (entity: EntityRef) => void;
  onShowDiagnostic?: (diagnosticId: string) => void;
}) {
  return (
    // Collapsed when every load case is stated as one the solver's checks found no problem with; open otherwise.
    <details className="result-detail-panel numerical-health-detail" aria-label={DETAIL_SECTION_LABEL} data-testid="numerical-health-detail" open={health.cases.some((c) => !c.passed) || health.cases.length === 0}>
      <summary>{DETAIL_SECTION_LABEL}</summary>
      {/* REQ-023: every use carries the boundary sentence, once, whatever the cases' states. */}
      <p data-testid="numerical-health-boundary">{BOUNDARY_SENTENCE}</p>
      {health.cases.map((c) => (
        <article key={c.caseId} data-testid={`numerical-health-case-${c.caseId}`}>
          <h4>{c.caseId} <NumericalHealthBadgeText badge={c.badge} text={c.headline} testId={`numerical-health-case-badge-${c.caseId}`} /></h4>
          <p data-testid={`numerical-health-case-text-${c.caseId}`}>{c.sentences.join(" ")}</p>
          {c.conditioning ? <p data-testid={`numerical-health-case-conditioning-${c.caseId}`}>{c.conditioning}</p> : null}
          {c.supportStates ? <p data-testid={`numerical-health-case-support-states-${c.caseId}`}>{c.supportStates.text}</p> : null}
          {/* The solver's quoted reason, directly beneath the statement that says it is quoted below. */}
          {c.supportStates?.detail ? <blockquote data-testid={`numerical-health-case-support-states-detail-${c.caseId}`}>{c.supportStates.detail}</blockquote> : null}
          {c.locations.length > 0 ? (
            <div data-testid={`numerical-health-case-locations-${c.caseId}`}>
              <span>{LOCATED_CAUSES_LABEL}: </span>
              <ul>
                {c.locations.map((location, index) => {
                  const entity = location.kind === "text" ? null : resolveCauseLocation?.(location) ?? null;
                  return (
                    <li key={`${index}:${locationText(location)}`}>
                      {entity && onSelectCauseLocation
                        ? <button type="button" className="link-button" data-testid={`numerical-health-location-${c.caseId}-${index}`} onClick={() => onSelectCauseLocation(entity)}>{locationText(location)}</button>
                        : <span data-testid={`numerical-health-location-${c.caseId}-${index}`}>{locationText(location)}</span>}
                    </li>
                  );
                })}
              </ul>
            </div>
          ) : null}
          {c.integrityDiagnosticId && onShowDiagnostic ? (
            <button type="button" data-testid={`numerical-health-show-diagnostic-${c.caseId}`} onClick={() => onShowDiagnostic(c.integrityDiagnosticId!)}>{SHOW_SOLVER_DIAGNOSTIC}</button>
          ) : null}
        </article>
      ))}
      {health.combinations.map((m) => (
        <article key={m.combinationId} data-testid={`numerical-health-combination-${m.combinationId}`}>
          <h4>{m.combinationId} <NumericalHealthBadgeText badge={m.badge} text={m.words} testId={`numerical-health-combination-badge-${m.combinationId}`} /></h4>
          <p>{m.text}</p>
        </article>
      ))}
    </details>
  );
}

/**
 * A route's standing line with its published limitations set out one per line. The text is
 * exactly the joined sentence (lead, each limitation, the closing sentence, single spaces), so
 * nothing is shortened, reordered or hidden; only the layout makes each limitation readable.
 */
function StandingStatement({ lead, limitations, close }: { lead: string; limitations: readonly string[]; close: string }) {
  return (
    <>
      <span className="result-standing-lead">{lead}</span>{" "}
      {limitations.length === 0 ? " " : limitations.map((text, index) => (
        <span key={index} className="result-standing-limitation">{text}{" "}</span>
      ))}
      <span className="result-standing-close">{close}</span>
    </>
  );
}
