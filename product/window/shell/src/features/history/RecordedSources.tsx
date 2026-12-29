import { CheckSource } from "./CheckSource.js";
import { useEffect, useMemo, useState } from "react";
import type { Session } from "../../session.js";
import type { Run } from "./useModelStateHistory.js";
import { pageSize, readSources, sourceLabel, type Page, type Request, type RuleRun, type Source } from "./sourcePage.js";

type Props = {session:Session; revision:number; state:string; run?:Run; number?:number};

function Version({version, digest}: {version:string; digest:string}) {
  return <>
    <span>{version === "" ? "Unlabelled · older records may have omitted or blank versions" : "Version " + sourceLabel(version)}</span>
    <code className="history-id">SHA-256 {digest}</code>
  </>;
}

function Origin({source,record}: {source:Source; record?:string}) {
  return <div className="history-origin">
    <strong>{record ? "Record · " + sourceLabel(record) : sourceLabel(source.name)}</strong>
    <span>{source.source === "saved" ? "Saved file · " + sourceLabel(source.file) :
      source.opened_from ? "Unsaved draft" : "Never-saved draft"}</span>
    <Version version={source.version} digest={source.content_sha256}/>
    {source.source === "draft" && source.opened_from && <>
      <span>Opened from {sourceLabel(source.opened_from[0])}</span>
      <code className="history-id">Original file SHA-256 {source.opened_from[1]}</code>
    </>}
  </div>;
}

function amount(q:{value:number; unit:string}) {
  return (Object.is(q.value,-0) ? "−0" : String(q.value)) + (q.unit ? " " + sourceLabel(q.unit) : "");
}

function Rows({page, offset, select, request}: {request:Request; page:Page; offset:number; select:(row:RuleRun) => void}) {
  if (page.kind === "library") return <ol className="model-history-runs" aria-label="Library sources">
    {page.rows.map(({record, record_kind, field, origin},i) => <li key={i}>
      <strong>{record_kind} · {record} · {field ?? "Whole record"}</strong>
      <div className="history-origin">
        <span>{sourceLabel(origin.file)} · Record {sourceLabel(origin.record)}</span>
        <Version version={origin.version} digest={origin.content_sha256}/>
      </div>
      <CheckSource request={request} page={page} index={i}/>
    </li>)}
  </ol>;
  if (page.kind === "runs") return <ol className="model-history-runs" aria-label="Recorded rule runs">
    {page.rows.map((item,i) => <li key={item.run}>
      <small>{item.recorded} · {item.count} {item.count === 1 ? "evaluation" : "evaluations"}</small>
      <Origin source={item.source}/>
      <CheckSource request={request} page={page} index={i}/>
      <code className="history-id">Run {item.run}</code>
      {item.count > 0 && <button type="button" onClick={() => select(item)}>Inspect run {offset+i+1}</button>}
    </li>)}
  </ol>;
  return <ol className="model-history-runs" aria-label="Recorded evaluations">
    {page.rows.map(row => <li key={row.ordinal}>
      <strong>Evaluation {row.ordinal+1} · Rule {sourceLabel(row.rule)}</strong>
      <span>{row.case === null ? "No case recorded" : (row.basis === "load_case" ? "Case · " : "Combination · ") + sourceLabel(row.case)}</span>
      <span>{row.outcome === "no_outcome" ? "No outcome" : row.outcome === "within" ? "Within" : "Exceeding"}
        {row.value && " · Value " + amount(row.value)}{row.limit && " · Limit " + amount(row.limit)}</span>
      {row.inputs.map(({input_id,value,source,origin},i) => <div key={input_id} className="history-origin">
        <strong>Library input · {sourceLabel(input_id)}</strong>
        <span>Recorded value · {amount(value)}</span>
        <Origin source={source} record={origin?.record}/>
        {origin ? <>
          <span>Field · {origin.field}</span>
          <span>Source note · {sourceLabel(origin.note)}</span>
          {origin.dof && <span>Supplied spring axis · {origin.dof}</span>}
        </> : <span>Exact field unknown. This run did not record it.</span>}
        <CheckSource request={request} page={page} index={row.ordinal-offset} input={i}/>
      </div>)}
    </li>)}
  </ol>;
}

const tooLarge = "The recorded sources exceed the page size. Request fewer rows.";
type Position = {offset:number; limit:number; larger?:Position};
const start:Position = {offset:0,limit:pageSize};

// Why: Previous needs the former page size at each point where the limit halved.
function previous(position:Position):Position {
  while (position.larger && position.larger.offset === position.offset) position = position.larger;
  return {...position,offset:position.offset-position.limit};
}

function SourceList({session, revision, state, run}: Props) {
  const [first, setFirst] = useState(start);
  const [selected, select] = useState<RuleRun>();
  const [evaluation, setEvaluation] = useState(start);
  const [attempt, retry] = useState(0);
  const position = selected ? evaluation : first;
  const {offset,limit} = position;
  const change = selected ? setEvaluation : setFirst;
  const request = useMemo(() => ({session,revision,state,solve:run,selected,offset,limit,attempt}),
    [session,revision,state,run,selected,offset,limit,attempt]);
  const [reply, setReply] = useState<{request:Request; page?:Page; oversized?:boolean}>();
  useEffect(() => {
    let obsolete = false;
    readSources(request).then(page => { if (!obsolete) setReply({request,page}); }, error => {
      if (obsolete) return;
      const oversized = (error instanceof Error ? error.message : error) === tooLarge;
      if (oversized && limit > 1) change({offset,limit:limit/2,larger:position});
      else setReply({request,oversized});
    });
    return () => { obsolete = true; };
  }, [request,position,change,offset,limit]);
  const active = reply?.request === request ? reply : undefined;
  const page = active?.page;
  const noun = selected ? "evaluations" : run ? "runs" : "library sources";
  const back = offset > 0 && <button type="button" onClick={() => change(previous(position))}>Previous {noun}</button>;
  return <section className="history-sources">
    <small>Recorded in this project. External file availability is unknown.</small>
    {selected && <>
      <button type="button" onClick={() => select(undefined)}>Back to rule runs</button>
      <Origin source={selected.source}/>
      <code className="history-id">Run {selected.run}</code>
    </>}
    {!active ? <p aria-busy="true">Reading {noun}…</p> : !page ? <>
      <p role="alert" className="issue">{active.oversized
        ? "Recorded row " + (offset+1) + " is too large to display on its own."
        : "Cannot verify the recorded " + noun + " for this selection."}</p>
      {back}
      <button type="button" onClick={() => retry(n => n+1)}>Retry sources</button>
    </> : !page.rows.length ? <p>No {noun} recorded.</p> : <>
      <Rows request={request} page={page} offset={offset} select={row => {setEvaluation(start); select(row);}}/>
      {(offset > 0 || page.more) && <div className="history-source-pages">
        {back}
        <small>{offset+1}–{offset+page.rows.length}{selected && " of " + selected.count}</small>
        {page.more && <button type="button" onClick={() => change({...position,offset:offset+limit})}>Next {noun}</button>}
      </div>}
    </>}
  </section>;
}

export function RecordedSources(props:Props) {
  const [open, show] = useState(false);
  if (!props.session.offered.has("read_project_sources")) return null;
  const title = props.run ? "rule runs" : "library sources for state " + props.number;
  return <>
    <button type="button" aria-expanded={open} onClick={() => show(!open)}>{open ? "Hide " : "Show "}{title}</button>
    {open && <SourceList key={JSON.stringify([props.session.windowKey,props.revision,props.state,
      props.run?.solve,props.run?.revision])} {...props}/>}
  </>;
}
