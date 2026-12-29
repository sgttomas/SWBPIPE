import {createContext, useContext, useId, useLayoutEffect, useRef, useState, type ReactNode} from "react";
import {fieldLabel, label as describe, shown, sourceText, type TableRow} from "@swbpipe/tables";
import type {Session} from "../../session.js";
import {checkPreview, commit, needsPreview} from "../geometry-tools/previewGuard.js";
import type {Preview} from "../geometry-tools/previewPredicate.js";
import type {Change, EntryProps} from "./types.js";
import {ExpansionDetails} from "./ExpansionDetails.js";
import {encode, numeric} from "./encoding.js";

export {numeric};
export const CommitContext = createContext<{session:Session; revision:number; selected?:EntryProps["selected"]; refused?: (reason:string) => void} | null>(null);

export function text(data: FormData, name: string) {
  const raw = data.get(name);
  if (typeof raw !== "string" || !raw.trim()) throw Error("Enter " + describe(name) + ".");
  return raw;
}

export function quantity(data: FormData, name: string) {
  return {value:numeric(text(data,name)), unit:text(data,name+"Unit")};
}

export function Input({name, label = describe(name), required, options, units, draft, onChoice}: {
  name: string; label?: string; required?: boolean;
  options?: readonly string[]; units?: readonly string[];
  draft?: string; onChoice?: (name:string, value:string) => void;
}) {
  function select(key: string, title: string, choices: readonly string[]) {
    return <select name={key} aria-label={title} required={required} defaultValue={draft ?? ""}
      onChange={event=>onChoice?.(key,event.currentTarget.value)}>
      <option value="">Choose…</option>
      {choices.map(item => <option key={item} value={item}>{item}</option>)}
    </select>;
  }
  return <div className="entry-field">
    <label>{label}
      {options ? select(name,label,options) :
        <input name={name} aria-label={label} required={required} autoComplete="off"/>}
    </label>
    {units && <label>Unit{select(name+"Unit",label+" unit",units)}</label>}
  </div>;
}

export function Current({row, fields, prefix=""}: {row?: TableRow; fields?: readonly string[]; prefix?:string}) {
  const id = useId();
  if (!row) return null;
  return <dl className="entry-values">
    {(fields ?? Object.keys(row.fields)).map(field => {
      const cell = row.fields[field];
      const entered = cell?.entered;
      return <div key={field}>
        <dt id={id+field}>{prefix}{row.id} · {fieldLabel(row.kind,field)}</dt>
        <dd>
          <output aria-labelledby={id+field}>{entered ? shown(entered.value) : "Not entered"}</output>
          {entered && <small>
            <span className="entry-caption" id={id+field+"-source"}>{prefix}{row.id} · {fieldLabel(row.kind,field)} source</span>
            <output aria-labelledby={id+field+"-source"}>{entered.source.pending && <strong>Pending · </strong>}{sourceText(entered.source)}</output>
          </small>}
          {cell?.offered !== undefined && <small>Offered · {shown(cell.offered)}</small>}
        </dd>
      </div>;
    })}
  </dl>;
}

function previewBehaviour(row?: TableRow) {
  const {entered,offered} = row?.fields.behaviour ?? {};
  const offer = offered === undefined ? undefined : describe(shown(offered));
  if (!entered) return {answer:row ? "Not entered" : "—",offer};
  const {pending,origin,author,confirmation} = entered.source;
  const credit = origin.kind === "proposed" ?
    (author === "assistant" ? "assistant applied proposal" : "from proposal") : describe(origin.kind);
  const confirmed = confirmation ? ", confirmed by " + confirmation.by : "";
  return {answer:(pending ? "Pending · " : "") + describe(shown(entered.value)) + " (" + credit + confirmed + ")",offer};
}

export function PreviewDetails({preview}: {preview: Preview}) {
  const id = useId();
  return <section className="entry-preview" aria-label="Geometry preview">
    <h3><span id={id}>Preview revision</span>{" "}
      <output aria-labelledby={id}>{preview.basisRevision}</output></h3>
    {preview.changes.map((change,index) => <div key={index}>
      <strong>{describe(change.operation)} · {change.target}</strong>
      {change.expansion && <ExpansionDetails edit={change.expansion}/>}
      {change.records.map(({before,after},position) => {
        const old = before?.record, next = after?.record;
        const kind = (next ?? old)?.kind ?? "";
        const fields = [...new Set([...Object.keys(old?.fields ?? {}),...Object.keys(next?.fields ?? {})])]
          .filter(key => JSON.stringify(old?.fields[key]) !== JSON.stringify(next?.fields[key]));
        return <div key={position}>
          <b>{!next ? "Remove" : !old ? "Create" : "Change"} · {next?.id ?? old?.id}</b>
          {fields.map(key => {
            if (kind === "support_choice" && key === "behaviour") {
              const from = previewBehaviour(old), to = previewBehaviour(next);
              return <div key={key}>
                <div>Behaviour · {from.answer} → {to.answer}</div>
                {(from.offer || to.offer) && <div>
                  Default offered · {from.offer ?? "—"}{from.offer !== to.offer && " → " + (to.offer ?? "—")}
                </div>}
              </div>;
            }
            const prior = old?.fields[key]?.entered, value = next?.fields[key]?.entered;
            return <div key={key}>{fieldLabel(kind,key)} · {prior ? shown(prior.value) : "—"} → {value ? shown(value.value) : "—"}</div>;
          })}
        </div>;
      })}
    </div>)}
  </section>;
}

type Changes = Change | readonly Change[];
export function Commit({label,build,children}: {
  label: string; build: (data: FormData) => Changes | Promise<Changes>; children?: ReactNode;
}) {
  const context = useContext(CommitContext);
  const refusal = useId();
  const [failure,setFailure] = useState("");
  const [preview,setPreview] = useState<Preview>();
  const [busy,setBusy] = useState(false);
  const pending = useRef(false);
  const generation = useRef(0);
  function invalidate() {
    ++generation.current;
    setPreview(undefined);
    setFailure("");
  }
  useLayoutEffect(invalidate,[context?.session,context?.revision,context?.selected?.kind,context?.selected?.id]);
  async function submit(form: HTMLFormElement) {
    if (!context || pending.current) return;
    const {session,revision} = context;
    let applying = false;
    const attempt = generation.current;
    const valid = () => form.isConnected && attempt === generation.current &&
      session.snapshot().view?.revision === revision;
    pending.current = true;
    setBusy(true);
    setFailure("");
    try {
      const input = await build(new window.FormData(form));
      if (!valid()) return;
      const changes: readonly Change[] = Array.isArray(input) ? input : [input];
      for (const change of changes) {
        if (!session.offered.has(change.operation)) throw Error("Unavailable command " + change.operation);
      }
      const args = encode({changes:changes.map(({operation,arguments:values},index) =>
        ({id:"entry-"+index,operation,arguments:values}))});
      if (needsPreview(session,changes) && !preview) {
        const result = await checkPreview(session,revision,args);
        if (valid()) setPreview(result);
        return;
      }
      applying = true;
      await commit(session,revision,args,preview);
      invalidate();
    } catch (error) {
      invalidate();
      if (applying && context.refused) context.refused(String(error));
      else setFailure(String(error));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  return <form className="entry-edit" aria-busy={busy} onChange={invalidate} onClickCapture={event => {
    if ((preview || failure) && (event.target as Element).closest('button[type="button"]')) invalidate();
  }} onSubmit={event => {
    event.preventDefault();
    void submit(event.currentTarget);
  }}>
    <fieldset disabled={busy}>
      {children}
      {preview && <PreviewDetails preview={preview}/>}
      {failure && <div><span id={refusal}>Change refused</span>
        <p role="alert" aria-labelledby={refusal}>{failure}</p>
      </div>}
      <button type="submit" className="primary" disabled={!context}>
        {preview ? "Commit " + label : label}
      </button>
    </fieldset>
  </form>;
}
