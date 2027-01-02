import { useEffect, useId, useState } from "react";
import type { SelectionKey } from "@swbpipe/app";
import type { Panel, PanelProps } from "../../panels.js";
import type { Run } from "../../session.js";
import { resultAge } from "../result-export/csvProvenance.js";
import { csvFailure } from "../result-export/csvSave.js";
import { hasDrawingPlace } from "../workspace/modelSelection.js";
import registration from "./panel.json" with { type: "json" };
import { PackChanges } from "./PackChanges.js";
import { saveOutcomes } from "./stressRatioSave.js";
import { KINDS, evaluateRules, firstView, rangeText, recordsOf, shownColumns, turn, type Kind, type RatioRow, type RatioTable, type RatioView } from "./stressRatioTable.js";

const KIND_NAMES: Readonly<Record<Kind, string>> = {
  looks_wrong: "Values that look wrong", exceeding: "Exceeding", within: "Within", no_outcome: "No outcome",
};

function Reading({ label, value }: { label: string; value: string }) {
  const id = useId();
  return <span className="ratio-reading"><span id={id}>{label}</span> <output aria-labelledby={id}>{value}</output></span>;
}

function Chosen({ page, row }: { page: RatioTable; row: RatioRow }) {
  const cell = Object.fromEntries(page.columns.map(([key], index) => [key, row.cells[index]]));
  const units: Record<string, string> = { value: cell.unit, limit: cell.limit_unit };
  return <div className="ratio-cells">
    {page.columns.filter(([key]) => cell[key] && !["unit", "limit_unit", "inputs"].includes(key)).map(([key, title]) =>
      <Reading key={key} label={title} value={units[key] ? cell[key] + " " + units[key] : cell[key]} />)}
    {row.readings.map(({ input_id: name, read, row_id }) =>
      <Reading key={"solved " + name} label={"Input " + name} value={`${read.value} ${read.unit}, solved as ${row_id}`} />)}
    {row.entered?.map(({ input_id: name, read }) =>
      <Reading key={"entered " + name} label={"Input " + name} value={`${read.value} ${read.unit}, entered`} />)}
  </div>;
}

type Answer = Readonly<{ key: string } & ({ page: RatioTable; failure?: never } | { failure: string; page?: never })>;

function Outcomes({ session, snapshot, run, onSelect }: Pick<PanelProps, "session" | "snapshot" | "onSelect"> & { run: Run }) {
  const [view, setView] = useState<RatioView>(firstView);
  const [answer, setAnswer] = useState<Answer>();
  const [chosen, choose] = useState<number>();
  const [saved, setSaved] = useState<Readonly<{ busy?: boolean; message?: string; failure?: string }>>({});
  const { id: solve, revision } = run;
  // Why: An outcome of an earlier pack must never stand under the pack that is open now.
  const key = JSON.stringify([solve, revision, snapshot.pack, snapshot.view?.revision, view]);
  useEffect(() => {
    let obsolete = false;
    setSaved({});
    evaluateRules(session, { solve, revision }, view).then(
      page => { if (!obsolete) setAnswer({ key, page }); },
      error => { if (!obsolete) setAnswer({ key, failure: error instanceof Error ? error.message : String(error) }); });
    return () => { obsolete = true; };
  }, [session, key]);
  const page = answer?.key === key ? answer.page : undefined;
  const failure = answer?.key === key ? answer.failure : undefined;
  if (failure) {
    return <p className="issue" role="alert"><Reading label="Rule outcomes" value={failure + ". No ratio is shown."} /></p>;
  }
  if (!page) return <p role="status" aria-busy="true">Evaluating the rule pack.</p>;
  const current = page.current && !!run.outcome?.current;
  const row = page.rows.find(item => item.position === chosen) ?? page.rows[0];
  const model = snapshot.view;
  const places = (item: RatioRow) => {
    const resolved = current && model?.revision === revision &&
      model.state === page.identity.state && page.pack.revision === snapshot.pack
      ? recordsOf(page, item).filter(record => hasDrawingPlace(model.geometry, record)) : [];
    // Why: Several stations can belong to one member. A missing station must never make a row look unambiguous.
    const records = new Map(resolved.map(record => [JSON.stringify([record.kind, record.id]), record]));
    const target = resolved.length === item.places.length && records.size === 1 ? resolved[0] : undefined;
    return { records, target };
  };
  const show = (record: SelectionKey) => {
    const live = session.snapshot();
    if (live.view === model && live.pack === snapshot.pack && live.runs.includes(run)) onSelect?.(record);
  };
  const activate = (item: RatioRow) => {
    choose(item.position);
    const { target } = places(item);
    if (target) show(target);
  };
  const columns = shownColumns(page);
  const save = async () => {
    setSaved({ busy: true });
    try {
      setSaved({ message: await saveOutcomes(session, page, view) });
    } catch (error) {
      setSaved({ failure: csvFailure(error) });
    }
  };
  return <>
    <div className="ratio-controls">
      <Reading label="Rule pack" value={page.pack.name} /> <Reading label="Pack status" value={page.pack.status} />
      {" "}<Reading label="Solve status" value={resultAge(current, revision, snapshot.view?.revision)} />
    </div>
    <ul className="ratio-summary" aria-label="Summary">
      {page.summary.statements.map(statement => <li key={statement}>{statement}</li>)}
    </ul>
    <div className="ratio-controls">
      <label>Show <select aria-label="Outcomes to show" value={view.show ?? ""}
        onChange={event => setView({ ...firstView, show: KINDS.find(kind => kind === event.currentTarget.value) })}>
        <option value="">All</option>
        {KINDS.map(kind => <option key={kind} value={kind}>{KIND_NAMES[kind]}</option>)}
      </select></label>
      <Reading label="Rows shown" value={rangeText(page)} />
      <button type="button" disabled={page.offset === 0} onClick={() => setView(turn(view, false))}>Previous</button>
      <button type="button" disabled={page.offset + page.rows.length >= page.total}
        onClick={() => setView(turn(view, true))}>Next</button>
    </div>
    <div className="ratio-grid">
      <table aria-label={"Outcomes of " + page.pack.name}>
        <thead><tr>{columns.map(({ key: column, title }) => <th scope="col" key={column}>{title}</th>)}</tr></thead>
        <tbody>{page.rows.map(item => <tr key={item.position} data-kind={item.kind} aria-selected={item === row}
          tabIndex={0} onClick={() => activate(item)} onKeyDown={event => {
            if (event.key !== "Enter" && event.key !== " ") return;
            event.preventDefault();
            if (!event.repeat) activate(item);
          }}>{columns.map(({ key: column, index }) => <td key={column} data-column={column}>{item.cells[index]}</td>)}</tr>)}</tbody>
      </table>
    </div>
    <small>Worst first. 6 significant digits. Choose a row for its inputs.</small>
    {row && <section className="ratio-detail" aria-label="Chosen row">
      <Chosen page={page} row={row} />
      {onSelect && Array.from(places(row).records, ([key, record]) => <button type="button" key={key}
        onClick={() => show(record)}>Show {record.id} in model</button>)}
    </section>}
    {session.offered.has("save_rule_outcomes") && <div className="ratio-save" aria-busy={!!saved.busy}>
      {saved.failure && <p role="alert">{saved.failure}</p>}
      {saved.message && <Reading label="CSV save" value={saved.message} />}
      <button type="button" className="primary" disabled={saved.busy} onClick={save}>{saved.busy ? "Saving…" : "Save CSV"}</button>
    </div>}
    <small>The rules and limits are your own. SWBPIPE supplies none and does not judge compliance with a code.</small>
  </>;
}

export function StressRatioTablePanel({ session, snapshot, initialSolve, onSelect }: PanelProps) {
  const [choice, choose] = useState(initialSolve);
  const completed = snapshot.runs.filter(run => run.outcome?.report.result_available);
  // Why: A link from a specific job must never substitute the latest one.
  const active = completed.find(run => run.id === choice) ?? (initialSolve ? undefined : completed[0]);
  const selected = active?.id;
  useEffect(() => { if (!initialSolve) choose(selected); }, [initialSolve, selected]);
  if (!session.offered.has("evaluate_rules")) return <p>Rule outcomes are unavailable.</p>;
  const changes = <PackChanges session={session} revision={snapshot.pack} />;
  if (!completed.length) return <>{changes}<p>Run Solve first. A rule is evaluated on a solve.</p></>;
  return <div className="stress-ratio">
    <label className="ratio-picker">Solve
      <select aria-label="Solve to evaluate" value={selected ?? ""} onChange={event => choose(event.currentTarget.value)}>
        {!active && <option value="" disabled>Preview unavailable · Choose another solve</option>}
        {completed.map(run => <option key={run.id} value={run.id}>Revision {run.revision} · {run.previewName || run.id}</option>)}
      </select>
    </label>
    {changes}
    {active && <Outcomes key={JSON.stringify([active.id, snapshot.pack])} session={session} snapshot={snapshot} run={active} onSelect={onSelect} />}
  </div>;
}

export default {
  ...registration, content: StressRatioTablePanel,
  solveAction: session => session.offered.has("evaluate_rules") ? "Evaluate rules" : undefined,
} satisfies Panel;
