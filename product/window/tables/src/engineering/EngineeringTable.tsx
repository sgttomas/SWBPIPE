import { createContext, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent as ReactMouseEvent, type ReactNode } from "react";
import { ContextMenu, isContextMenuKey, keyboardMenuRequest, pointerMenuRequest, type ContextMenuEntry, type ContextMenuRequest } from "../contextMenu/ContextMenu";
import { createPortal } from "react-dom";
import { focusPanControl, OverflowRail, TableChromeContext } from "./OverflowRail";
import { useTableGeometry } from "./tableGeometry";
import { useEnumEditor } from "./useEnumEditor";
import { VirtualList } from "../VirtualList";
import type { EntityKey } from "../selectionState";
import { canSurfaceRevealNow } from "../surfaceReveal";
import type { ApplyOutcome } from "../applyOutcome";
import { notApplied } from "../applyOutcome";
import { ApplyOutcomeRegion, drawnFloor, shownOutcome, useMeasuredCap, type ShownOutcome } from "../ApplyOutcomeRegion";
import { applyOutcomeSaid, CELL_CHANGED } from "../outcomeWords";
import {
  adjacentCell, capturedCellIsCurrent, sameCell,
  type CapturedCell, type CellAddress, type TableColumn, type TableEdit, type TableRow, type TableSort
} from "./tableState";

/** What a cell's Apply came to: the session's outcome (DEL-07-11 REQ-002, said in this table's region at the cell's
 * label), or, before the engine, the route's own refusal or acceptance in its own words. */
export type TableApplyResult = Readonly<{ outcome: ApplyOutcome }> | Readonly<{ applied: boolean; messages: readonly string[] }>;
export type TableDraftResult = Readonly<{ retained: boolean; messages: readonly string[] }>;
/** B9: what a caller needs to show a row's context menu with the table's own cell commands first. */
export type TableContextMenuArgs = Readonly<{
  rowKey: EntityKey;
  rowLabel: string;
  leading: readonly ContextMenuEntry[];
  request: ContextMenuRequest;
  onClose: () => void;
  serial: number;
}>;
/** Supplies the row context menu and the selection test to every table below it (the model tree's grids). */
export const TableContextMenuContext = createContext<Readonly<{
  contextMenu?: (args: TableContextMenuArgs) => ReactNode;
  isRowSelected?: (key: EntityKey) => boolean;
}> | null>(null);
type Props = Readonly<{
  label: string;
  rowHeader?: string;
  testIdPrefix?: string;
  persistentEditor?: boolean;
  /** The footer's sentence when a requested quantity sort cannot be made, where its cause has its own words (a window
   * that can no longer write, DEL-07-07); otherwise the table's own sentence. */
  sortUnavailableText?: string;
  bounded?: boolean;
  compact?: boolean;
  active?: boolean;
  onDraftStateChange?: (retained: boolean) => void;
  rows: readonly TableRow[];
  columns: readonly TableColumn[];
  generation: string;
  filter: string;
  density: "comfortable" | "compact";
  selectedKey: EntityKey;
  busy?: boolean;
  onSelect: (key: EntityKey) => void;
  /** Whether a row's entity is in the ordered selection; defaults to the primary selection. */
  isRowSelected?: (key: EntityKey) => boolean;
  /** Renders the row's context menu (the entity commands); without it the cell commands show alone. */
  contextMenu?: (args: TableContextMenuArgs) => ReactNode;
}> & (Readonly<{ policy?: "direct"; onApply: (captured: CapturedCell, text: string) => Promise<TableApplyResult> }> | Readonly<{
  policy: "review";
  resetEditsKey: number;
  onDraftChange: (captured: CapturedCell, text: string) => void;
  onKeepDraft: (captured: CapturedCell, text: string) => TableDraftResult;
}>);

/** Owns interaction drafts only. Canonical values and operation acceptance belong to the caller. */
export function EngineeringTable(props: Props) {
  const { label, rows, columns, generation, filter, density, selectedKey, busy = false, bounded = false, active: surfaceActive = true, onDraftStateChange, onSelect } = props;
  const review = props.policy === "review";
  const resetEditsKey = review ? props.resetEditsKey : 0;
  const body = useTableBodyHeight(bounded, surfaceActive);
  const [focused, setFocused] = useState<CellAddress | null>(null);
  const [edit, setEditState] = useState<TableEdit | null>(null);
  useEffect(() => { onDraftStateChange?.(Boolean(edit)); }, [Boolean(edit), onDraftStateChange]);
  const [sort, setSort] = useState<TableSort>(null);
  const [feedback, setFeedback] = useState("");
  // The region of the last Apply's outcome (the silent Apply): kept until another change starts here, the edit is
  // cancelled, it is closed, or the project changes.
  const [outcome, setOutcome] = useState<ShownOutcome | null>(null);
  const [reveal, setReveal] = useState(0);
  const errorId = useId();
  const editorId = useId();
  const ownerId = useId();
  const infoId = useId();
  const infoButton = useRef<HTMLButtonElement>(null);
  const columnPans = useRef<HTMLDivElement>(null);
  const pendingPanFocus = useRef<{ button: HTMLButtonElement; pair: HTMLDivElement; owner: string | undefined } | null>(null);
  const [infoOpen, setInfoOpen] = useState(false);
  const chrome = useContext(TableChromeContext);
  const [columnOffset, setColumnOffset] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const footer = useRef<HTMLDivElement>(null);
  const editRef = useRef<TableEdit | null>(null);
  const sequence = useRef(0);
  const initializedInputToken = useRef<number | null>(null);
  const pointerFocus = useRef<CellAddress | null>(null);
  const latest = useRef(props);
  latest.current = props;
  const previousGeneration = useRef(generation);
  const selectionOwnership = useRef({ key: selectedKey, revision: 0 });
  if (selectionOwnership.current.key !== selectedKey) {
    selectionOwnership.current = { key: selectedKey, revision: selectionOwnership.current.revision + 1 };
  }
  const focusRequest = useRef<CellAddress | null>(null);
  const menuOpen = useRef(false);
  const editorFocusRequest = useRef<{ token: number; generation: string; owner: Element | null; selectionRevision: number } | null>(null);
  const ownedCellElement = useRef<{ element: HTMLElement; selectionRevision: number } | null>(null);
  // A completed label edit can disappear on a later canonical publication.
  // Recover only focus lost through removal, never an intentional external move.
  useLayoutEffect(() => {
    const owned = ownedCellElement.current; const element = owned?.element;
    if (!editorFocusRequest.current && element && owned?.selectionRevision === selectionOwnership.current.revision && !element.isConnected && document.activeElement === document.body && surfaceActive && !root.current?.closest("[hidden], [inert]")) footer.current?.focus();
  }, [rows, filter, surfaceActive]);
  useEffect(() => {
    const track = (event: FocusEvent) => {
      const element = event.target as HTMLElement;
      ownedCellElement.current = root.current?.contains(element) && element.matches("[data-table-cell], .engineering-table-cell input, .engineering-table-editor-layer input") ? { element, selectionRevision: selectionOwnership.current.revision } : null;
    };
    document.addEventListener("focusin", track);
    return () => document.removeEventListener("focusin", track);
  }, []);
  function setEdit(value: TableEdit | null) { editRef.current = value; setEditState(value); }
  // B9: a cell's or row header's context menu. Right-clicking a row whose entity is not
  // selected selects it first; the keyboard (Shift+F10, ContextMenu) opens it on the focused
  // cell or row header and never changes the selection.
  const [menu, setMenu] = useState<{ rowKey: EntityKey; columnKey: string | null; request: ContextMenuRequest; serial: number } | null>(null);
  const menuSerial = useRef(0);
  menuOpen.current = Boolean(menu);
  const menuContext = useContext(TableContextMenuContext);
  const renderContextMenu = props.contextMenu ?? menuContext?.contextMenu;
  const isRowSelected = props.isRowSelected ?? menuContext?.isRowSelected ?? ((key: EntityKey) => key === selectedKey);
  function cellCommands(rowKey: EntityKey, columnKey: string | null): ContextMenuEntry[] {
    const column = columnKey === null ? undefined : columns.find((candidate) => candidate.key === columnKey);
    if (!column) return [];
    const cell = rows.find((row) => row.key === rowKey)?.cells[column.key];
    const editReason = !cell ? "This row is no longer in the model." : cell.readonly ? cell.unavailable ?? "This cell is read-only."
      : busy ? "Another operation is running." : editRef.current ? "Finish or cancel the current edit first." : null;
    const sorted = (direction: "ascending" | "descending") => sort?.columnKey === column.key && sort.direction === direction;
    return [
      { kind: "command", id: "edit-cell", label: "Edit cell", shortcut: "Enter", disabled: Boolean(editReason), reason: editReason, run: () => startEdit({ rowKey, columnKey: column.key }) },
      { kind: "separator", id: "separator-sort" },
      { kind: "command", id: "sort-ascending", label: `Sort ${column.label} ascending`, disabled: sorted("ascending"), reason: sorted("ascending") ? `Already sorted by ${column.label}, ascending.` : null, run: () => setSort({ columnKey: column.key, direction: "ascending" }) },
      { kind: "command", id: "sort-descending", label: `Sort ${column.label} descending`, disabled: sorted("descending"), reason: sorted("descending") ? `Already sorted by ${column.label}, descending.` : null, run: () => setSort({ columnKey: column.key, direction: "descending" }) },
      { kind: "command", id: "clear-sort", label: "Clear sort", disabled: !sort, reason: sort ? null : "The table is not sorted.", run: () => setSort(null) }
    ];
  }
  /** The same cell or row header as now rendered, then the table's footer, as an edit's removed row does. */
  function menuFallbacks(rowKey: EntityKey, columnKey: string | null) {
    return () => [
      [...(root.current?.querySelectorAll<HTMLElement>(columnKey === null ? '[role="rowheader"] button' : "[data-table-cell]") ?? [])]
        .find((element) => columnKey === null ? element.closest('[role="row"]')?.querySelector<HTMLElement>("[data-row-key]")?.dataset.rowKey === rowKey
          : element.dataset.rowKey === rowKey && element.dataset.columnKey === columnKey),
      footer.current,
      root.current
    ];
  }
  function openMenu(rowKey: EntityKey, columnKey: string | null, request: ContextMenuRequest) {
    if (!renderContextMenu && cellCommands(rowKey, columnKey).length === 0) return;
    setMenu({ rowKey, columnKey, request, serial: ++menuSerial.current });
  }
  function pointerMenu(event: ReactMouseEvent<HTMLElement>, rowKey: EntityKey, columnKey: string | null) {
    event.preventDefault();
    if (!isRowSelected(rowKey)) onSelect(rowKey);
    if (columnKey !== null && !editRef.current) setFocused({ rowKey, columnKey });
    openMenu(rowKey, columnKey, pointerMenuRequest(event, event.currentTarget, menuFallbacks(rowKey, columnKey)));
  }
  function keyboardMenu(event: KeyboardEvent<HTMLElement>, rowKey: EntityKey, columnKey: string | null): boolean {
    if (!isContextMenuKey(event)) return false;
    event.preventDefault(); event.stopPropagation();
    openMenu(rowKey, columnKey, keyboardMenuRequest(event.currentTarget, event.currentTarget, menuFallbacks(rowKey, columnKey)));
    return true;
  }

  const matchingRows = useMemo(() => rows.filter((row) => !filter.trim() || (row.searchText ?? `${row.label} ${row.key}`).toLowerCase().includes(filter.trim().toLowerCase())), [rows, filter]);
  const comparisonRows = useMemo(() => {
    const result = [...matchingRows];
    // Keep the captured row available until Apply or Cancel, including invalid text.
    if (edit && !result.some((row) => row.key === edit.captured.rowKey)) result.push(rows.find((row) => row.key === edit.captured.rowKey) ?? edit.captured.row);
    return result;
  }, [matchingRows, rows, edit]);
  const sortUnavailable = Boolean(sort && columns.find((column) => column.key === sort.columnKey)?.projectedSort &&
    comparisonRows.some((row) => !rows.some((live) => live.key === row.key) || !Number.isFinite(row.cells[sort.columnKey]?.sortValue)));
  const viewRows = useMemo(() => {
    const result = [...comparisonRows];
    if (sort && !sortUnavailable) result.sort((a, b) => {
      const av = a.cells[sort.columnKey]?.value ?? ""; const bv = b.cells[sort.columnKey]?.value ?? "";
      const column = columns.find((column) => column.key === sort.columnKey);
      const difference = column?.projectedSort ? a.cells[sort.columnKey].sortValue! - b.cells[sort.columnKey].sortValue! : column?.compare?.(av, bv) ?? av.localeCompare(bv);
      return difference * (sort.direction === "ascending" ? 1 : -1);
    });
    return result;
  }, [comparisonRows, sort, columns, sortUnavailable]);
  // A remembered cell may be filtered out or removed. Keep a live keyboard
  // entry without moving DOM focus or publishing a new model selection.
  const rovingFocus = focused && viewRows.some((row) => row.key === focused.rowKey && rows.some((live) => live.key === row.key) && row.cells[focused.columnKey])
    ? focused
    : !edit && viewRows[0] && columns[0] ? { rowKey: viewRows[0].key, columnKey: columns[0].key } : null;
  const active = edit?.captured ?? rovingFocus;
  const activeIndex = active ? viewRows.findIndex((row) => row.key === active.rowKey) : null;
  // A selection made outside the table (the viewport, the tree, a result row)
  // becomes the table's current row, which the list scrolls into view. DOM focus
  // and the selection stay where they are; focus or an edit in the table keeps
  // the table's own position. The request is kept while the table cannot show
  // it (another layout or family, a hidden, inert or CSS-hidden pane:
  // `canSurfaceRevealNow`) or its row is filtered out, and done when the row can
  // be shown. The selection the table first mounts with is such a request.
  const revealedSelectionKey = useRef(selectedKey);
  const pendingSelectionReveal = useRef<EntityKey | null>(selectedKey);
  useLayoutEffect(() => {
    if (revealedSelectionKey.current === selectedKey) return;
    revealedSelectionKey.current = selectedKey;
    // Focus in this table's open context menu belongs to the table: its focus comes back here.
    pendingSelectionReveal.current = editRef.current || menuOpen.current || root.current?.contains(document.activeElement) ? null : selectedKey;
  }, [selectedKey]);
  useLayoutEffect(() => {
    const key = pendingSelectionReveal.current;
    if (key === null || !root.current || !canSurfaceRevealNow(root.current)) return;
    if (!viewRows.some((row) => row.key === key)) return;
    pendingSelectionReveal.current = null;
    if (editRef.current || root.current.contains(document.activeElement)) return;
    const columnKey = focused && columns.some((column) => column.key === focused.columnKey) ? focused.columnKey : columns[0]?.key;
    if (!columnKey) return;
    setFocused({ rowKey: key, columnKey });
    setReveal((value) => value + 1);
  });
  const minimums = [130, ...columns.map((column) => column.minWidth ?? (column.kind === "text" ? 150 : review ? 160 : 90))];
  const weights = [1.4, ...columns.map((column) => column.minWidth ? 1 : column.kind === "text" ? 1.5 : 1)];
  const geometry = useTableGeometry(root, minimums, weights, Boolean(props.compact), surfaceActive, `${viewRows.length}:${body.height}:${density}:${JSON.stringify(columns.map(({ label, unit }) => [label, unit]))}`);
  const tableWidth = geometry.tracks.reduce((sum, value) => sum + value, 0);
  const maximumOffset = Math.max(0, tableWidth - geometry.clientWidth);
  const offset = props.compact ? Math.min(columnOffset, maximumOffset) : 0;
  const template = geometry.tracks.map((width) => `${width}px`).join(" ");
  const rowStyle = { gridTemplateColumns: template, width: tableWidth, transform: props.compact ? `translateX(${-offset}px)` : undefined };
  function revealColumn(index: number) {
    if (!props.compact || index < 0 || !geometry.visible) return;
    const left = geometry.tracks.slice(0, index).reduce((sum, value) => sum + value, 0), right = left + geometry.tracks[index];
    setColumnOffset((previous) => Math.max(0, Math.min(maximumOffset, left < previous ? left : right > previous + geometry.clientWidth ? right - geometry.clientWidth : previous)));
  }
  useLayoutEffect(() => { setColumnOffset((value) => Math.min(value, maximumOffset)); }, [maximumOffset]);
  useLayoutEffect(() => {
    if (props.compact && active) revealColumn(columns.findIndex((column) => column.key === active.columnKey) + 1);
  }, [props.compact, active?.columnKey, edit?.captured.token, reveal, geometry.clientWidth]);
  useLayoutEffect(() => {
    if (!props.compact || !surfaceActive || !geometry.visible || !chrome.target) return;
    chrome.setOwner(ownerId);
    return () => chrome.setOwner((current) => current === ownerId ? null : current);
  }, [props.compact, surfaceActive, geometry.visible, chrome.target, chrome.setOwner, ownerId]);
  useLayoutEffect(() => {
    const request = pendingPanFocus.current; pendingPanFocus.current = null;
    const pair = columnPans.current, active = document.activeElement;
    if (!props.compact || !surfaceActive || !geometry.visible || !pair?.isConnected || !pair.getClientRects().length || pair.closest("[hidden], [inert]")) return;
    const current = pair.contains(active) && (active as HTMLButtonElement).disabled ? active as HTMLButtonElement : null;
    const captured = request?.pair === pair && request.button.isConnected && pair.contains(request.button) && request.button.dataset.tableChromeOwner === request.owner && request.button.disabled && (active === document.body || active === request.button) ? request.button : null;
    if (current || captured) pair.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }, [offset, maximumOffset, props.compact, surfaceActive, geometry.visible]);
  function panColumns(direction: number, button: HTMLButtonElement) {
    pendingPanFocus.current = null;
    const pair = columnPans.current;
    const next = Math.max(0, Math.min(maximumOffset, offset + direction * Math.max(28, geometry.clientWidth * .75)));
    if (!pair || next === offset) return;
    // Capture before the disabled attribute can synchronously release focus.
    if (document.activeElement === button) pendingPanFocus.current = { button, pair, owner: button.dataset.tableChromeOwner };
    setColumnOffset(next);
  }
  useLayoutEffect(() => { if (infoOpen && (!props.compact || !surfaceActive || !geometry.visible)) closeInfo(); }, [infoOpen, props.compact, surfaceActive, geometry.visible]);
  function ownedChrome(destination: HTMLElement | null) { return destination?.closest<HTMLElement>("[data-table-chrome-owner]")?.dataset.tableChromeOwner === ownerId; }
  function closeInfo(restore = false) {
    const info = root.current?.querySelector<HTMLElement>(".engineering-table-info");
    if (!info || typeof info.hidePopover !== "function" || !info.matches(":popover-open")) return false;
    info.hidePopover(); if (restore) infoButton.current?.focus(); return true;
  }


  useLayoutEffect(() => {
    if (previousGeneration.current === generation) return;
    previousGeneration.current = generation;
    sequence.current += 1;
    setFeedback(editRef.current ? "The project changed; the previous cell edit was cancelled." : "");
    setOutcome(null);
    setEdit(null); setFocused(null); focusRequest.current = null;
  }, [generation]);

  useLayoutEffect(() => { setEdit(null); setFeedback(""); }, [resetEditsKey]);

  useLayoutEffect(() => {
    if (!focusRequest.current) return;
    const request = focusRequest.current;
    // A hidden or inert table (a modal holds the workspace) takes no focus: the request is
    // dropped, as the removal recovery above declines it. jsdom does not enforce inert.
    if (root.current?.closest("[hidden], [inert]")) { focusRequest.current = null; return; }
    if (!viewRows.some((row) => row.key === request.rowKey && row.cells[request.columnKey])) {
      focusRequest.current = null;
      footer.current?.focus();
      return;
    }
    const element = Array.from(root.current?.querySelectorAll<HTMLElement>("[data-table-cell]") ?? []).find((candidate) => candidate.dataset.rowKey === request.rowKey && candidate.dataset.columnKey === request.columnKey);
    if (element) { element.focus(); focusRequest.current = null; }
  }, [focused, viewRows, reveal]);

  function focusCell(address: CellAddress, moveDomFocus = true) {
    setFocused(address);
    // Review editing preserves the existing ordered selection; its rowheader
    // remains the explicit model-selection control.
    if (!review) onSelect(address.rowKey);
    if (moveDomFocus) { focusRequest.current = address; setReveal((value) => value + 1); }
  }
  function startEdit(address: CellAddress, replacement?: string) {
    if (busy || editRef.current) return;
    const row = rows.find((item) => item.key === address.rowKey); const cell = row?.cells[address.columnKey];
    if (!row || !cell || cell.readonly) return;
    focusRequest.current = null;
    focusCell(address, false); setFeedback(""); setOutcome(null);
    const captured = { ...address, token: ++sequence.current, before: cell.value, unit: cell.unit, generation, row };
    if (props.persistentEditor) editorFocusRequest.current = { token: captured.token, generation, owner: document.activeElement, selectionRevision: selectionOwnership.current.revision };
    setEdit({ captured, initialSelection: replacement === undefined ? "all" : "end", text: replacement ?? cell.value, pending: false });
    if (props.policy === "review" && replacement !== undefined) props.onDraftChange(captured, replacement);
  }
  function cancel() {
    const current = editRef.current;
    if (!current || current.pending) return;
    const liveCell = latest.current.rows.find((row) => row.key === current.captured.rowKey)?.cells[current.captured.columnKey];
    const staleReview = props.policy === "review" && (current.captured.generation !== latest.current.generation || !liveCell || liveCell.readonly || liveCell.unit !== current.captured.unit);
    if (props.policy === "review" && !staleReview) props.onDraftChange(current.captured, current.captured.before);
    sequence.current += 1; setEdit(null); setOutcome(null); setFeedback(staleReview ? "The editor basis changed; editor closed without rewriting retained drafts. Queue uses the current model value and unit." : "");
    const destination = latest.current.rows.some((row) => row.key === current.captured.rowKey) ? current.captured
      : viewRows.find((row) => latest.current.rows.some((canonical) => canonical.key === row.key));
    if (destination) focusCell("rowKey" in destination ? destination : { rowKey: destination.key, columnKey: columns[0].key });
    else { setFocused(null); root.current?.focus(); }
  }
  async function apply(next?: CellAddress, restoreFocus = false, boundaryExit?: HTMLElement): Promise<boolean> {
    const current = editRef.current;
    if (!current || current.pending) return false;
    // Round one's second reader, SF3: a new Apply clears the earlier outcome first, before its own checks or the close of
    // an unchanged value, so an earlier refusal is never shown as this Apply's.
    setOutcome(null);
    const column = columns.find((candidate) => candidate.key === current.captured.columnKey);
    const error = review ? undefined : column?.validate?.(current.text);
    if (error) { setEdit({ ...current, error }); return false; }
    const liveCell = latest.current.rows.find((row) => row.key === current.captured.rowKey)?.cells[current.captured.columnKey];
    if (review && (!liveCell || current.captured.generation !== latest.current.generation)) { setEdit({ ...current, error: "This cell or project changed. Cancel to return to the current model." }); return false; }
    if (review && liveCell?.unit !== current.captured.unit) { setEdit({ ...current, error: "The entered unit changed. Cancel this editor; retained drafts queue using the current model value and unit." }); return false; }
    if (liveCell?.readonly) { setEdit({ ...current, error: "This cell is now read-only. Cancel to return to the current value." }); return false; }
    if (!review && !capturedCellIsCurrent(current.captured, latest.current.rows, latest.current.generation)) {
      setEdit({ ...current, error: "This cell or project changed after editing began. Cancel and edit the current value." }); return false;
    }
    if (busy) { setEdit({ ...current, error: "Another operation is running. Apply again when it finishes." }); return false; }
    const owner = document.activeElement;
    const selectionRevision = selectionOwnership.current.revision;
    const captured = current.captured;
    const stillOwns = () => editRef.current?.captured.token === captured.token && latest.current.generation === captured.generation;
    const canFocus = () => restoreFocus && document.activeElement === owner && selectionOwnership.current.revision === selectionRevision;
    const finishFocus = () => {
      if (!canFocus()) return;
      if (boundaryExit) {
        if (boundaryExit.isConnected && root.current?.contains(boundaryExit) && !boundaryExit.closest("[hidden], [inert]")) boundaryExit.focus();
      } else focusCell(next ?? captured);
    };
    if (props.policy === "review") {
      const result = props.onKeepDraft(captured, current.text);
      if (!result.retained) { setEdit({ ...current, error: result.messages.join(" · ") }); return false; }
      setEdit(null); setFeedback(result.messages.join(" · ")); finishFocus(); return true;
    }
    if (column?.equivalent?.(captured.before, current.text) ?? current.text === captured.before) {
      setEdit(null); finishFocus(); return true;
    }
    setEdit({ ...current, pending: true, error: undefined });
    setOutcome(null);
    let result: TableApplyResult;
    try { result = await props.onApply(captured, current.text); }
    catch (error) { result = { applied: false, messages: [`Apply failed: ${String(error)}`] }; }
    if (!stillOwns()) return false;
    if ("outcome" in result) {
      // DEL-07-11 REQ-002: said in this table's region, the field by its column's label. What the person typed stays
      // in the cell after any outcome that did not apply (Agent 0), and focus stays in the cell's editor.
      const outcome = result.outcome;
      if (outcome.kind === "overtaken" && !capturedCellIsCurrent(captured, latest.current.rows, latest.current.generation)) {
        // The cell chooses by its own check (Agent 0's second ruling, 4): its value changed, so Apply again cannot go in.
        setEdit({ ...current, pending: false, error: CELL_CHANGED });
        return false;
      }
      const said = applyOutcomeSaid(outcome, { at: "change", label: column?.label ?? captured.columnKey });
      if (notApplied(outcome)) {
        setEdit({ ...current, pending: false, error: undefined });
        if (said) setOutcome(shownOutcome(said, true));
        return false;
      }
      setEdit(null);
      if (said) setOutcome(shownOutcome(said, false));
      finishFocus();
      return true;
    }
    if (!result.applied) {
      setEdit({ ...current, pending: false, error: result.messages.join(" · ") || "The operation was not applied. Check the current model and try again." });
      return false;
    }
    setEdit(null);
    setFeedback(result.messages.join(" · ") || "Cell applied.");
    finishFocus();
    return result.applied;
  }
  function cellKey(event: KeyboardEvent<HTMLElement>, address: CellAddress, editing: boolean) {
    if (event.isDefaultPrevented() || event.nativeEvent.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
    if (!editing && editRef.current) {
      if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); cancel(); }
      else if (event.key.length === 1 || ["Enter", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) {
        event.preventDefault(); event.stopPropagation();
        if (!editRef.current.pending) input.current?.focus();
      }
      return;
    }
    if (editing && event.key === "Escape") { event.preventDefault(); event.stopPropagation(); cancel(); return; }
    // B1: while a region is shown for the open edit, Tab goes to its first control (Details, else Close) and applies
    // nothing; Shift+Tab there comes back (regionKeyDown).
    if (editing && event.key === "Tab" && !event.shiftKey && outcome) {
      const first = root.current?.querySelector<HTMLElement>('[data-testid="table-apply-outcome"] summary, [data-testid="table-apply-outcome"] button');
      if (first) { event.preventDefault(); event.stopPropagation(); first.focus(); return; }
    }
    if (editing && ["ArrowLeft", "ArrowRight"].includes(event.key)) return;
    if (["Tab", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(event.key) || (editing && event.key === "Enter")) {
      // Enter follows file order, even in a sorted view. Other movement follows the view.
      const order = event.key === "Enter" ? rows.filter((row) => viewRows.some((visible) => visible.key === row.key)) : viewRows;
      const next = adjacentCell(address, order, columns, event.key, event.shiftKey);
      if (event.key === "Tab" && sameCell(next, address)) {
        if (editing) {
          // The input is replaced on Apply. Native Tab would traverse from the
          // replacement cell, so own this transition and use a persistent target.
          event.preventDefault(); event.stopPropagation();
          const destination = event.shiftKey
            ? root.current?.querySelector<HTMLElement>('[role="rowheader"] button')
            : footer.current;
          if (destination) void apply(undefined, true, destination);
        }
        return;
      }
      event.preventDefault(); event.stopPropagation();
      if (editing) void apply(next, true); else focusCell(next);
    } else if (!editing && (event.key === "Enter" || event.key.length === 1)) {
      event.preventDefault(); event.stopPropagation(); startEdit(address, event.key === "Enter" ? undefined : event.key);
    }
  }
  const column = edit ? columns.find((candidate) => candidate.key === edit.captured.columnKey) : undefined;
  function changeText(text: string) {
              const current = editRef.current;
              if (current && !current.pending && current.captured.token === edit?.captured.token) {
                setEdit({ ...current, text: text, error: undefined });
                if (props.policy === "review") {
                  const live = latest.current.rows.find((row) => row.key === current.captured.rowKey)?.cells[current.captured.columnKey];
                  if (live && !live.readonly && live.unit === current.captured.unit && latest.current.generation === current.captured.generation) props.onDraftChange(current.captured, text);
                  else setEdit({ ...current, error: "The editor basis changed. Cancel to return to retained drafts; Queue uses the current model value and unit." });
                }
              }

  }
  const enumeration = useEnumEditor({ input, options: column?.options, token: edit?.captured.token,
    source: JSON.stringify([generation, edit && rows.find((row) => row.key === edit.captured.rowKey)?.cells[edit.captured.columnKey]?.enumSource]),
    active: surfaceActive, initialTyped: edit?.initialSelection === "end", text: edit?.text ?? "", pending: Boolean(edit?.pending), onChange: changeText });
  const editor = edit && column ? <input {...enumeration.attributes} ref={input} id={editorId} data-kind={column.kind} autoFocus aria-label={`${edit.captured.row.label} ${column.label}${column.kind === "text" ? "" : ` [${edit.captured.unit}]`}`} aria-invalid={Boolean(edit.error)} aria-describedby={edit.error ? errorId : undefined} value={edit.text} readOnly={edit.pending} onClick={() => enumeration.show()} onFocus={(event) => {
              enumeration.show();
              if (initializedInputToken.current === edit.captured.token) return;
              initializedInputToken.current = edit.captured.token;
              if (edit.initialSelection === "all") event.currentTarget.select();
              else event.currentTarget.setSelectionRange(event.currentTarget.value.length, event.currentTarget.value.length);
            }} onChange={(event) => {
              changeText(event.target.value); enumeration.typed();
            }} onKeyDown={(event) => { enumeration.keyDown(event); cellKey(event, edit.captured, true); }} onBlur={(event) => {
              enumeration.close();
              const destination = event.relatedTarget as HTMLElement | null;
              // Footer controls explicitly own Apply/Cancel. Cell clicks own their next target. The outcome region's own
              // controls (its Details and Close) keep the edit open: reading why it did not apply is not leaving the cell.
              if (ownedChrome(destination) || (destination && root.current?.contains(destination) && destination.closest("[data-table-action], [data-table-cell], .apply-outcome"))) return;
              // B1: while a region is shown for this edit, a blur that goes nowhere (WebKit's pointer on Details, a
              // window switch) does not apply it again.
              if (!destination && outcome) return;
              void apply();
            }} /> : null;
  const editorPosition = usePersistentEditorPosition(root, Boolean(props.persistentEditor && edit), edit?.captured.token, viewRows, surfaceActive, offset);
  useLayoutEffect(() => {
    const request = editorFocusRequest.current;
    if (!request) return;
    if (request.token !== edit?.captured.token || request.generation !== generation || !surfaceActive || selectionOwnership.current.revision !== request.selectionRevision || root.current?.closest("[hidden], [inert]")) { editorFocusRequest.current = null; return; }
    if (initializedInputToken.current === request.token) { editorFocusRequest.current = null; return; }
    if (editorPosition.clip.visibility === "hidden") return;
    // Only recover focus removed with the initiating cell. A different live
    // focus owner, selection, project, or hidden surface cancels this request.
    const owner = document.activeElement;
    if (owner === request.owner || (owner === document.body && !request.owner?.isConnected)) input.current?.focus();
    editorFocusRequest.current = null;
  }, [editorPosition, edit, generation, surfaceActive]);
  const messages = <>
    {body.allocationConflict ? <p role="alert" className="engineering-table-message">No space is available for table rows. Expand the table view to continue.</p> : null}
    {edit?.error ? <p id={errorId} role="alert" className="engineering-table-message">{edit.error}</p> : null}
    {feedback ? <p role="status" className="engineering-table-message">{feedback}</p> : null}
  </>;
  // F2 and the Table view (Agent 0's rulings after the fourth and fifth launches): in a bounded table (the compact grid's
  // drawer, the Table view) the region beneath the footer is bounded so that the header and the row being edited stay
  // shown (the row list pins the active row); Details opens and scrolls inside that bound (styles.css: the first line does
  // not scroll). Its cap is what the table leaves after the header, one row, and everything else in its column that takes
  // height (the footer, a message), less 1 px for heights that are not whole pixels. A table too short for them keeps
  // main's "No space is available for table rows" state, with no new words.
  useMeasuredCap(Boolean(outcome && bounded), () => root.current, "--table-outcome-cap", () => {
    const table = root.current;
    const region = table?.querySelector<HTMLElement>(":scope > .apply-outcome");
    if (!table || !region) return null;
    // Round two, should-fix 1 (Agent 0's ruling where it said it applied): the floor is read from the region as drawn,
    // its cap lifted for the reading, never summed from its parts.
    table.style.removeProperty("--table-outcome-cap");
    const header = table.querySelector<HTMLElement>(".engineering-table-header-clip");
    let others = 0;
    for (const child of Array.from(table.children) as HTMLElement[]) {
      if (child === region || child.getAttribute("role") === "grid" || child.hasAttribute("popover")) continue;
      const style = getComputedStyle(child);
      if (style.display === "none" || style.position === "absolute" || style.position === "fixed") continue;
      others += child.getBoundingClientRect().height + (parseFloat(style.marginTop) || 0) + (parseFloat(style.marginBottom) || 0);
    }
    // Never below the region's floor, its first line, Details and Close (Agent 0's ruling after the stopped last launch).
    return Math.max(table.clientHeight - (header?.getBoundingClientRect().height ?? 0) - others - (density === "compact" ? 30 : 36) - 1, drawnFloor(region));
  }, () => root.current, [outcome?.seq, density]);
  // Round one, B1: the region's keys while its edit is open. Shift+Tab from its first control returns to the cell's
  // editor and Escape is the edit's Cancel (the region goes with the edit it was about); neither applies.
  const regionKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const current = editRef.current;
    if (!current || current.pending) return;
    if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); cancel(); return; }
    if (event.key === "Tab" && event.shiftKey && event.target === event.currentTarget.querySelector("summary, button")) {
      event.preventDefault(); event.stopPropagation();
      input.current?.focus();
    }
  };
  // B2: beneath the footer at full width, also in the compact grid, never inside its 28 px status rail.
  const outcomeRegion = outcome ? <ApplyOutcomeRegion shown={outcome} testId="table-apply-outcome" label={`Outcome of Apply in ${label}`}
    control={() => (editRef.current ? input.current : null)} fallback={() => footer.current} onClose={() => setOutcome(null)}
    onKeyDown={regionKeyDown} keepFocusOnPointer capProperty={bounded ? "--table-outcome-cap" : undefined}
    // The edited row: by the persistent editor's anchor, or, in a table without one (the compact Node fields), by the
    // cell being edited (round two, G1).
    avoid={() => [root.current?.querySelector("[data-editor-anchor], .engineering-table-cell.editing")?.closest('[role="row"]') ?? null,
      root.current?.querySelector('button[data-table-action="apply"]') ?? null]} /> : null;
  return <div className={`engineering-table${bounded ? " bounded" : ""}${props.compact ? " compact-table" : ""}`} ref={root} data-table-owner={ownerId}
    onFocusCapture={(event) => {
      const cell = (event.target as HTMLElement).closest<HTMLElement>("[data-column-index]");
      if (cell) revealColumn(Number(cell.dataset.columnIndex));
      else if (event.target === input.current && edit) revealColumn(columns.findIndex((column) => column.key === edit.captured.columnKey) + 1);
    }}
    onKeyDown={(event) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      if (closeInfo(true)) { event.preventDefault(); event.stopPropagation(); return; }
      // The close, R5's regression: Escape pressed anywhere in the table while an edit is open (a header's Sort, a row's
      // name, the footer) cancels the edit here, before the shell's Escape moves focus out of the table; nothing applies.
      // The editor, a cell and the outcome region cancel for themselves, and the region's popover takes Escape first (SF5).
      if (editRef.current && !editRef.current.pending) { event.preventDefault(); event.stopPropagation(); cancel(); }
    }}
    onBlur={(event) => {
      const destination = event.relatedTarget as HTMLElement | null;
      if (!root.current?.contains(destination)) closeInfo();
      // Round two, should-fix 7: leaving the table through the outcome region (its Details, Close or popover) for a place
      // outside the table applies the open edit, as moving out of the table from the cell does. Leaving from any other
      // control in the table does not: the footer (its Cancel) and the table's chrome and controls (status and column
      // pans, Info, Table details, a header's Sort) are B4's non-committing boundaries, which keep a retained draft
      // unapplied. Moving within the table, to its own chrome, or nowhere (B1) does not apply either; Escape anywhere in
      // the table cancels the edit first. (Moving straight from the editor to a header's Sort is the editor's own blur,
      // which applies; Details, then Sort, then out of the table applies nothing. Both predate round three.)
      if (edit && !edit.pending && destination && !root.current?.contains(destination) && !ownedChrome(destination)
        && (event.target as HTMLElement).closest(".apply-outcome")) void apply();
    }}
    style={{ "--table-min-width": `${geometry.minimums.reduce((sum, value) => sum + value, 0) + geometry.gutter}px`, "--table-gutter": `${geometry.gutter}px` } as React.CSSProperties} tabIndex={-1} data-testid={`${props.testIdPrefix ?? ""}${review ? "engineering-table-review" : "engineering-table"}`}>
    {props.compact && surfaceActive && geometry.visible && chrome.target && maximumOffset > .5 ? createPortal(<div ref={columnPans} className="table-pan-pair" role="group" aria-label="Pan columns">
      <button type="button" aria-label="Earlier columns" data-table-chrome-owner={ownerId} disabled={offset <= 0}
        onPointerDown={focusPanControl} onClick={(event) => panColumns(-1, event.currentTarget)}>‹</button>
      <button type="button" aria-label="Later columns" data-table-chrome-owner={ownerId} disabled={offset >= maximumOffset - .5}
        onPointerDown={focusPanControl} onClick={(event) => panColumns(1, event.currentTarget)}>›</button>
    </div>, chrome.target) : null}
    <div role="grid" aria-label={label} aria-rowcount={viewRows.length + 1} aria-colcount={columns.length + 1}>
      <div className="engineering-table-header-clip">
      <div className="engineering-table-header-window">
      <div role="row" className="engineering-table-row engineering-table-header" style={rowStyle}>
        <div role="columnheader">{props.rowHeader ?? "Node"}</div>
        {columns.map((column, index) => <div key={column.key} role="columnheader" data-column-index={index + 1} aria-sort={sort?.columnKey === column.key && !sortUnavailable ? sort.direction : "none"}>
          <button type="button" aria-label={`Sort ${column.label}${props.compact && column.kind !== "text" ? ` [${column.unit === "per-row entered unit" ? "row unit" : column.unit}]` : ""}`} aria-describedby={props.compact ? `${infoId}-header-${column.key}` : undefined} onClick={() => setSort((current) => current?.columnKey !== column.key ? { columnKey: column.key, direction: "ascending" } : current.direction === "ascending" ? { ...current, direction: "descending" } : null)}>{column.label}{column.kind === "text" ? "" : ` [${props.compact && column.unit === "per-row entered unit" ? "row unit" : column.unit}]`} <span aria-hidden="true">{sort?.columnKey === column.key ? sort.direction === "ascending" ? "↑" : "↓" : "↕"}</span></button>
        </div>)}
      </div>
      </div>
      </div>
      <div className="engineering-table-body-slot" ref={body.ref}>
      <VirtualList items={viewRows} itemKey={(row) => row.key} activeIndex={activeIndex} pinIndex={activeIndex} revealActiveRequest={reveal} height={bounded ? Math.min(body.height, viewRows.length * (density === "compact" ? 30 : 36)) : 360} rowHeight={density === "compact" ? 30 : 36} role="rowgroup" testId={`${props.testIdPrefix ?? ""}${review ? "engineering-table-review-rows" : "engineering-table-rows"}`} renderItem={(row, index) => <div role="row" aria-rowindex={index + 2} aria-selected={selectedKey === row.key} className={`engineering-table-row${index % 2 ? " stripe" : ""}${selectedKey === row.key ? " selected" : ""}`} style={rowStyle}>
        <div role="rowheader" data-column-index={0}><button type="button" disabled={!rows.some((canonical) => canonical.key === row.key)} onClick={() => onSelect(row.key)} onContextMenu={(event) => pointerMenu(event, row.key, null)} onKeyDown={(event) => { keyboardMenu(event, row.key, null); }} title={row.label}>{row.label}{!rows.some((canonical) => canonical.key === row.key) ? " (removed edit)" : ""}</button></div>
        {columns.map((column, index) => {
          const address = { rowKey: row.key, columnKey: column.key }; const editing = sameCell(edit?.captured ?? null, address);
          return <div key={column.key} role="gridcell" data-column-index={index + 1} aria-owns={editing && props.persistentEditor ? editorId : undefined} aria-selected={sameCell(focused, address)} title={row.cells[column.key].unavailable} aria-readonly={Boolean(row.cells[column.key].readonly)} data-kind={column.kind} className={`engineering-table-cell${row.cells[column.key].readout ? " has-readout" : ""}${editing ? " editing" : ""}${editing && edit?.error ? " invalid" : ""}`}>
            {editing && edit ? props.persistentEditor ? <span className="engineering-table-editor-anchor" data-editor-anchor={edit.captured.token} /> : editor : <button type="button" disabled={!rows.some((canonical) => canonical.key === row.key)} data-table-cell="true" data-row-key={row.key} data-column-key={column.key} data-testid={`${review ? "review" : "table"}-cell-${row.label}-${column.key}`} aria-label={`${row.label} ${column.label}: ${row.cells[column.key].value}${column.kind === "text" ? "" : ` ${row.cells[column.key].unit}`}`} tabIndex={sameCell(rovingFocus, address) ? 0 : -1} onPointerDown={() => { pointerFocus.current = address; }} onFocus={() => {
              if (!sameCell(pointerFocus.current, address) && !editRef.current && !sameCell(focused, address)) focusCell(address, false);
            }} onBlur={() => { if (sameCell(pointerFocus.current, address)) pointerFocus.current = null; }} onClick={() => {
              pointerFocus.current = null;
              if (editRef.current) { void apply(address, true); return; }
              if (sameCell(focused, address)) startEdit(address); else focusCell(address);
            }} onDoubleClick={() => { if (!editRef.current) startEdit(address); }} onContextMenu={(event) => pointerMenu(event, row.key, column.key)} onKeyDown={(event) => { if (!keyboardMenu(event, row.key, column.key)) cellKey(event, address, false); }}>{row.cells[column.key].value}</button>}
            {row.cells[column.key].showUnit ? <span className="engineering-table-unit" title={editing && edit ? edit.captured.unit : row.cells[column.key].unit}>{(editing && edit ? edit.captured.unit : row.cells[column.key].unit) || "unit missing"}</span> : null}
            {row.cells[column.key].readout ? <small aria-label="Quantity readout">{row.cells[column.key].readout}</small> : null}
          </div>;
        })}
      </div>} />
      </div>
    </div>
    {props.persistentEditor && edit ? <div className="engineering-table-editor-layer" style={editorPosition.clip}>
      <div className="engineering-table-editor-position" style={editorPosition.box}>{editor}</div>
    </div> : null}
    {enumeration.popup}
    {/* Keep the editor focused until a footer click; no action occurs on pointer-down. */}
    <div className="engineering-table-footer" ref={footer} role="group" aria-label={`${label} footer`} tabIndex={-1}>
      <OverflowRail enabled={Boolean(props.compact)} name="table status" owner={ownerId}>
      {edit ? <><span>Editing {columns.find((column) => column.key === edit.captured.columnKey)?.label} · {edit.captured.row.label}</span><button type="button" data-table-action="apply" onPointerDown={(event) => event.preventDefault()} disabled={edit.pending || busy} onClick={() => void apply(undefined, true)} title={review ? "Keep draft (Enter)" : "Apply (Enter)"}>{review ? "Keep draft" : "Apply"}</button><button type="button" data-table-action="cancel" onPointerDown={(event) => event.preventDefault()} disabled={edit.pending} onClick={cancel} title="Cancel (Escape)">Cancel</button></> : <span>{matchingRows.length} of {rows.length} rows</span>}
      {sortUnavailable ? <span role="status">{props.sortUnavailableText ?? "Quantity sort unavailable; showing input order while values or units cannot be converted."}</span> : null}
      {sort ? <button type="button" onClick={() => setSort(null)}>{sortUnavailable ? "Requested sort" : "Sorted"} by {columns.find((column) => column.key === sort.columnKey)?.label} · Clear</button> : null}
      {edit && !rows.some((row) => row.key === edit.captured.rowKey) ? <span role="alert">The edited row was removed. This retained draft cannot be applied; Cancel to return to the current model.</span>
        : edit && !matchingRows.some((row) => row.key === edit.captured.rowKey) ? <span>Editing row retained outside the filter.</span> : null}
      {props.compact ? messages : null}
      </OverflowRail>
      {props.compact ? <button ref={infoButton} type="button" aria-label={`${label} Info`} data-table-chrome-owner={ownerId} popoverTarget={infoId} onPointerDown={(event) => event.preventDefault()}>Info</button> : null}
    </div>
    {props.compact ? <div id={infoId} className="engineering-table-info" popover="auto" role="dialog" aria-label={`${label} Info`} data-table-chrome-owner={ownerId} tabIndex={-1}
      onToggle={(event) => { const open = event.currentTarget.matches(":popover-open"); setInfoOpen(open); if (open) event.currentTarget.focus(); }}>
      <button type="button" data-table-chrome-owner={ownerId} onClick={() => closeInfo(true)}>Close Info</button>
      <p>{matchingRows.length} of {rows.length} rows.</p>
      {edit ? <p>Editing {column?.label} · {edit.captured.row.label}</p> : null}
      {sortUnavailable ? <p>{props.sortUnavailableText ?? "Quantity sort unavailable; showing input order while values or units cannot be converted."}</p> : null}
      {sort ? <p>{sortUnavailable ? "Requested sort" : "Sorted"} by {columns.find((column) => column.key === sort.columnKey)?.label}.</p> : null}
      {edit && !rows.some((row) => row.key === edit.captured.rowKey) ? <p>The edited row was removed. This retained draft cannot be applied; Cancel to return to the current model.</p>
        : edit && !matchingRows.some((row) => row.key === edit.captured.rowKey) ? <p>Editing row retained outside the filter.</p> : null}
      {body.allocationConflict ? <p>No space is available for table rows. Expand the table view to continue.</p> : null}
      {edit?.error ? <p>{edit.error}</p> : null}
      {feedback ? <p>{feedback}</p> : null}
      <h3>Columns</h3>
      {columns.map((item) => <p id={`${infoId}-header-${item.key}`} key={item.key}>{item.unit === "per-row entered unit" ? ({ elastic: "Elastic modulus", shear: "Shear modulus", thermal: "Thermal expansion coefficient", outside: "Outside diameter", wall: "Wall thickness" } as Record<string, string>)[item.key] ?? item.label : item.label}{item.kind === "text" ? "" : item.unit === "per-row entered unit" ? " — unit as entered in each row." : ` [${item.unit}]`}</p>)}
    </div> : null}
    {!props.compact ? messages : null}
    {outcomeRegion}
    {menu ? (() => {
      const row = rows.find((candidate) => candidate.key === menu.rowKey);
      const args: TableContextMenuArgs = { rowKey: menu.rowKey, rowLabel: row?.label ?? menu.rowKey, leading: cellCommands(menu.rowKey, menu.columnKey), request: menu.request, onClose: () => setMenu(null), serial: menu.serial };
      return renderContextMenu ? renderContextMenu(args)
        : <ContextMenu key={menu.serial} label={`Commands for ${args.rowLabel}`} entries={args.leading} request={args.request} onClose={args.onClose} testId="table-context-menu" />;
    })() : null}
  </div>;
}

/** Observe a finite allocated slot, never the intrinsic list content. Hidden
 * retained surfaces keep their last positive viewport until they are revealed. */
export function useTableBodyHeight(bounded: boolean, active: boolean) {
  const [element, setElement] = useState<HTMLDivElement | null>(null);
  const [height, setHeight] = useState(bounded ? 0 : 360);
  const [measured, setMeasured] = useState(false);
  useLayoutEffect(() => {
    if (!bounded || !active || !element) return;
    const measure = () => {
      if (!element.isConnected || element.closest("[hidden]") || element.clientWidth === 0) return;
      const available = element.clientHeight;
      setMeasured(true);
      setHeight((previous) => previous === available ? previous : available);
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [bounded, active, element]);
  return { ref: setElement, height, allocationConflict: bounded && active && measured && height === 0 };
}

/** Chromium drops native text-Undo when an input's ancestor is moved, even if
 * React restores focus to the same node. Projected families keep the editor in
 * one DOM position and only move its visual box as the keyed rows reorder. */
function usePersistentEditorPosition(root: React.RefObject<HTMLDivElement | null>, enabled: boolean, token: number | undefined, rows: readonly TableRow[], active: boolean, columnOffset: number) {
  const [position, setPosition] = useState<{ clip: React.CSSProperties; box: React.CSSProperties }>({ clip: { visibility: "hidden" }, box: {} });
  useLayoutEffect(() => {
    if (!enabled) return;
    const host = root.current;
    if (!host) return;
    const measure = () => {
      const anchor = host.querySelector<HTMLElement>(`[data-editor-anchor="${token}"]`);
      const grid = host.querySelector<HTMLElement>('[role="grid"]');
      if (!anchor || !grid || !active) {
        setPosition((previous) => previous.clip.visibility === "hidden" ? previous : { clip: { visibility: "hidden" }, box: previous.box }); return;
      }
      // Inert ancestry already excludes interaction, but still has a live
      // layout (e.g. a page over the stage). Keep measuring that layout. A
      // display-hidden surface keeps its last usable placement until revealed.
      if (host.closest("[hidden]")) return;
      const a = anchor.getBoundingClientRect(), h = host.getBoundingClientRect(), g = grid.getBoundingClientRect();
      if (a.width <= 0 || a.height <= 0 || h.width <= 0 || h.height <= 0) return;
      const b = host.querySelector<HTMLElement>(".engineering-table-body-slot")!.getBoundingClientRect();
      const viewport = host.querySelector<HTMLElement>('[role="rowgroup"]')!, v = viewport.getBoundingClientRect();
      const top = Math.max(a.top, b.top, g.top, v.top), right = Math.min(a.right, b.right, g.left + grid.clientWidth, v.left + viewport.clientWidth);
      const bottom = Math.min(a.bottom, b.bottom, g.top + grid.clientHeight, v.top + viewport.clientHeight), left = Math.max(a.left, b.left, g.left, v.left);
      const next = { clip: { clipPath: `inset(${Math.max(0, top - h.top)}px ${Math.max(0, h.right - right)}px ${Math.max(0, h.bottom - bottom)}px ${Math.max(0, left - h.left)}px)` },
        box: { left: a.left - h.left, top: a.top - h.top, width: a.width, height: a.height } };
      setPosition((previous) => JSON.stringify(previous) === JSON.stringify(next) ? previous : next);
    };
    measure();
    host.addEventListener("scroll", measure, true);
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    observer?.observe(host);
    const anchor = host.querySelector<HTMLElement>(`[data-editor-anchor="${token}"]`); if (anchor) observer?.observe(anchor);
    return () => { host.removeEventListener("scroll", measure, true); observer?.disconnect(); };
  }, [root, enabled, token, rows, active, columnOffset]);
  return position;
}
