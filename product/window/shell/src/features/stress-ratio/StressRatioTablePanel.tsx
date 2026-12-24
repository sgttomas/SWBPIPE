import { useEffect, useState } from "react";
import type { Panel, PanelProps } from "../../panels.js";
import type { Run } from "../../session.js";
import { resultAge } from "../result-export/csvProvenance.js";
import { rangeText, turn } from "../results/resultsNavigator.js";
import registration from "./panel.json" with { type: "json" };
import { saveOutcomes } from "./stressRatioSave.js";
import { KINDS, evaluateRules, firstView, recordsOf, shownColumns, type Kind, type RatioTable, type RatioView } from "./stressRatioTable.js";

const KIND_NAMES: Readonly<Record<Kind, string>> = {
  looks_wrong: "Values that look wrong", exceeding: "Exceeding", within: "Within", no_outcome: "No outcome",
};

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
  if (failure) return <p className="issue" role="alert">{failure}. No ratio is shown.</p>;
  if (!page) return <p role="status">Evaluating the rule pack.</p>;
  const current = page.current && !!run.outcome?.current;
  const row = page.rows.find(item => item.position === chosen);
  const columns = shownColumns(page);
  const save = async () => {
    setSaved({ busy: true });
    try {
      setSaved({ message: await saveOutcomes(session, page, view) });
    } catch (error) {
      setSaved({ failure: error instanceof Error ? error.message : String(error) });
    }
  };
  return <>
    <p className="ratio-pack"><strong>{page.pack.name}</strong> <span>{page.pack.status}</span>
      {" "}<span>{resultAge(current, revision, snapshot.view?.revision)}</span></p>
    <ul className="ratio-summary" aria-label="Summary">
      {page.summary.statements.map(statement => <li key={statement}>{statement}</li>)}
    </ul>
    <div className="ratio-controls">
      <label>Show <select aria-label="Outcomes to show" value={view.show ?? ""}
        onChange={event => setView({ ...firstView, show: KINDS.find(kind => kind === event.currentTarget.value) })}>
        <option value="">All</option>
        {KINDS.map(kind => <option key={kind} value={kind}>{KIND_NAMES[kind]}</option>)}
      </select></label>
      <output aria-label="Rows shown">{rangeText(page)}</output>
      <button type="button" disabled={page.offset === 0} onClick={() => setView(turn(view, false))}>Previous</button>
      <button type="button" disabled={page.offset + page.rows.length >= page.total}
        onClick={() => setView(turn(view, true))}>Next</button>
    </div>
    <div className="ratio-grid">
      <table aria-label={"Outcomes of " + page.pack.name}>
        <thead><tr>{columns.map(({ key: column, title }) => <th scope="col" key={column}>{title}</th>)}</tr></thead>
        <tbody>{page.rows.map(item => <tr key={item.position} data-kind={item.kind} aria-selected={item === row}
          tabIndex={0} onClick={() => choose(item.position)} onKeyDown={event => {
            if (event.key !== "Enter" && event.key !== " ") return;
            event.preventDefault();
            choose(item.position);
          }}>{columns.map(({ key: column, index }) => <td key={column} data-column={column}>{item.cells[index]}</td>)}</tr>)}</tbody>
      </table>
    </div>
    <small>Worst first. 6 significant digits. Choose a row for its inputs as solved or entered.</small>
    {row && <section className="ratio-detail" aria-label="Inputs of the chosen row">
      <dl className="readings">
        {row.readings.map(reading => <div key={reading.input_id}>
          <dt>{reading.input_id}</dt><dd>{reading.read.value} {reading.read.unit}</dd><dd>{reading.row_id}</dd>
        </div>)}
        {row.entered?.map(({ input_id, read }) => <div key={input_id}><dt>{input_id}</dt><dd>{read.value} {read.unit}</dd></div>)}
      </dl>
      {current && onSelect && recordsOf(page, row).map(record => <button type="button" key={record.id}
        onClick={() => onSelect(record)}>Show {record.id} in model</button>)}
    </section>}
    {session.offered.has("save_rule_outcomes") && <div className="ratio-save" aria-busy={!!saved.busy}>
      {saved.failure && <p role="alert">{saved.failure}</p>}
      {saved.message && <output aria-label="CSV save">{saved.message}</output>}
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
  if (!completed.length) return <p>Run Solve first. A rule is evaluated on a solve.</p>;
  return <div className="stress-ratio">
    <label className="ratio-picker">Solve
      <select aria-label="Solve to evaluate" value={selected ?? ""} onChange={event => choose(event.currentTarget.value)}>
        {!active && <option value="" disabled>Preview unavailable · Choose another solve</option>}
        {completed.map(run => <option key={run.id} value={run.id}>Revision {run.revision} · {run.previewName || run.id}</option>)}
      </select>
    </label>
    {active && <Outcomes key={active.id} session={session} snapshot={snapshot} run={active} onSelect={onSelect} />}
  </div>;
}

export default {
  ...registration, content: StressRatioTablePanel,
  solveAction: session => session.offered.has("evaluate_rules") ? "Evaluate rules" : undefined,
} satisfies Panel;
