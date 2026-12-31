import {referenceShape} from "@swbpipe/app";
import {RecordOptions, identityLabel, listIdentityLabel, recordLabel} from "./recordOptions.js";
import {createContext, useContext, useId, useRef, useState, type ReactNode} from "react";
import {fieldLabel, label as describe, shown, sourceText, type TableRow} from "@swbpipe/tables";
import type {Session} from "../../session.js";
import {checkPreview, commit, needsPreview} from "../geometry-tools/previewGuard.js";
import type {Preview} from "../geometry-tools/previewPredicate.js";
import type {Change} from "./types.js";
import {encode, numeric} from "./encoding.js";

export {numeric};
export const CommitContext = createContext<{session:Session; revision:number; refused?: (reason:string) => void} | null>(null);

export function text(data: FormData, name: string) {
  const raw = data.get(name);
  if (typeof raw !== "string" || !raw.trim()) throw Error("Enter " + describe(name) + ".");
  return raw;
}

export function quantity(data: FormData, name: string) {
  return {value:numeric(text(data,name)), unit:text(data,name+"Unit")};
}

export function Input({name, label = describe(name), required, options, units, draft, onChoice, recordIds}: {
  name: string; label?: string; required?: boolean;
  recordIds?: boolean; options?: readonly string[]; units?: readonly string[];
  draft?: string; onChoice?: (name:string, value:string) => void;
}) {
  function select(key: string, title: string, choices: readonly string[]) {
    return <select name={key} aria-label={title} required={required} defaultValue={draft ?? ""}
      onChange={event=>onChoice?.(key,event.currentTarget.value)}>
      {recordIds && key === name ? <RecordOptions ids={choices}/> : <>
        <option value="">Choose…</option>
        {choices.map(item => <option key={item} value={item}>{item}</option>)}
      </>}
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

export function Current({row, fields, prefix="", recordPrompt, referencePrompt, listSentinel}: {
  row?: TableRow; fields?: readonly string[]; prefix?:string; recordPrompt?: string;
  referencePrompt?: string; listSentinel?: string;
}) {
  const id = useId();
  if (!row) return null;
  const title = recordPrompt ? recordLabel(row.id,recordPrompt) : row.id;
  return <dl className="entry-values">
    {(fields ?? Object.keys(row.fields)).map(field => {
      const cell = row.fields[field];
      const entered = cell?.entered;
      const value = entered?.value;
      const display = (data: Parameters<typeof shown>[0], side: "entered" | "offered") => {
        const shape = referenceShape(row.kind, field, side);
        if (shape === "scalar" && typeof data === "string") {
          return referencePrompt ? recordLabel(data, referencePrompt) : identityLabel(data);
        }
        if (shape === "list" && Array.isArray(data)) {
          return shown(data.map(item => listIdentityLabel(item, listSentinel ?? referencePrompt)));
        }
        return shown(data);
      };
      return <div key={field}>
        <dt id={id+field}>{prefix}{title} · {fieldLabel(row.kind,field)}</dt>
        <dd>
          <output aria-labelledby={id+field}>{value === undefined ? "Not entered" : display(value,"entered")}</output>
          {entered && <small>
            <span className="entry-caption" id={id+field+"-source"}>{prefix}{title} · {fieldLabel(row.kind,field)} source</span>
            <output aria-labelledby={id+field+"-source"}>{entered.source.pending && <strong>Pending · </strong>}{sourceText(entered.source)}</output>
          </small>}
          {cell?.offered !== undefined && <small>Offered · {display(cell.offered,"offered")}</small>}
        </dd>
      </div>;
    })}
  </dl>;
}

function previewValue(key: string, value: Parameters<typeof shown>[0] | undefined) {
  if (value === undefined) return "—";
  if (typeof value === "string" && ["from_node","to_node","line","section","material"].includes(key)) {
    return recordLabel(value,"—");
  }
  if (key === "elements" && Array.isArray(value)) {
    return shown(value.map(id => listIdentityLabel(id)));
  }
  return shown(value);
}

export function PreviewDetails({preview}: {preview: Preview}) {
  const id = useId();
  return <section className="entry-preview" aria-label="Geometry preview">
    <h3><span id={id}>Preview revision</span>{" "}
      <output aria-labelledby={id}>{preview.basisRevision}</output></h3>
    {preview.changes.map((change,index) => <div key={index}>
      <strong>{describe(change.operation)} · {identityLabel(change.target)}</strong>
      {change.records.map(({before,after},position) => {
        const old = before?.record, next = after?.record;
        const kind = (next ?? old)?.kind ?? "";
        const fields = [...new Set([...Object.keys(old?.fields ?? {}),...Object.keys(next?.fields ?? {})])]
          .filter(key => JSON.stringify(old?.fields[key]) !== JSON.stringify(next?.fields[key]));
        return <div key={position}>
          <b>{!next ? "Remove" : !old ? "Create" : "Change"} · {identityLabel(next?.id ?? old?.id ?? "")}</b>
          {fields.map(key => {
            const prior = old?.fields[key]?.entered, value = next?.fields[key]?.entered;
            return <div key={key}>{fieldLabel(kind,key)} · {previewValue(key,prior?.value)} → {previewValue(key,value?.value)}</div>;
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
      if (needsPreview(changes) && !preview) {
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
    if (preview && (event.target as Element).closest('button[type="button"]')) invalidate();
  }} onSubmit={event => {
    event.preventDefault();
    void submit(event.currentTarget);
  }}>
    <fieldset disabled={busy}>
      {children}
      {preview && <PreviewDetails preview={preview}/>}
      {failure && <p role="alert">{failure}</p>}
      <button type="submit" className="primary" disabled={!context}>
        {preview ? "Commit " + label : label}
      </button>
    </fieldset>
  </form>;
}
