import { useEffect, useMemo, useState } from "react";
import type { Session } from "../../session.js";
import type { Run } from "./useModelStateHistory.js";
import { pageSize, readSources, type Page, type Request, type RuleRun, type Source } from "./sourcePage.js";

type Props = {session:Session; revision:number; state:string; run?:Run; number?:number};

function Version({version, digest}: {version:string; digest:string}) {
  return <>
    <span>{version.trim() ? "Version " + version : "Unlabelled · older records may have omitted or blank versions"}</span>
    <code className="history-id">SHA-256 {digest}</code>
  </>;
}

function Origin({source}: {source:Source}) {
  return <div className="history-origin">
    <strong>{source.name}</strong>
    <span>{source.source === "saved" ? "Saved file · " + source.file :
      source.opened_from ? "Unsaved draft" : "Never-saved draft"}</span>
    <Version version={source.version} digest={source.content_sha256}/>
    {source.source === "draft" && source.opened_from && <>
      <span>Opened from {source.opened_from[0]}</span>
      <code className="history-id">Original file SHA-256 {source.opened_from[1]}</code>
    </>}
  </div>;
}

function amount(q:{value:number; unit:string}) {
  return (Object.is(q.value,-0) ? "−0" : String(q.value)) + (q.unit ? " " + q.unit : "");
}

function Rows({page, offset, select}: {page:Page; offset:number; select:(row:RuleRun) => void}) {
  if (page.kind === "library") return <ol className="model-history-runs" aria-label="Library sources">
    {page.rows.map(({record, record_kind, field, origin},i) => <li key={i}>
      <strong>{record_kind} · {record} · {field ?? "Whole record"}</strong>
      <div className="history-origin">
        <span>{origin.file} · Record {origin.record}</span>
        <Version version={origin.version} digest={origin.content_sha256}/>
      </div>
    </li>)}
  </ol>;
  if (page.kind === "runs") return <ol className="model-history-runs" aria-label="Recorded rule runs">
    {page.rows.map((item,i) => <li key={item.run}>
      <small>{item.recorded} · {item.count} {item.count === 1 ? "evaluation" : "evaluations"}</small>
      <Origin source={item.source}/>
      <code className="history-id">Run {item.run}</code>
      {item.count > 0 && <button type="button" onClick={() => select(item)}>Inspect run {offset+i+1}</button>}
    </li>)}
  </ol>;
  return <ol className="model-history-runs" aria-label="Recorded evaluations">
    {page.rows.map(row => <li key={row.ordinal}>
      <strong>Evaluation {row.ordinal+1} · Rule {row.rule}</strong>
      <span>{row.case === null ? "No case recorded" : (row.basis === "load_case" ? "Case · " : "Combination · ") + row.case}</span>
      <span>{row.outcome === "no_outcome" ? "No outcome" : row.outcome === "within" ? "Within" : "Exceeding"}
        {row.value && " · Value " + amount(row.value)}{row.limit && " · Limit " + amount(row.limit)}</span>
      {row.inputs.map((input,i) => <div key={i}>
        <small>Library input · {input.input_id}</small>
        <Origin source={input.source}/>
      </div>)}
    </li>)}
  </ol>;
}

function SourceList({session, revision, state, run}: Props) {
  const [first, setFirst] = useState(0);
  const [selected, select] = useState<RuleRun>();
  const [evaluation, setEvaluation] = useState(0);
  const [attempt, retry] = useState(0);
  const offset = selected ? evaluation : first;
  const change = selected ? setEvaluation : setFirst;
  const request = useMemo(() => ({session,revision,state,solve:run,selected,offset,attempt}),
    [session,revision,state,run,selected,offset,attempt]);
  const [reply, setReply] = useState<{request:Request; page?:Page}>();
  useEffect(() => {
    let obsolete = false;
    readSources(request).then(page => { if (!obsolete) setReply({request,page}); },
      () => { if (!obsolete) setReply({request}); });
    return () => { obsolete = true; };
  }, [request]);
  const active = reply?.request === request ? reply : undefined;
  const page = active?.page;
  const noun = selected ? "evaluations" : run ? "runs" : "library sources";
  return <section className="history-sources">
    <small>Recorded in this project. External file availability is unknown.</small>
    {selected && <>
      <button type="button" onClick={() => select(undefined)}>Back to rule runs</button>
      <Origin source={selected.source}/>
      <code className="history-id">Run {selected.run}</code>
    </>}
    {!active ? <p aria-busy="true">Reading {noun}…</p> : !page ? <>
      <p role="alert" className="issue">Cannot verify the recorded {noun} for this selection.</p>
      <button type="button" onClick={() => retry(n => n+1)}>Retry sources</button>
    </> : !page.rows.length ? <p>No {noun} recorded.</p> : <>
      <Rows page={page} offset={offset} select={row => {setEvaluation(0); select(row);}}/>
      {(offset > 0 || page.more) && <div className="history-source-pages">
        {offset > 0 && <button type="button" onClick={() => change(offset-pageSize)}>Previous {noun}</button>}
        <small>{offset+1}–{offset+page.rows.length}{selected && " of " + selected.count}</small>
        {page.more && <button type="button" onClick={() => change(offset+pageSize)}>Next {noun}</button>}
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
