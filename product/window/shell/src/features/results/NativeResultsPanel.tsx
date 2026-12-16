/** C1 native custody, slice 4 (DEL-04-05 `c1-native-custody-plan.md`): the results panel for a
 * result held natively. Its counts, frames and cases are S's (`results_panel`, the ports of
 * `countResultFamilies`, `countResultFrames` and `navigatorCases`); its rows are one bounded native
 * page under the panel's filters (`panelDetailFilter`), clamped to the last page from the query's
 * total as `paginateResults` clamps; each page's labels come from one batched native row-semantics
 * call; the selected row, its endpoint pair and the intensified-row notice come by bounded native
 * lookup or query. A query the native host refuses for its arguments (a lone surrogate in a search,
 * `INGRESS-ARGS-INVALID`) is shown as that typed refusal, never as no rows. The webview holds one
 * page of rows, never the envelope.
 *
 * The results navigator (DEL-07-05 `results-navigator.md`) steps all three axes as `ResultsPanel`
 * does: kinds and cases from S; supports and elements from the native navigator query
 * (`query_preview_mechanics_job_navigator`: the distinct entities of the rows the filters admit,
 * other than "Selected entity only", in first-publication order, with each one's first row), so a
 * step lands on the first matching published row, on its native page, without reading every row
 * here. A step whose list is still being read waits for it; a reply for a step, filter or result
 * that is no longer current is discarded. A group's CSV is written through the native stream in
 * pages (`resultGroupCsvStream`), byte for byte the CSV the full rows would give. */
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { awaitsSolveFirstPage, cancelSolveFirstPage, markSolveFirstPageCommitted } from "../../services/solveTimeline";
import { CsvExportControl } from "../result-export/CsvExportControl";
import { CSV_SOFTWARE_VERSION, csvAnalysisRoute, csvModelHash, csvResultHash } from "../result-export/csvProvenance";
import { CSV_NOT_RECORDED } from "../result-export/csvTable";
import type { CsvExport, CsvStreamExport } from "../result-export/CsvExportControl";
import { displayConversionBasis, ENDPOINT_PAIR_CSV_KIND, endpointPairCsv, resultGroupCsvKind, type ResultRowsCsvRow } from "./resultRowsCsv";
import { resultGroupCsvStream } from "./resultGroupCsvStream";
import { canSurfaceRevealNow } from "../workspace/surfaceReveal";
import { useDisplayQuantityResolver, type DisplaySourceQuantity } from "../display-units";
import { ResultQualifications } from "./ResultQualifications";
import { knownSemanticNotices, PREVIEW_ALONG_DIRECTION_KIND, resultRowLabel } from "./knownSemanticLimitations";
import { BOUNDARY_SENTENCE } from "./numericalHealthText";
import { nativeSupportStates, numericalHealthLead, ordinarySolveLead, recoveredCaseIds } from "./integrityStatus";
import { rowHealthCell, rowStandingCell, rowStandingWords } from "./summaryStanding";
import { gatedState, numericalHealthView, parseNumericalHealth, rowStatedCase, type NumericalHealthLocation, type NumericalHealthView } from "./numericalHealth";
import { testCaseMarks, withTestCaseMark } from "./hydrostaticTestMark";
import { ALL_CASES, isNavigatorExcludedTarget, navigatorKeyStep, rowCaseLabel, stepIndex, type NavigatorAxis, type NavigatorCase } from "./resultsNavigator";
import type { ResultSortOrder } from "./resultSort";
import { BreakableRef, ResultExactValueNote, ResultStandingDisclosure, ResultValueReadout, storedValueText } from "./resultTableParts";
import { mechanicsGaps } from "./resultInterpretation";
import type { ResultsViewRequest } from "./ResultsPanel";
import {
  ALL_FRAMES,
  DEFAULT_RESULT_PAGE_SIZE,
  frameLabel,
  GoverningRatioState,
  groupResults,
  MechanicsGapLedger,
  NumericalHealthBadgeText,
  NAVIGATOR_AXIS_NOUN,
  NumericalHealthDetail,
  RESULT_FAMILY_OPTIONS,
  ResultControls,
  ResultsNavigator,
  resultFrame,
  RowHealthBadge,
  resultViewIdentity,
  routeHealth,
  SectionBasisHeadlines,
  type NavigatorStep,
  type ResultFamilyFilter
} from "./ResultsPanel";
import {
  isNativeAnalysisRun,
  lookupNativeRows,
  nativeCustody,
  NativeQueryRefused,
  nativeQueryInvoke,
  queryNativeNavigator,
  queryNativeRows,
  readNativeRowSemantics,
  type NativeCustody,
  type NativeResult,
  type SessionAnalysisRun
} from "../../services/nativeResult";
import { panelDetailFilter, resultRowPages, type DetailFilter, type DetailRow, type NavigatorAxisRead, type RowSemanticsOutcome } from "../../services/resultDetail";
import { nativeFailureText } from "../../services/nativeIngress";
import type { DesignKnowledge, EntityRef, MechanicsResult, PreviewModel } from "../../types";
import type { RowLabels } from "./resultSemantics";
import { displayRoute, sameContractBinding, type RowSemantics } from "./resultReader";
import { isRetainedRoute } from "./numericalResultQuality";
import { retainedPrecisionStandingText } from "./retainedPrecisionStanding";
import { recordedTableLabel, type RecordedBinding } from "../../services/recordedPreRtA4";
import { RotationGroupNote } from "./sectionRotationNote";

type Row = MechanicsResult["results"][number];
type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const PREVIEW_INTENSIFIED_KIND = "preview_intensified_bending_stress";
/** The navigator lists a panel keeps (one per filter it stepped through recently). */
const NAVIGATOR_LISTS_KEPT = 4;
const FAMILY_BY_TITLE: Readonly<Record<string, string>> = { Displacement: "displacement", Rotation: "rotation", Reaction: "reaction", Force: "force", Moment: "moment", Stress: "stress", Ratio: "ratio", Other: "other" };

/** Labels over the rows of a page from their batched native semantics, as `semanticLabels` reads
 * them (a refused row's semantics throws the reader's refusal). */
function labelsOf(rows: readonly DetailRow[], outcomes: readonly RowSemanticsOutcome[]): RowLabels {
  const byRow = new Map<Row, RowSemanticsOutcome>();
  rows.forEach((entry, i) => byRow.set(entry.row, outcomes[i]));
  const semantics = (row: Row): RowSemantics => {
    const outcome = byRow.get(row);
    if (!outcome || !outcome.ok) throw new Error(outcome && !outcome.ok ? outcome.error.code : "ROW_SEMANTICS_UNREAD");
    return { signature: outcome.signature, complete_metadata: outcome.complete_metadata, canonical_metadata: outcome.canonical_metadata };
  };
  const signature = (row: Row) => semantics(row).signature;
  return {
    semantics,
    family: (row) => { try { const s = signature(row); return s?.category === "physical_quantity" ? s.family ?? "other" : "other"; } catch { return "other"; } },
    dimension: (row) => { try { return signature(row)?.derivative_target_dimension ?? null; } catch { return null; } },
    category: (row) => { try { return signature(row)?.category ?? "unknown"; } catch { return "integrity_failure"; } }
  };
}

/** A reopened run's own indicator, as `standaloneNumericalHealth` gives the whole-value panel one
 * when no health is passed (the historical panel): S's numerical health, read natively with the
 * restored run's standalone historical findings (`NativeCustody.historicalStanding`), presented
 * with its eligibility and no hold, and the document's own status (`documentStatus`). Display only;
 * none for a solve. */
function standaloneNativeHealth(custody: NativeCustody, documentStatus: unknown): NumericalHealthView | null {
  const standing = custody.historicalStanding;
  return standing ? numericalHealthView(parseNumericalHealth(custody.summary.header.numerical_health), { eligible: standing.eligible, verdictHold: false, supportStates: nativeSupportStates(custody.summary.header.support_confirmations, custody.supportConfirmations), recoveredCases: recoveredCaseIds({ contract_evidence: custody.summary.header.envelope?.contract_evidence }), documentStatus, findings: standing.findings, readWithoutModel: true }) : null;
}

/** A row read under a table other than the handle's (RT-A4 §10.4): refused, never read. */
const RECORDED_TABLE_REFUSED: RowSemanticsOutcome = Object.freeze({ ok: false, error: Object.freeze({ code: "SOURCE_RECORDED_BINDING_UNKNOWN", detail: null }) }) as RowSemanticsOutcome;

type PageState =
  | { status: "reading" }
  | { status: "ready"; key: string; total: number; offset: number; rows: readonly DetailRow[]; labels: RowLabels }
  | { status: "refused"; key: string; text: string };

/** One page of `limit` rows from `offset`, whole. A native page stops early (`truncated`) rather
 * than pass the response's byte limit. That can happen near the cap: the response budgets its
 * framing as well as the rows, so a source of 67,107,913 bytes under the 64 MiB limit returned 49 of
 * 50 rows. The panel never shows such a page as if it were full: it asks again from the row after
 * the last one returned until the page holds `limit` rows or the rows end. Pages stay fixed at
 * `limit` rows, and "Rows a–b of n; page i of k" stays true. A reply that cannot be part of one
 * page (a continuation with no rows before the page is full and the rows have ended, or a total
 * that changes between the answers) is refused, so no rows are shown under a wrong count. */
export async function readWholePage(result: NativeResult, filter: DetailFilter, offset: number, limit: number, sort: ResultSortOrder): Promise<{ total: number; offset: number; rows: readonly DetailRow[] }> {
  const first = await queryNativeRows(result, filter, offset, limit, sort);
  let rows: readonly DetailRow[] = first.rows;
  let read = first;
  while (read.truncated && rows.length < limit && offset + rows.length < first.total) {
    read = await queryNativeRows(result, filter, offset + rows.length, limit - rows.length, sort);
    if (read.total !== first.total) throw new Error(`the row count changed between the answers of one page (${first.total}, then ${read.total})`);
    if (read.rows.length === 0) throw new Error(`a page's continuation from row ${offset + rows.length + 1} returned no rows before the rows ended`);
    rows = [...rows, ...read.rows];
  }
  return { total: first.total, offset: first.offset, rows };
}

export function NativeResultsPanel({
  result,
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
  runIdentityKey = null,
  recordedTableRead = null,
  headline = null
}: {
  result: NativeResult;
  /** The headline numbers (`ResultsHeadline`), under the numerical-health line. */
  headline?: ReactNode;
  /** RT-A4 §10.4: a reopened run recorded before RT-A4 names the registry table it was read under
   * (the native reopen's, which this handle's native readers read under); the panel then classifies
   * and states it as read under that table, labelled as-recorded. A table other than the handle's is
   * refused (no route, no row semantics), never read under the current reader. */
  recordedTableRead?: RecordedBinding | null;
  knowledge: DesignKnowledge | null;
  analysisRun: SessionAnalysisRun | null;
  selectedResultId: string | null;
  onSelectResult: (resultId: string) => void;
  numericalHealth?: NumericalHealthView | null;
  resolveCauseLocation?: (location: NumericalHealthLocation) => EntityRef | null;
  onSelectCauseLocation?: (entity: EntityRef) => void;
  onShowDiagnostic?: (diagnosticId: string) => void;
  selectedEntity?: EntityRef | null;
  viewRequest?: ResultsViewRequest | null;
  model?: PreviewModel | null;
  exportAnalysisRun?: SessionAnalysisRun | null;
  /** Issue 588: the run's stored identity, under which the view state is held (`resultViewIdentity`). */
  runIdentityKey?: string | null;
}) {
  const displayResolver = useDisplayQuantityResolver();
  // A held group's Export CSV converts for the person's press (DEL-07-07, round one): the person's act.
  const exportResolver = useDisplayQuantityResolver({ act: true });
  const custody = nativeCustody(result);
  // RT-A4 §10.4: the native row semantics are read under the handle's held table; read under any
  // other table they are refused, as `recordedReaderRowSemantics` refuses a binding it does not read.
  const tableAgrees = sameContractBinding(custody.recordedTable ?? null, recordedTableRead);
  // `byPerson`: read for the person's own Export CSV (DEL-07-07, round one's S2), not for the table's showing.
  const semanticsOf = (ordinals: readonly number[], byPerson = false): Promise<readonly RowSemanticsOutcome[]> =>
    tableAgrees ? readNativeRowSemantics(result, ordinals, byPerson ? { act: true } : {}) : Promise.resolve(ordinals.map(() => RECORDED_TABLE_REFUSED));
  const tables = custody.summary.header.tables.results_panel as Json;
  // Issue 588: the page, kind filter and navigator entity are held with this view's identity (the
  // run's stored identity, else this handle's job id), never the run id distinct runs share.
  const viewKey = resultViewIdentity(result, runIdentityKey)!;
  // DEL-05-01 REQ-014: the result's own marks of its hydrostatic test cases.
  const testMarks = useMemo(() => testCaseMarks(result.contract_evidence), [result]);
  const [filterText, setFilterText] = useState("");
  const [selectionOnly, setSelectionOnly] = useState(false);
  const [frameFilter, setFrameFilter] = useState<string>(ALL_FRAMES);
  const [familyFilter, setFamilyFilter] = useState<string>("all");
  const [caseFilter, setCaseFilter] = useState<string>(ALL_CASES);
  const [pageSize, setPageSize] = useState<number>(DEFAULT_RESULT_PAGE_SIZE);
  // The table's order (`resultSort.ts`), asked of the native query; the CSV keeps publication order.
  const [sortOrder, setSortOrder] = useState<ResultSortOrder>("publication");
  const [pagePosition, setPagePosition] = useState<{ viewKey: string; index: number }>({ viewKey, index: 0 });
  const pageIndex = pagePosition.viewKey === viewKey ? pagePosition.index : 0;
  const setPageIndex = (next: number | ((current: number) => number)) => setPagePosition((current) => {
    const index = current.viewKey === viewKey ? current.index : 0;
    return { viewKey, index: typeof next === "function" ? next(index) : next };
  });
  const [appliedRequest, setAppliedRequest] = useState<number | null>(null);
  const [requestedKind, setKindFilter] = useState<{ viewKey: string; kind: string; standings: Readonly<Record<string, string>> } | null>(null);
  const kindFilter = requestedKind && requestedKind.viewKey === viewKey ? requestedKind : null;
  // A request is admitted for the view it names, never by the shared run id.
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
  const selectionEntityId = selectedEntity && selectedEntity.type !== "project" ? selectedEntity.id : null;
  const selectionOnlyWithoutEntity = selectionOnly && selectionEntityId === null;
  const familyCounts = tables.family_counts;
  const frameCounts = useMemo(() => new Map<string, number>((tables.frame_counts.counts as [string, number][]).map(([frame, count]) => [frame, count])), [tables]);
  const cases = tables.navigator_cases as NavigatorCase[];
  const activeFrame = frameFilter !== ALL_FRAMES && frameCounts.has(frameFilter) ? frameFilter : ALL_FRAMES;
  const activeCase = caseFilter !== ALL_CASES && cases.some((item) => item.key === caseFilter) ? caseFilter : ALL_CASES;
  const filter = useMemo(() => panelDetailFilter({
    filterText, familyFilter, frame: activeFrame, caseKey: activeCase, kind: kindFilter?.kind ?? null,
    selectionEntity: selectionOnly ? selectionEntityId : null
  }), [filterText, familyFilter, activeFrame, activeCase, kindFilter, selectionOnly, selectionEntityId]);
  const filterKey = JSON.stringify(filter);
  const requestKey = `${custody.jobId}\u0000${filterKey}\u0000${pageIndex}\u0000${pageSize}\u0000${sortOrder}`;
  const [pageState, setPageState] = useState<PageState>({ status: "reading" });
  useEffect(() => {
    if (selectionOnlyWithoutEntity) return;
    let live = true;
    (async () => {
      let read = await readWholePage(result, filter, pageIndex * pageSize, pageSize, sortOrder);
      // The native query returns an empty page past the end; the panel shows the last page, as
      // `paginateResults` clamps a page index from the row count.
      if (read.rows.length === 0 && read.total > 0) {
        const last = Math.max(0, Math.ceil(read.total / pageSize) - 1);
        read = await readWholePage(result, filter, last * pageSize, pageSize, sortOrder);
        if (live) setPageIndex(last);
      }
      const outcomes = read.rows.length ? await semanticsOf(read.rows.map((entry) => entry.ordinal)) : [];
      if (live) setPageState({ status: "ready", key: requestKey, total: read.total, offset: read.offset, rows: read.rows, labels: labelsOf(read.rows, outcomes) });
    })().catch((error) => {
      if (!live) return;
      setPageState({ status: "refused", key: requestKey, text: error instanceof NativeQueryRefused ? `The native result query was refused: ${error.message}` : `The result rows could not be read: ${nativeFailureText(error)}` });
    });
    return () => { live = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [requestKey, selectionOnlyWithoutEntity]);
  const current = pageState.status !== "reading" && pageState.key === requestKey ? pageState : null;
  const ready = current?.status === "ready" ? current : null;
  const filteredCount = selectionOnlyWithoutEntity ? 0 : ready?.total ?? 0;
  const pageCount = Math.max(1, Math.ceil(filteredCount / pageSize));
  const safeIndex = Math.min(pageIndex, pageCount - 1);
  const items = ready && !selectionOnlyWithoutEntity ? ready.rows.map((entry) => entry.row) : [];
  const page = { items, pageIndex: safeIndex, pageCount, start: filteredCount === 0 ? 0 : safeIndex * pageSize + 1, end: Math.min(safeIndex * pageSize + items.length, filteredCount) };
  const labels = ready?.labels ?? labelsOf([], []);
  const groups = groupResults(items, labels);
  // RT-A4 §10.4: a run recorded before RT-A4 is classified under its recorded table.
  const route = displayRoute(result, recordedTableRead);
  // DEL-07-05: the historical panel passes no health; a reopened run then shows its own (review F2).
  const ownHealth = useMemo(() => (numericalHealth === undefined ? standaloneNativeHealth(custody, result.numerical_quality?.status) : null), [numericalHealth, custody, result]);
  const health = routeHealth(route, numericalHealth === undefined ? ownHealth : numericalHealth);
  // The row labels apply to preview-physics-2 and its successors (a reopened successor included).
  const labelSource = ["preview_physics", "retained_preview_physics", "retained_physics"].includes(route) ? result : null;
  const intensified = useNativeKindPresence(result, PREVIEW_INTENSIFIED_KIND);
  // S-K1 R-6/R-7 (§7.1): the along-direction notice, by the same bounded native lookup.
  const alongDirection = useNativeKindPresence(result, PREVIEW_ALONG_DIRECTION_KIND);
  const notices = useMemo(() => knownSemanticNotices(result, recordedTableRead, { hasIntensified: intensified, hasAlongDirection: alongDirection }), [result, recordedTableRead, intensified, alongDirection]);
  const recovery = custody.recovery;
  const standingLine = (recordedTableRead ? `${recordedTableLabel(recordedTableRead)}. ` : "") + (route === "unsupported"
    ? "Unsupported numerical contract; historical values only. Needs recompute."
    // A native handle never registers a successor (a restored run's receipt is never registered).
    : isRetainedRoute(route) ? retainedPrecisionStandingText(result as never)
    : route === "pressure_source"
      ? `${ordinarySolveLead(result, gatedState(health))} Producer recovery receipt: ${String(recovery?.status ?? "unavailable")}. ${result.formulation_basis!.limitations.join(" ")} Current use is checked separately against the actual invocation and complete result evidence. Numerical checks do not establish engineering correctness.`
      : `${numericalHealthLead(result, gatedState(health))} ${result.formulation_basis!.limitations.join(" ")} Numerical checks do not establish engineering correctness.`);
  const csvRecord = isNativeAnalysisRun(exportAnalysisRun) || exportAnalysisRun === null ? exportAnalysisRun : null;
  const exportGroup = async (title: string): Promise<CsvStreamExport> => {
    // Every row the filters admit in this group, across all pages, by bounded native pages, written
    // through the native stream: one page of rows (and its text) held here at a time.
    const groupFilter = { ...filter, family: FAMILY_BY_TITLE[title] ?? "other" };
    const pages = async function* (): AsyncGenerator<readonly ResultRowsCsvRow[]> {
      // The person's Export CSV reads these before the native stream begins: the person's act (DEL-07-07, round one's S2).
      for await (const chunk of resultRowPages(nativeQueryInvoke(result, { act: true }), custody.jobId, groupFilter)) {
        const outcomes = await semanticsOf(chunk.rows.map((entry) => entry.ordinal), true);
        const chunkLabels = labelsOf(chunk.rows, outcomes);
        const rows: ResultRowsCsvRow[] = [];
        for (const { row: item } of chunk.rows) {
          const quantity: DisplaySourceQuantity = { value: item.value, unit: item.unit, dimension_id: chunkLabels.dimension(item) ?? "unknown" };
          const stated = rowStatedCase(health, item);
          rows.push({
            id: item.id, category: chunkLabels.category(item), label: (labelSource && resultRowLabel(item, labelSource as never, recordedTableRead)) || "",
            health: rowHealthCell(stated, kindFilter?.standings[item.id]), standing: rowStandingCell(stated, kindFilter?.standings[item.id]),
            componentBody: item.component_body ? `reference section of component body ${item.component_body.component_ref}` : "",
            entity: item.entity_ref, caseLabel: rowCaseLabel(item), location: item.metadata?.location ?? "summary", frame: frameLabel(resultFrame(item)), quantity,
            display: await exportResolver.resolve(quantity)
          });
        }
        yield rows;
      }
    };
    const filters = [`case: ${activeCase}`, `family: ${familyFilter}`, `frame: ${activeFrame}`, `text: ${filterText.trim() || "none"}`, `kind: ${kindFilter?.kind ?? "any"}`, `selected entity only: ${selectionOnly ? selectionEntityId ?? "none selected" : "off"}`].join("; ");
    const streamed = resultGroupCsvStream({
      title, pages,
      provenance: { modelHash: model ? await csvModelHash(model) : CSV_NOT_RECORDED, resultHash: csvResultHash(result, csvRecord), analysisRoutes: [csvAnalysisRoute(result)] },
      softwareVersion: CSV_SOFTWARE_VERSION,
      caseOrFilter: `group: ${title}; ${filters}`,
      caseQualifier: activeCase !== ALL_CASES ? activeCase : undefined,
      preference: exportResolver.preference,
      convertRaw: exportResolver.convertRaw
    });
    return { fileName: streamed.fileName, jobId: custody.jobId, chunks: streamed.chunks };
  };

  /* ---- A1: the results navigator (DEL-07-05 `results-navigator.md`), on native lists ---- */
  const panelRef = useRef<HTMLElement>(null);
  // RT-U4: a fresh solve's first paint is the frame showing this table's first page: its rows and
  // their row semantics read (`ready`) and committed while the table can be seen, then two frames
  // (solveTimeline.ts). Checked after every commit until marked, so a page read while Results was
  // dormant or hidden counts when the table is next shown; a pending or refused page never does.
  // The page that qualifies at this commit, if any; each of the two frames re-checks that it is
  // still this table's page and still visible, so hiding Results or changing the filter or page
  // before the browser paints marks nothing, and the next qualifying commit arms again (F2).
  const firstPageShown = useRef<object | null>(null);
  useLayoutEffect(() => {
    const page = ready && !selectionOnlyWithoutEntity && canSurfaceRevealNow(panelRef.current) ? ready : null;
    firstPageShown.current = page;
    if (!awaitsSolveFirstPage(result)) return;
    if (!page) { cancelSolveFirstPage(result); return; }
    markSolveFirstPageCommitted(result, page, () => firstPageShown.current === page && canSurfaceRevealNow(panelRef.current));
  });
  const kindIds = RESULT_FAMILY_OPTIONS
    .filter((option) => option.id === "all" || (familyCounts as Record<string, number>)[option.id] > 0)
    .map((option) => option.id);
  const caseKeys = [ALL_CASES, ...cases.map((item) => item.key)];
  // The rows every filter but "Selected entity only" admits: the navigator's supports and elements.
  const navigatorFilterFor = (family: string, caseKey: string): DetailFilter => panelDetailFilter({ filterText, familyFilter: family, frame: activeFrame, caseKey, kind: kindFilter?.kind ?? null });
  const navigatorFilter = navigatorFilterFor(familyFilter, activeCase);
  const navigatorKey = `${custody.jobId}\u0000${JSON.stringify(navigatorFilter)}`;
  const lists = useRef<{ jobId: string; byKey: Map<string, Promise<NavigatorAxisRead>> }>({ jobId: custody.jobId, byKey: new Map() });
  /** The entity list under `filter`, one native query per filter; the panel keeps the last few. */
  const readNavigator = (filterAt: DetailFilter): Promise<NavigatorAxisRead> => {
    if (lists.current.jobId !== custody.jobId) lists.current = { jobId: custody.jobId, byKey: new Map() };
    const byKey = lists.current.byKey;
    const key = `${custody.jobId}\u0000${JSON.stringify(filterAt)}`;
    let pending = byKey.get(key);
    if (pending) byKey.delete(key);
    else {
      pending = queryNativeNavigator(result, filterAt);
      const kept = pending;
      // A refusal is not kept: a later step reads afresh.
      kept.catch(() => { if (byKey.get(key) === kept) byKey.delete(key); });
    }
    byKey.set(key, pending);
    while (byKey.size > NAVIGATOR_LISTS_KEPT) byKey.delete(byKey.keys().next().value!);
    return pending;
  };
  const [navigatorState, setNavigatorState] = useState<{ key: string; read: NavigatorAxisRead } | { key: string; refused: string } | null>(null);
  useEffect(() => {
    let live = true;
    readNavigator(navigatorFilter).then(
      (read) => { if (live) setNavigatorState({ key: navigatorKey, read }); },
      (error) => { if (live) setNavigatorState({ key: navigatorKey, refused: refusalText(error) }); }
    );
    return () => { live = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [navigatorKey]);
  const navigatorCurrent = navigatorState?.key === navigatorKey ? navigatorState : null;
  const navigatorRead = navigatorCurrent && "read" in navigatorCurrent ? navigatorCurrent.read : null;
  const entities = navigatorRead?.entities ?? [];
  // The selected row, by bounded lookup (`results.find` by id), shared with the detail below.
  const selected = useNativeSelectedRow(result, selectedResultId);
  const selectedPending = selectedResultId !== null && selected === null;
  const selectedRow = selected?.row ?? null;
  // The navigator's support or element: the one a step chose, else the session's. A newly selected
  // result row, or a new selection, made anywhere moves it (once its row is read); a new run clears it.
  // `fromSelection`: the entity is the model selection made elsewhere (see `ResultsPanel`).
  const [tracked, setTracked] = useState(() => ({ entity: selectionEntityId, fromSelection: true, selection: selectionEntityId, resultId: null as string | null, viewKey }));
  let navEntity = tracked.entity;
  let navFromSelection = tracked.fromSelection;
  if ((tracked.selection !== selectionEntityId || tracked.resultId !== selectedResultId || tracked.viewKey !== viewKey) && !(tracked.resultId !== selectedResultId && selectedPending)) {
    let entity = tracked.viewKey !== viewKey ? null : tracked.entity;
    let fromSelection = tracked.viewKey !== viewKey ? false : tracked.fromSelection;
    if (tracked.resultId !== selectedResultId && selectedRow) { entity = selectedRow.entity_ref; fromSelection = false; }
    else if (tracked.selection !== selectionEntityId) { entity = selectionEntityId; fromSelection = true; }
    navEntity = entity;
    navFromSelection = fromSelection;
    setTracked({ entity, fromSelection, selection: selectionEntityId, resultId: selectedResultId, viewKey });
  }
  const entityAt = navEntity === null || !navigatorRead ? -1 : navigatorRead.entities.indexOf(navEntity);
  // The current row: the selected row when it is the entity's and the filters admit it, else the
  // entity's first row (`firstRowOf`). Admission is known without a query when the selected row is
  // that first row or on the page shown (whose filter adds only the selected entity); otherwise
  // one probe asks.
  const selectedOrdinal = selected?.ordinal ?? null;
  const probeNeeded = selectedRow !== null && selectedOrdinal !== null && entityAt >= 0 && selectedRow.entity_ref === navEntity
    && navigatorRead!.firstOrdinals[entityAt] !== selectedOrdinal && !(ready?.rows.some((entry) => entry.ordinal === selectedOrdinal) ?? false);
  const probe = useNavigatorProbe(result, navigatorFilter, navigatorKey, probeNeeded ? selectedOrdinal : null);
  const selectedIsCurrent = selectedRow !== null && entityAt >= 0 && selectedRow.entity_ref === navEntity
    && (navigatorRead!.firstOrdinals[entityAt] === selectedOrdinal || (ready?.rows.some((entry) => entry.ordinal === selectedOrdinal) ?? false) || probe === true);
  const firstRowId = useNativeRowId(result, !selectedIsCurrent && entityAt >= 0 ? navigatorRead!.firstOrdinals[entityAt] : null);
  const currentRowId = selectedIsCurrent ? selectedRow!.id : firstRowId;
  const [endNotice, setEndNotice] = useState<string | null>(null);
  const [reveal, setReveal] = useState<{ rowId: string; focus: boolean } | null>(null);
  // A step's reply applies only while it is the latest step, on the same result and filters.
  const latest = useRef({ step: 0, navigatorKey, result, sortOrder, mounted: true });
  latest.current.navigatorKey = navigatorKey;
  latest.current.result = result;
  latest.current.sortOrder = sortOrder;
  useEffect(() => {
    latest.current.mounted = true;
    return () => { latest.current.mounted = false; };
  }, []);

  /** The step's target position on each axis; null where the axis cannot move; "reading" while the
   * entity list is read (the step then waits for it). */
  function stepTarget(axis: NavigatorAxis, delta: 1 | -1): number | null | "reading" {
    if (axis === "kind") return stepIndex(kindIds.length, kindIds.indexOf(familyFilter as ResultFamilyFilter), delta);
    if (axis === "case") return stepIndex(caseKeys.length, caseKeys.indexOf(activeCase), delta);
    if (!navigatorRead) return "reading";
    return stepIndex(navigatorRead.entities.length, navEntity === null ? -1 : navigatorRead.entities.indexOf(navEntity), delta);
  }

  const focusStepButton = (focus: NavigatorStep | null) => {
    if (focus) panelRef.current?.querySelector<HTMLElement>(`[data-testid="results-navigator-${focus.axis}-${focus.delta > 0 ? "next" : "previous"}"]`)?.focus();
  };

  /** Shows `entity`'s first row under `filterAt`: its native page, its row in view, and the session's
   * selection of it (through `onSelectResult`, as a click on the row). Nothing else changes. `focus`
   * is the key step that came from a result row: focus moves to the new current row, or, when the
   * destination has none, to that step's own button. */
  async function follow(entity: string | null, filterAt: DetailFilter, focus: NavigatorStep | null, step: number) {
    const expected = `${custody.jobId}\u0000${JSON.stringify(filterAt)}`;
    // A step's reply is for the order it was taken in: a change of order during the step discards it.
    const order = sortOrder;
    const current = () => latest.current.mounted && latest.current.step === step && latest.current.result === result && latest.current.navigatorKey === expected && latest.current.sortOrder === order;
    if (entity === null) {
      setPageIndex(0);
      focusStepButton(focus);
      return;
    }
    try {
      const read = await readNavigator(filterAt);
      if (!current()) return;
      const at = read.entities.indexOf(entity);
      if (at < 0) {
        setPageIndex(0);
        focusStepButton(focus);
        return;
      }
      // The exact published row (its own id, by ordinal).
      const found = await lookupNativeRows(result, { ordinals: [read.firstOrdinals[at]], match: "first" });
      const row = found.ordinals[0]?.row;
      if (!current() || !row) return;
      // The row's position in the table's order: the navigator's (publication order; with "Selected
      // entity only" the entity's first row is the first listed), or under an order by value the rows
      // query's `locate` in that order, over the entity's rows alone with "Selected entity only" (the
      // selection moves to the entity with the row).
      let position = selectionOnly ? 0 : read.firstIndices[at];
      if (order !== "publication") {
        const located = await queryNativeRows(result, selectionOnly ? { ...filterAt, entities: [entity] } : { ...filterAt }, 0, 1, order, read.firstOrdinals[at]);
        if (!current()) return;
        position = located.located ?? 0;
      }
      setTracked((now) => ({ ...now, entity, fromSelection: false }));
      setPageIndex(Math.floor(position / pageSize));
      setReveal({ rowId: row.id, focus: focus !== null });
      onSelectResult(row.id);
    } catch (error) {
      if (current()) setEndNotice(`The step could not be completed: ${refusalText(error)}`);
    }
  }

  function chooseCase(caseKey: string, focus: NavigatorStep | null = null) {
    const step = ++latest.current.step;
    setEndNotice(null);
    setCaseFilter(caseKey);
    setPageIndex(0);
    void follow(navEntity, navigatorFilterFor(familyFilter, caseKey), focus, step);
  }

  function navigate(axis: NavigatorAxis, delta: 1 | -1, fromRow = false) {
    const focus = fromRow ? { axis, delta } : null;
    const target = stepTarget(axis, delta);
    if (target === "reading") {
      // Wait for this filter's list, then step from the entity current at that moment.
      const step = ++latest.current.step;
      const filterAt = navigatorFilter;
      void readNavigator(filterAt).then((read) => {
        if (!latest.current.mounted || latest.current.step !== step || latest.current.navigatorKey !== navigatorKey) return;
        const index = stepIndex(read.entities.length, navEntity === null ? -1 : read.entities.indexOf(navEntity), delta);
        if (index === null) setEndNotice(`${delta > 0 ? "Last" : "First"} ${NAVIGATOR_AXIS_NOUN[axis]} reached.`);
        else {
          setEndNotice(null);
          setTracked((now) => ({ ...now, entity: read.entities[index], fromSelection: false }));
          void follow(read.entities[index], filterAt, focus, step);
        }
      }, (error) => { if (latest.current.step === step && latest.current.mounted) setEndNotice(`The step could not be completed: ${refusalText(error)}`); });
      return;
    }
    if (target === null) {
      setEndNotice(`${delta > 0 ? "Last" : "First"} ${NAVIGATOR_AXIS_NOUN[axis]} reached.`);
      return;
    }
    setEndNotice(null);
    if (axis === "kind") {
      const step = ++latest.current.step;
      const family = kindIds[target];
      setFamilyFilter(family);
      setPageIndex(0);
      void follow(navEntity, navigatorFilterFor(family, activeCase), focus, step);
    } else if (axis === "case") {
      chooseCase(caseKeys[target], focus);
    } else {
      const step = ++latest.current.step;
      const entity = navigatorRead!.entities[target];
      setTracked((now) => ({ ...now, entity, fromSelection: false }));
      void follow(entity, navigatorFilter, focus, step);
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
  }, [reveal, pageState]);

  return (
    <section className="panel results-panel" aria-label="Results" data-testid="results-panel" data-result-custody="native" ref={panelRef} onKeyDown={handleNavigatorKeyDown}>
      <div className="panel-title">Results</div>
      {health ? (
        <p className="numerical-health-header-line" data-testid="numerical-health-header-line"><NumericalHealthBadgeText badge={health.badge} text={health.headline} testId="numerical-health-header" />{health.outputSentence ? <>. <span data-testid="numerical-health-output-sentence">{health.outputSentence}</span></> : null}</p>
      ) : null}
      {health ? <NumericalHealthDetail health={health} resolveCauseLocation={resolveCauseLocation} onSelectCauseLocation={onSelectCauseLocation} onShowDiagnostic={onShowDiagnostic} /> : null}
      {headline}
      {/* REQ-006: what qualifies the listed numbers stays in view, with or without a headline. */}
      <ResultQualifications result={result as never} />
      <ResultStandingDisclosure fold={!recordedTableRead && route !== "unsupported" && !isRetainedRoute(route)} limitations={result.formulation_basis?.limitations?.length ?? null}>
        <p className="result-standing" data-testid="numerical-result-standing">{standingLine}</p>
      </ResultStandingDisclosure>
      {/* REQ-023: where no indicator is shown, the line standing in its place carries the boundary sentence once. */}
      {!health && route !== "unsupported" && !isRetainedRoute(route) ? <p data-testid="numerical-health-boundary">{BOUNDARY_SENTENCE}</p> : null}
      {notices.map((notice) => <p className="muted" key={notice.id} data-testid={`results-notice-${notice.id}`}>{notice.text}</p>)}
      <SectionBasisHeadlines result={result as never} />
      {recovery?.present ? (
        <p data-testid="physics-source-evidence-native">Producer recovery receipt (recorded labels; they grant no eligibility): status {String(recovery.status)}; {recovery.caseCount} recorded case(s); {recovery.physicalCaseCount} physical case(s); ids distinct: {String(recovery.receiptIdsDistinct)}; coverage matches: {String(recovery.coverageMatches)}.</p>
      ) : null}
      <ResultControls
        familyCounts={familyCounts}
        familyFilter={familyFilter as never}
        filterText={filterText}
        filteredCount={filteredCount}
        result={result}
        totalCount={custody.summary.header.row_count}
        page={page}
        pageSize={pageSize}
        onFamilyFilterChange={(value) => { setFamilyFilter(value); setPageIndex(0); }}
        onFilterChange={(value) => { setFilterText(value); setPageIndex(0); }}
        onPageSizeChange={(value) => { setPageSize(value); setPageIndex(0); }}
        onPreviousPage={() => setPageIndex((index) => Math.max(0, index - 1))}
        onNextPage={() => setPageIndex((index) => Math.min(pageCount - 1, index + 1))}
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
        kind={familyFilter as ResultFamilyFilter}
        cases={cases}
        caseKey={activeCase}
        entities={entities}
        entity={navEntity}
        entityFromSelection={navFromSelection}
        currentRowId={currentRowId}
        rowCount={filteredCount}
        rowsReading={!current && !selectionOnlyWithoutEntity}
        selectionOnlyWithoutEntity={selectionOnlyWithoutEntity}
        health={health}
        endNotice={endNotice}
        entitiesReading={navigatorCurrent === null ? "reading the supports and elements natively…" : "refused" in navigatorCurrent ? `the supports and elements could not be read: ${navigatorCurrent.refused}` : null}
        canStep={(axis, delta) => stepTarget(axis, delta) !== null}
        onStep={(axis, delta) => navigate(axis, delta)}
        onChooseCase={(caseKey) => chooseCase(caseKey)}
        contractEvidence={result.contract_evidence ?? null}
      />
      <NativeResultDetail result={result} semanticsOf={semanticsOf} selectedResultId={selectedResultId} selected={selected} analysisRun={analysisRun} exportEndpointPair={async (pair) => {
        // Each row's dimension from its row semantics under the handle's table, as the whole-value
        // export reads `semanticDimension(row, result, recordedTableRead)`. Read and converted for the person's Export CSV
        // (DEL-07-07, round two's S1): the person's act, with the export's own resolver.
        const pairLabels = labelsOf(pair, await semanticsOf(pair.map((entry) => entry.ordinal), true));
        const rows = await Promise.all(pair.map(async ({ row: item }) => {
          const quantity: DisplaySourceQuantity = { value: item.value, unit: item.unit, dimension_id: pairLabels.dimension(item) ?? "unknown" };
          return { location: item.metadata?.location ?? "summary", resultId: item.id, fallback: `${item.value} ${item.unit}`, quantity, display: await exportResolver.resolve(quantity) };
        }));
        return endpointPairCsv({
          rows, provenance: { modelHash: model ? await csvModelHash(model) : CSV_NOT_RECORDED, resultHash: csvResultHash(result, csvRecord), analysisRoutes: [csvAnalysisRoute(result)] },
          softwareVersion: CSV_SOFTWARE_VERSION,
          unitBasis: await displayConversionBasis({ preference: exportResolver.preference, rows: rows.map((row) => ({ quantity: row.quantity, display: row.display })), convertRaw: exportResolver.convertRaw }),
          caseOrFilter: `endpoint pair of ${selectedResultId ?? "the selected result"}`
        });
      }} />
      <GoverningRatioState ratioCount={0} />
      {current?.status === "refused" ? <p role="alert" data-testid="result-query-refused">{current.text}</p> : null}
      {!current && !selectionOnlyWithoutEntity ? <p role="status" data-testid="result-page-reading">Reading the result rows natively…</p> : null}
      <div className="result-groups">
        {groups.length > 0 ? groups.map((group) => (
          <section key={group.title} className="result-group" aria-label={`${group.title} results`} data-testid={`result-group-${group.title.toLowerCase()}`}>
            <h3>{group.title}</h3>
            <RotationGroupNote group={group.title} result={result} />
            <CsvExportControl tableLabel={`${group.title} results`} testId={`result-group-${group.title.toLowerCase()}-export-csv`} stream={() => exportGroup(group.title)} />
            <ResultExactValueNote />
            <table data-csv-export={resultGroupCsvKind(group.title)}>
              <thead><tr><th>ID</th><th>Entity</th><th title="The load case or combination the row belongs to">Case</th><th>Location</th><th title="The coordinate frame the row's value is stated in, as the row states it">Frame</th><th className="result-value-cell" title="Six significant digits, in the display units chosen; the exact stored value is in Entered source">Value</th><th className="result-entered-col">Entered source</th></tr></thead>
              <tbody>
                {group.items.map((item) => (
                  <tr key={item.id} aria-selected={item.id === selectedResultId} className={item.id === selectedResultId ? "selected-result-row" : ""} data-testid={`result-row-${item.id}`}
                    onClick={() => onSelectResult(item.id)}
                    onKeyDown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); onSelectResult(item.id); } }}
                    tabIndex={0}>
                    <td className="result-id-cell"><BreakableRef text={item.id} /><small> {labels.category(item)}</small>{labelSource && resultRowLabel(item, labelSource as never, recordedTableRead) ? <small data-testid={`result-row-label-${item.id}`}> {resultRowLabel(item, labelSource as never, recordedTableRead)}</small> : null}<RowHealthBadge health={health} item={item} />{rowStandingWords(kindFilter?.standings[item.id], rowStatedCase(health, item)) ? <small data-testid={`result-row-standing-${item.id}`}> {kindFilter!.standings[item.id]}</small> : null}{item.component_body ? <small data-testid={`result-row-component-body-${item.id}`}> reference section of component body {item.component_body.component_ref}</small> : null}</td>
                    <td className="result-entity-cell"><BreakableRef text={item.entity_ref} /></td>
                    <td className="result-case-cell" data-testid={`result-row-case-${item.id}`}><BreakableRef text={withTestCaseMark(rowCaseLabel(item), testMarks, item.basis_ref)} colons={false} /></td>
                    <td>{item.metadata?.location ?? "summary"}</td>
                    <td data-testid={`result-row-frame-${item.id}`}>{frameLabel(resultFrame(item))}</td>
                    <td className="result-value-cell" data-testid={`result-row-value-${item.id}`}><ResultValueReadout quantity={{ value: item.value, unit: item.unit, dimension_id: labels.dimension(item) ?? "unknown" }} /></td>
                    <td className="dual-unit-cell result-entered-col" data-testid={`result-row-dual-${item.id}`}><span>Entered: <span className="result-entered-value">{storedValueText(item.value)} {item.unit}</span></span></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        )) : current?.status === "ready" ? <p className="muted" data-testid="result-filter-empty">No computed preview result rows match this filter.</p> : null}
        <MechanicsGapLedger gaps={mechanicsGaps()} />
      </div>
    </section>
  );
}

/** Whether a native result holds a row of `kind` (`results.some`), by one bounded lookup. */
function useNativeKindPresence(result: NativeResult, kind: string): boolean {
  const [found, setFound] = useState<{ of: NativeResult; present: boolean } | null>(null);
  useEffect(() => {
    let live = true;
    lookupNativeRows(result, { kinds: [kind], match: "first" }).then((lookup) => { if (live) setFound({ of: result, present: lookup.kinds[0] !== null }); }, () => { if (live) setFound({ of: result, present: false }); });
    return () => { live = false; };
  }, [result, kind]);
  return found?.of === result ? found.present : false;
}

/** A row the panel reads by bounded native lookup, with its ordinal. */
type ReadRow = Readonly<{ id: string; row: Row | null; ordinal: number | null }>;

/** The selected row (`results.find` by id), by one bounded native lookup per result and id; null
 * while it is read. A refused lookup reads as no row. */
function useNativeSelectedRow(result: NativeResult, selectedResultId: string | null): ReadRow | null {
  const [read, setRead] = useState<{ of: NativeResult } & ReadRow | null>(null);
  useEffect(() => {
    if (!selectedResultId) return;
    let live = true;
    lookupNativeRows(result, { ids: [selectedResultId], match: "first" }).then((found) => {
      const hit = found.ids[0];
      if (live) setRead({ of: result, id: selectedResultId, row: hit?.row ?? null, ordinal: hit?.ordinal ?? null });
    }, () => { if (live) setRead({ of: result, id: selectedResultId, row: null, ordinal: null }); });
    return () => { live = false; };
  }, [result, selectedResultId]);
  return selectedResultId && read?.of === result && read.id === selectedResultId ? read : null;
}

/** The id of the row at `ordinal` (its exact published row), by bounded lookup; null without one. */
function useNativeRowId(result: NativeResult, ordinal: number | null): string | null {
  const [read, setRead] = useState<{ of: NativeResult; ordinal: number; id: string | null } | null>(null);
  useEffect(() => {
    if (ordinal === null) return;
    let live = true;
    lookupNativeRows(result, { ordinals: [ordinal], match: "first" }).then(
      (found) => { if (live) setRead({ of: result, ordinal, id: found.ordinals[0]?.row.id ?? null }); },
      () => { if (live) setRead({ of: result, ordinal, id: null }); }
    );
    return () => { live = false; };
  }, [result, ordinal]);
  return ordinal !== null && read?.of === result && read.ordinal === ordinal ? read.id : null;
}

/** Whether the navigator's filter admits the row at `ordinal` (one probe of the native navigator
 * query); null while read, refused, or with no ordinal to probe. */
function useNavigatorProbe(result: NativeResult, filter: DetailFilter, filterKey: string, ordinal: number | null): boolean | null {
  const [read, setRead] = useState<{ of: NativeResult; key: string; ordinal: number; admitted: boolean } | null>(null);
  useEffect(() => {
    if (ordinal === null) return;
    let live = true;
    queryNativeNavigator(result, filter, ordinal).then(
      (answer) => { if (live && answer.probe) setRead({ of: result, key: filterKey, ordinal, admitted: answer.probe.admitted }); },
      () => undefined
    );
    return () => { live = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [result, filterKey, ordinal]);
  return ordinal !== null && read?.of === result && read.key === filterKey && read.ordinal === ordinal ? read.admitted : null;
}

/** The text of a refused native read. */
function refusalText(error: unknown): string {
  return error instanceof NativeQueryRefused ? `the native result query was refused: ${error.message}` : nativeFailureText(error);
}

/** The selected row's endpoint pair (the same entity's end rows of the same component, frame and
 * basis, by query), admitted by the selected row's family from its row semantics. */
export async function readNativeEndpointPair(result: NativeResult, row: Row, ordinal: number, semanticsOf: (ordinals: readonly number[]) => Promise<readonly RowSemanticsOutcome[]> = (ordinals) => readNativeRowSemantics(result, ordinals)): Promise<Row[]> {
  return (await readNativeEndpointPairRows(result, row, ordinal, semanticsOf)).map((entry) => entry.row);
}

/** [`readNativeEndpointPair`] with each row's ordinal, so its semantics can be read (its export). */
async function readNativeEndpointPairRows(result: NativeResult, row: Row, ordinal: number, semanticsOf: (ordinals: readonly number[]) => Promise<readonly RowSemanticsOutcome[]> = (ordinals) => readNativeRowSemantics(result, ordinals)): Promise<DetailRow[]> {
  const metadata = row.metadata;
  if (!metadata || !["end_i", "end_j"].includes(metadata.location)) return [];
  const [semantics] = await semanticsOf([ordinal]);
  const family = semantics?.ok && semantics.signature?.category === "physical_quantity" ? semantics.signature.family : null;
  if (family !== "force" && family !== "moment" && family !== "stress") return [];
  const pair: DetailRow[] = [];
  for (const station of ["end_i", "end_j"]) {
    for await (const page of resultRowPages(nativeQueryInvoke(result), nativeCustody(result).jobId, { entities: [row.entity_ref], station })) {
      pair.push(...page.rows.filter(({ row: candidate }) => candidate.metadata?.component === metadata.component
        && candidate.metadata?.coordinate_system === metadata.coordinate_system && candidate.metadata?.basis === metadata.basis));
    }
  }
  return pair.length >= 2 ? pair : [];
}

/** The selected row's detail, from the panel's bounded lookup: its members, its source rows' ids,
 * and its endpoint pair. */
function NativeResultDetail({ result, semanticsOf, selectedResultId, selected, analysisRun, exportEndpointPair }: { result: NativeResult; semanticsOf: (ordinals: readonly number[]) => Promise<readonly RowSemanticsOutcome[]>; selectedResultId: string | null; selected: ReadRow | null; analysisRun: SessionAnalysisRun | null; exportEndpointPair: (pair: readonly DetailRow[]) => Promise<CsvExport> }) {
  const [pairRead, setPairRead] = useState<{ of: ReadRow; pair: DetailRow[]; error?: string } | null>(null);
  useEffect(() => {
    if (!selected) return;
    let live = true;
    (async () => {
      const pair = selected.row && selected.ordinal !== null ? await readNativeEndpointPairRows(result, selected.row, selected.ordinal, semanticsOf) : [];
      if (live) setPairRead({ of: selected, pair });
    })().catch((error) => { if (live) setPairRead({ of: selected, pair: [], error: `The endpoint pair could not be read: ${refusalText(error)}` }); });
    return () => { live = false; };
  }, [result, selected]);
  if (!selectedResultId) return null;
  if (!selected || pairRead?.of !== selected) return <p role="status" data-testid="result-detail-reading">Reading the selected result natively…</p>;
  const row = selected.row;
  const read = pairRead;
  if (!row) return <p className="muted" data-testid="result-detail-unavailable">The selected result id is not a row of this result.</p>;
  const hashes = analysisRun ? 1 : 0;
  return (
    <section className="result-detail" aria-label="Selected result" data-testid="result-detail">
      <p data-testid="result-detail-id"><strong>{row.id}</strong> {row.kind} at {row.entity_ref} ({row.metadata?.location ?? "summary"}): <span data-testid="result-detail-stored-value">stored value {storedValueText(row.value)} {row.unit}</span></p>
      <p data-testid="result-detail-frame">Frame: {row.metadata?.coordinate_system ?? "result_envelope"}; component {row.metadata?.component ?? row.kind}; sign convention {row.metadata?.sign_convention ?? "not specified in result metadata"}; result value checksums in the run record: {hashes}.</p>
      {row.source_result_refs?.length ? <p data-testid="result-detail-sources">Source results: {row.source_result_refs.join(", ")}</p> : null}
      {read.error ? <p role="status" data-testid="endpoint-pair-refused">{read.error}</p> : null}
      {read.pair.length ? (
        <section className="endpoint-pair" aria-label="Endpoint pair results" data-testid="endpoint-pair-table">
          <CsvExportControl tableLabel="Endpoint pair results" testId="endpoint-pair-export-csv" build={() => exportEndpointPair(read.pair)} />
          <table data-csv-export={ENDPOINT_PAIR_CSV_KIND}>
            <tbody>{read.pair.map(({ row: item }) => <tr key={item.id}><td>{item.metadata?.location}</td><td>{item.id}</td><td>{storedValueText(item.value)} {item.unit}</td></tr>)}</tbody>
          </table>
        </section>
      ) : null}
    </section>
  );
}
