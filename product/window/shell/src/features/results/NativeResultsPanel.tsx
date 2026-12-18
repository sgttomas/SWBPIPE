import { useEffect, useId, useState } from "react";
import type { Run, Session } from "../../session.js";
import { firstView, type Filter, type ResultTable, type View } from "../result-export/csvTable.js";
import { cell, displayed, filterKey } from "../result-export/csvValues.js";
import { resultAge } from "../result-export/csvProvenance.js";
import { ResultExportPanel } from "../result-export/ResultExportPanel.js";
import { prepareTable } from "../result-export/resultExportAdapter.js";
import { selectedRow } from "../result-export/resultRefLookup.js";
import { rangeText, stepIndex, turn } from "./resultsNavigator.js";
import { columnOrder, numericColumn, RESULT_SORT_RULE_TEXT, sortBy } from "./resultSort.js";

type Props = { session: Session; run: Run; revision?: number };
type Reply = { view: View } & (
  { page: ResultTable; failure?: never } | { failure: string; page?: never }
);

function Reading({ label, value }: { label: string; value: string }) {
  const id = useId();
  return <span className="result-reading"><span id={id}>{label}</span>
    <output aria-labelledby={id}>{value || "Unstated"}</output></span>;
}

export function NativeResultsPanel({ session, run, revision }: Props) {
  const [view, request] = useState(firstView);
  const [response, setResponse] = useState<Reply>();
  const [selected, select] = useState<number>();
  const { id: solve, revision: solved } = run;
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
  const page = answer?.page;
  const current = !!page?.current && !!run.outcome?.current;
  const row = selectedRow(page, selected);
  const filter = (patch: Filter) => request({ ...view, offset: 0, filter: { ...view.filter, ...patch } });
  const units = view.units;

  return <div className="result-detail" aria-busy={!answer}>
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
      <button type="button" onClick={() => { select(undefined); request(firstView()); }}>Reset</button>
    </div>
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
            <tr key={item.ordinal} aria-selected={item === row} tabIndex={item === row ? 0 : -1}
              onClick={() => select(item.ordinal)} onKeyDown={event => {
                if (["ArrowDown", "ArrowUp"].includes(event.key)) {
                  event.preventDefault();
                  const next = stepIndex(page.rows.length, index, event.key === "ArrowDown");
                  if (next !== null) {
                    select(page.rows[next].ordinal);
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
        </div>
        <p><Reading label="Sign convention" value={row.sign} /></p>
        <div className="result-filters">
          <button type="button" onClick={() => filter({ entities: [filterKey(page, row, "entity")] })}>This entity</button>
          <button type="button" onClick={() => filter({ case: filterKey(page, row, "case") })}>This case</button>
          <button type="button" onClick={() => filter({ kinds: [filterKey(page, row, "kind")] })}>This quantity</button>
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
