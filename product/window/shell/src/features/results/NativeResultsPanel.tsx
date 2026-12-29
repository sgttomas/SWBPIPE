import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { PanelProps } from "../../panels.js";
import type { Location } from "../workspace/modelSelection.js";
import { SupportLoadSummaryPanel, supportComponent, supportMismatch, useSolvedSupports } from "./SupportLoadSummaryPanel.js";
import { StressSection, useSections } from "./StressSection.js";
import { locateResult, tablePlace } from "./locateResult.js";
import type { Run, Session } from "../../session.js";
import { firstView, type Filter, type ResultRow, type ResultTable, type View } from "../result-export/csvTable.js";
import { cell, displayed, filterKey } from "../result-export/csvValues.js";
import { resultAge, sameSource } from "../result-export/csvProvenance.js";
import { ResultExportPanel } from "../result-export/ResultExportPanel.js";
import { prepareTable } from "../result-export/resultExportAdapter.js";
import { selectedRow } from "../result-export/resultRefLookup.js";
import { rangeText, stepIndex, turn } from "./resultsNavigator.js";
import { columnOrder, numericColumn, RESULT_SORT_RULE_TEXT, sortBy } from "./resultSort.js";

type Props = {
  session: Session; run: Run; revision?: number;
  record?: PanelProps["selected"]; onLocateResult?: PanelProps["onLocateResult"];
};
type Reply = { view: View } & (
  { page: ResultTable; failure?: never } | { failure: string; page?: never }
);

function Reading({ label, value }: { label: string; value: string }) {
  const id = useId();
  return <span className="result-reading"><span id={id}>{label}</span>
    <output aria-labelledby={id}>{value || "Unstated"}</output></span>;
}

export function NativeResultsPanel({ session, run, revision, record, onLocateResult }: Props) {
  const [view, setView] = useState(firstView);
  const [response, setResponse] = useState<Reply>();
  // Why: An explicit deselection must not fall back to the first row.
  const [selected, select] = useState<number|null>();
  const priorRecord = useRef<typeof record>(undefined);
  type Link = { owner: symbol; ordinal: number; location: Location; units: View["units"] };
  const linked = useRef<Link | undefined>(undefined);
  function request(next: View) {
    if (selected === null && next.filter !== view.filter) select(undefined);
    setView(next);
  }
  const { id: solve, revision: solved } = run;
  const sections = useSections(session, solve, solved, revision);
  useEffect(() => {
    let obsolete = false;
    async function read() {
      try {
        const page = await prepareTable(session, { solve, revision: solved }, view);
        if (!obsolete) setResponse({ view, page });
      } catch (error) {
        if (!obsolete) setResponse({ view, failure: String(error) });
      }
    }
    void read();
    return () => { obsolete = true; };
  }, [session, solve, solved, view]);

  const answer = response?.view === view ? response : undefined;
  const canInspect = revision !== undefined && session.offered.has("read_solved_view");
  const inspecting = canInspect && view.filter.kinds?.[0] === supportComponent;
  const membership = useSolvedSupports(session, solve, solved, inspecting ? revision : undefined);
  const supports = membership?.supports;
  const chosenId = view.filter.entities?.[0];
  const mismatch = supports && answer?.page && supportMismatch(supports, answer.page, chosenId);
  const page = inspecting && (!supports || mismatch) ? undefined : answer?.page;
  const current = !!page?.current && !!run.outcome?.current;
  const canLocate = onLocateResult && session.offered.has("read_view_array");
  const [notice, setNotice] = useState<string>();
  const noticeLabel = useId();
  const [locating, setLocating] = useState(false);
  const requested = useRef(0);
  useLayoutEffect(() => {
    setLocating(false);
    return () => { requested.current++; };
  }, [page, revision, record, onLocateResult]);
  useLayoutEffect(() => {
    setNotice(undefined);
  }, [page, revision]);
  useLayoutEffect(() => {
    if (!page) return;
    const previous = priorRecord.current;
    const moved = previous?.kind!==record?.kind || previous?.id!==record?.id;
    if (moved) setNotice(undefined);
    if (current && revision===solved) {
      const matching = record ? page.rows.filter(item => tablePlace(page,item)===record.id) : [];
      if (matching.length) select(before => matching.some(item => item.ordinal===before) ? before : matching[0].ordinal);
      else if (moved) select(null);
      if (moved && !matching.some(item=>item.ordinal===linked.current?.ordinal)) {
        linked.current = undefined;
      }
    }
    // Why: A new page can supersede an array read before it confirms the displayed units.
    const prior = linked.current;
    if (prior && prior.units !== view.units) {
      const updated = prior.location.source && sameSource(page.identity, prior.location.source) &&
        page.rows.find(item=>item.ordinal===prior.ordinal);
      if (updated) void choose(updated, prior.location);
      else unlink(prior.location);
    }
  }, [record, page, current, revision, solved, view.units]);
  useLayoutEffect(() => {
    if (page) priorRecord.current = record;
  });
  const row = selected===null ? undefined : selectedRow(page, selected);
  // Why: A filtered page can preview its first number without selecting a different model record.
  const marked = page && row && current && revision === solved && record &&
    tablePlace(page,row) !== record.id ? undefined : row;
  function unlink(prior?: Location) {
    linked.current = undefined;
    onLocateResult?.(prior && {...prior, refresh: true, reading: undefined}, prior);
  }
  async function choose(item: ResultRow, refreshOf?: Location) {
    const sequence = ++requested.current;
    if (!refreshOf) linked.current = undefined;
    select(item.ordinal);
    setNotice(undefined);
    if (!page || !onLocateResult || !canLocate || !revision) return;
    setLocating(true);
    function failedLookup() {
      // Why: The earlier drawing can outlive the panel that opened it. Only the shell knows which reading is active.
      if (refreshOf) return unlink(refreshOf);
      if (solved === revision) {
        // Why: Releasing the old highlight is part of this row choice, not an external deselection.
        priorRecord.current = undefined;
        return unlink();
      }
      onLocateResult?.(undefined, undefined, "earlier-only");
    }
    try {
      const target = await locateResult(session, page, item, revision);
      if (requested.current !== sequence || session.snapshot().view?.revision !== revision) return;
      if (!target) {
        setNotice("This reading has no location on the drawing.");
        return failedLookup();
      }
      const location = refreshOf ? {...target, refresh: true} : target;
      linked.current = {owner:sections.owner, ordinal:item.ordinal, location, units:view.units};
      onLocateResult(location, refreshOf);
    } catch (error) {
      if (requested.current === sequence && session.snapshot().view?.revision === revision) {
        failedLookup();
        setNotice(error instanceof Error ? error.message : String(error));
      }
    } finally {
      if (requested.current === sequence) setLocating(false);
    }
  }
  const filter = (patch: Filter) => request({ ...view, offset: 0, filter: { ...view.filter, ...patch } });
  const rowFilters = [
    ["Entity", "entities", view.filter.entities?.[0]],
    ["Case", "case", view.filter.case],
    ["Frame", "frame", view.filter.frame],
    ["Quantity", "kinds", view.filter.kinds?.[0]],
  ] as const;
  const units = view.units;

  return <div className="result-detail" aria-busy={!answer || locating || (inspecting && !membership)}>
    <div className="result-state">
      {page && <span className={current && revision === solved ? "active-state" : ""}>
        <Reading label="Table status" value={resultAge(current, solved, revision)} />
      </span>}
      <span>Revision {solved}</span>
      <span title={solve}>{solve}</span>
    </div>
    <div className="result-controls">
      <label>Search
        <input type="search" aria-label="Search results" placeholder="Find a row or value"
          value={view.filter.text || ""} onChange={e => filter({ text: e.currentTarget.value })} />
      </label>
      <label>Family
        <select aria-label="Result family" value={view.filter.family || "all"} onChange={e => filter({ family: e.currentTarget.value })}>
          <option value="all">All results</option>
          <option value="displacement">Displacements</option>
          <option value="rotation">Rotations</option>
          <option value="force">Forces</option>
          <option value="moment">Moments</option>
          <option value="stress">Stresses</option>
          <option value="reaction">Support loads</option>
          <option value="other">Other results</option>
        </select>
      </label>
      <label>Units
        <select aria-label="Display units" value={units} onChange={e => {
          const sort = view.sort;
          const reset = sort?.column === "unit" || sort?.column === "si_unit";
          request({ ...view, units: e.currentTarget.value === "si" ? "si" : "stored",
            sort: reset ? undefined : sort, offset: reset ? 0 : view.offset });
        }}>
          <option value="stored">Stored</option><option value="si">SI</option>
        </select>
      </label>
      {canInspect && !inspecting && <button type="button" onClick={() =>
        filter({ family: "reaction", kinds: [supportComponent], entities: undefined })}>Support components</button>}
      <button type="button" onClick={() => { select(undefined); request(firstView()); }}>Reset</button>
    </div>
    {rowFilters.some(([, , value]) => value !== undefined) && <div className="result-filters">
      {rowFilters.map(([label, key, value]) => value !== undefined && <div key={key} className="result-filters">
        <Reading label={label + " filter"} value={value} />
        <button type="button" onClick={() => filter({ [key]: undefined })}>Clear {label.toLowerCase()} filter</button>
      </div>)}
    </div>}
    {supports && <SupportLoadSummaryPanel nodes={supports.nodes} chosenId={chosenId}
      focusedId={revision === solved && record?.kind === "support" ? record.id : undefined}
      choose={id => filter({ entities: id ? [id] : undefined })} />}
    {(membership?.failure || mismatch) && <p className="issue" role="alert">{membership?.failure || mismatch}</p>}
    {answer?.failure && <p className="issue" role="alert">{answer.failure}</p>}
    {page && <>
      <div className="result-count">
        <Reading label="Result rows" value={rangeText(page)} />
        <span>6 significant digits</span>
        <div>
          <button type="button" disabled={page.offset === 0} onClick={() => request(turn(view, false))}>Previous</button>
          <button type="button" disabled={page.offset + page.rows.length >= page.total}
            onClick={() => request(turn(view, true))}>Next</button>
        </div>
      </div>
      <div className="results-grid">
        <table aria-label="Solved results">
          <thead><tr>{page.columns.map(([key, label]) => {
            const direction = columnOrder(key, view.sort);
            return <th scope="col" key={key} aria-sort={direction}>
              <button type="button" aria-label={"Sort by " + label}
                onClick={() => request({ ...view, sort: sortBy(key, view.sort), offset: 0 })}>
                {label} <span aria-hidden="true">{direction === "ascending" ? "↑" : direction ? "↓" : "↕"}</span>
              </button>
            </th>;
          })}</tr></thead>
          <tbody>{page.rows.map((item, index) =>
            <tr key={item.ordinal} aria-selected={item === marked} tabIndex={item === (row ?? page.rows[0]) ? 0 : -1}
              onClick={() => void choose(item)} onKeyDown={event => {
                if (event.key === "Enter" || event.key === " ") {
                  event.preventDefault();
                  void choose(item);
                }
                if (["ArrowDown", "ArrowUp"].includes(event.key)) {
                  event.preventDefault();
                  const next = stepIndex(page.rows.length, index, event.key === "ArrowDown");
                  if (next !== null) {
                    void choose(page.rows[next]);
                    event.currentTarget.parentElement!.children[next].scrollIntoView?.({ block: "nearest" });
                    (event.currentTarget.parentElement!.children[next] as HTMLElement).focus();
                  }
                }
              }}>
              {page.columns.map(([key], i) => <td key={key} data-column={key}>{item.cells[i]}</td>)}
            </tr>)}</tbody>
        </table>
      </div>
      {page.rows.some(item => item.cells.some(text => text.startsWith("'"))) &&
        <small>An initial apostrophe marks text in the table and CSV. Filters use the original label.</small>}
      {row && <div className="result-selection">
        <div className="result-summary">
          <Reading label="Quantity" value={cell(page, row, "quantity")} />
          <Reading label="Shown value" value={displayed(page, row)} />
        </div>
        <div className="result-place">
          <Reading label="Entity" value={cell(page, row, "entity")} />
          <Reading label="Case" value={cell(page, row, "case")} />
          <Reading label="Frame" value={cell(page, row, "frame")} />
          <Reading label="Component" value={cell(page, row, "component")} />
          <Reading label="Location" value={cell(page, row, "station")} />
          {revision !== undefined && row.value !== null &&
            <StressSection key={row.ordinal} session={session} page={page} item={row} revision={revision}
              sections={sections} pending={locating} available={linked} />}
        </div>
        <p><Reading label="Sign convention" value={row.sign} /></p>
        {notice && <div className="result-reading">
          <span id={noticeLabel}>Result location</span>
          <p role="status" aria-labelledby={noticeLabel}>{notice}</p>
        </div>}
        <div className="result-filters">
          {canLocate && row.value !== null && <button type="button" onClick={() => void choose(row)}>Show in model</button>}
          {!view.filter.entities && <button type="button" onClick={() => filter({ entities: [filterKey(page, row, "entity")] })}>This entity</button>}
          {!view.filter.case && <button type="button" onClick={() => filter({ case: filterKey(page, row, "case") })}>This case</button>}
          {!view.filter.frame && <button type="button" onClick={() => filter({ frame: filterKey(page, row, "frame") })}>This frame</button>}
          {!view.filter.kinds && <button type="button" onClick={() => filter({ kinds: [filterKey(page, row, "kind")] })}>This quantity</button>}
        </div>
        <details>
          <summary>Source and identity</summary>
          <dl className="readings">
            <dt>Entered source</dt><dd>{cell(page, row, "source_value")}</dd>
            <dt>Result</dt><dd>{cell(page, row, "id")}</dd>
            <dt>State</dt><dd>{page.identity.state}</dd>
            {row.sources.length > 0 && <><dt>Sources</dt><dd>{row.sources.join(", ")}</dd></>}
          </dl>
        </details>
      </div>}
      {view.sort && <div className="result-order">
        <small>{numericColumn(view.sort.column) ? RESULT_SORT_RULE_TEXT : "Sorted by column"}</small>
        <button type="button" onClick={() => request({ ...view, offset: 0, sort: undefined })}>Publication order</button>
      </div>}
      <ResultExportPanel session={session} page={page} />
    </>}
  </div>;
}
