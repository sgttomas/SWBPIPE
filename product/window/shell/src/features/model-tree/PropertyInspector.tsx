import { useId, useState } from "react";
import {
  FieldInput, fieldEdit, fieldLabel, label, routes, rowName, shown, sourceText, type Route, type Source, type TableRow,
} from "@swbpipe/tables";
import type { Session } from "../../session.js";
import type { SendEdit } from "./inspectorActions.js";
import { clearField, removal } from "./removalIntents.js";
import { families } from "./supportFamilyDraft.js";

type Props = {
  row: TableRow;
  offered: Session["offered"];
  send: SendEdit;
  busy: boolean;
  show?: () => void;
};

function fileText(bytes: readonly number[]) {
  try {
    return new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(Uint8Array.from(bytes));
  } catch {
    return "Bytes (hex) · " + bytes.map(value => value.toString(16).padStart(2,"0")).join(" ");
  }
}

function AttributeValue({item}: {item: NonNullable<TableRow["kept"]>[number]}) {
  const text = fileText(item.bytes);
  // Why: A textarea normalises carriage returns. Keep the exact file text available for copying.
  if (text.includes("\r")) return <pre role="textbox" aria-readonly="true" aria-label={item.key}
    tabIndex={0} data-attribute-id={item.id}>{text}</pre>;
  return <textarea readOnly aria-readonly="true" aria-label={item.key} data-attribute-id={item.id}
    rows={Math.min(5, text.split("\n").length)} value={text}/>;
}

function Attributes({row}: Pick<Props,"row">) {
  if (!row.kept?.length) return null;
  return <div className="record-attributes">
    <strong>File attributes · Read only</strong>
    {row.kept.map(item => <div key={item.id}>
      <span>{item.key}</span>
      <AttributeValue item={item}/>
      <small>{item.file} · {item.source_record}</small>
    </div>)}
  </div>;
}

function Credit({title,source}: {title:string; source:Source}) {
  const id = useId();
  const {note,...credit} = source;
  return <>
    <small><span id={id}>{title} origin</span> · <span aria-labelledby={id}>{sourceText(credit)}</span></small>
    {note !== undefined && <small className="record-note">
      <span id={id+"-note"}>{title} source note</span> · <span aria-labelledby={id+"-note"}>{note}</span>
    </small>}
    {source.author === "assistant" && <small className={source.pending ? "record-pending" : undefined}>
      <span id={id+"-review"}>{title} review</span>{" "}
      <span aria-labelledby={id+"-review"}>{source.pending ? "Pending" :
        source.confirmation ? "Confirmed by " + source.confirmation.by : "No pending review"}</span>
    </small>}
  </>;
}

// Why: Opening an editor reflows the inspector. WebKit can focus the new field outside its scroll area.
function revealEditor(form: HTMLFormElement | null) {
  form?.querySelector("input, select, textarea")?.scrollIntoView?.({block:"center",inline:"nearest"});
}

function SourceForm({row,field,command,remove,busy,send,cancel}: Pick<Props,"row"|"send"|"busy"> & {
  field:string; command:string; remove?:string; cancel:()=>void;
}) {
  const [failure,setFailure] = useState<string>();
  const current = row.fields[field].entered!.source.note;
  async function commit(operation:string,note?:string) {
    try {
      await send(operation,JSON.stringify({target:row.id,field,note}));
      cancel();
    } catch (reason) { setFailure(String(reason)); }
  }
  return <form ref={revealEditor} className="record-edit" onSubmit={event => {
    event.preventDefault();
    const text = String(new window.FormData(event.currentTarget).get("note"));
    if (!text.trim()) return setFailure("Enter a source note.");
    void commit(command,text);
  }} onKeyDown={event => {
    if (event.key === "Escape" && !busy && !event.nativeEvent.isComposing) {
      event.stopPropagation();
      cancel();
    }
  }}>
    <fieldset disabled={busy}>
      <label>Source note for {fieldLabel(row.kind,field)}
        <textarea autoFocus rows={3} name="note" defaultValue={current}/>
      </label>
      <div className="record-tools">
        <button type="submit" className="primary">Save note</button>
        <button type="button" onClick={cancel}>Cancel</button>
        {current !== undefined && remove &&
          <button type="button" onClick={() => void commit(remove)}>Remove note</button>}
      </div>
      {failure && <div role="alert">{failure}</div>}
    </fieldset>
  </form>;
}

function FieldForm({row,field,route,busy,send,cancel}: Pick<Props,"row"|"send"|"busy"> & {
  field: string; route: Route; cancel: () => void;
}) {
  const [failure,setFailure] = useState<string>();
  const id = useId();
  const [refused,setRefused] = useState(false);
  async function commit(build: () => string) {
    let sent = false;
    setFailure(undefined);
    try {
      const args = build();
      sent = true;
      await send(route.command,args);
      cancel();
    } catch (reason) {
      setRefused(sent);
      setFailure(String(reason));
    }
  }
  return <form ref={revealEditor} className="record-edit" onSubmit={event => {
    event.preventDefault();
    const data = new window.FormData(event.currentTarget);
    void commit(() => fieldEdit(row,field,route,String(data.get("value")),String(data.get("unit") ?? "")));
  }} onKeyDown={event => {
    if (event.key === "Escape" && !busy && !event.nativeEvent.isComposing) {
      event.stopPropagation();
      cancel();
    }
  }}>
    <fieldset disabled={busy}>
      <legend>Change {fieldLabel(row.kind,field)}</legend>
      <FieldInput row={row} field={field} options={field === "family" ? families : undefined}/>
      <div className="record-tools">
        <button type="submit" className="primary">Apply</button>
        <button type="button" onClick={cancel}>Cancel</button>
        {route.action === "modify" && row.fields[field]?.entered &&
          <button type="button" onClick={() => void commit(() => clearField(row,field,route))}>Clear</button>}
      </div>
      {failure && <div role="alert">
        {refused && <>
          <span id={id}>Property edit</span>{" "}<output aria-labelledby={id}>Refused</output>
          <div><span id={id+"-stored"}>Stored {fieldLabel(row.kind,field)}</span>{" "}
            <output aria-labelledby={id+"-stored"}>{row.fields[field]?.entered ?
              shown(row.fields[field].entered.value) : "Not entered"}</output></div>
        </>}
        {failure}
      </div>}
    </fieldset>
  </form>;
}

export function PropertyInspector({row,offered,send,busy,show}: Props) {
  const [editing,setEditing] = useState<{field:string; mode:"value" | "note"}>();
  const [problem,setProblem] = useState<string>();
  const {fields,confirm,note,removeNote,offer} = routes(offered,row.kind);
  const deletion = removal(row,offered);
  const keys = [...new Set([...Object.keys(row.fields), ...fields.keys()])];
  const name = rowName(row);
  function apply(command:string,args:object) {
    setProblem(undefined);
    void send(command,JSON.stringify(args)).catch(reason => setProblem(String(reason)));
  }

  function property(field: string) {
    const cell = row.fields[field];
    const entered = cell?.entered;
    const route = fields.get(field);
    const title = fieldLabel(row.kind,field);
    const value = entered ? shown(entered.value) : "Not entered";
    const content = <><span>{title}</span><span className="record-value">{value}</span></>;
    const mode = editing?.field === field ? editing.mode : undefined;
    const noteAction = entered?.source.note === undefined ? "Add source note" : "Edit source note";
    const target = {target:row.id,field};
    return <div className="record-field" key={field} data-field={field}>
      {route && !mode ? <button className="record-pair" type="button" aria-label={"Edit " + title}
          onClick={() => setEditing({field,mode:"value"})} disabled={busy}>{content}</button>
        : <div className="record-pair">{content}</div>}
      {entered && <Credit title={title} source={entered.source}/>}
      {cell?.offered !== undefined && <small>Offered · {shown(cell.offered)}</small>}
      {mode === "value" && route &&
        <FieldForm row={row} field={field} route={route} busy={busy} send={send} cancel={() => setEditing(undefined)}/>}
      {mode === "note" && note &&
        <SourceForm row={row} field={field} command={note} remove={removeNote} busy={busy}
          send={send} cancel={() => setEditing(undefined)}/>}
      {!editing && <div className="record-tools">
        {cell?.offered !== undefined && offer && <button type="button" aria-label={"Use offered " + title}
          disabled={busy} onClick={() => apply(offer,target)}>Use offered value</button>}
        {entered && note && <button type="button" aria-label={noteAction+" for "+title}
          disabled={busy} onClick={() => setEditing({field,mode:"note"})}>{noteAction}</button>}
        {entered?.source.pending && confirm && <button type="button" aria-label={"Confirm " + title} disabled={busy}
          onClick={() => apply(confirm,target)}>
          Confirm
        </button>}
      </div>}
    </div>;
  }

  return <div className="record-inspector" aria-label="Record details" role="region">
    <div className="record-overview">
      <strong>{label(row.kind)} · {name}</strong>
      {name !== row.id && <span>{row.id}</span>}
      <small>{sourceText(row.source)}</small>
      {row.source.pending && <span className="record-pending">Pending · Assistant record</span>}
      {show && <button type="button" onClick={show}>Show in model</button>}
    </div>
    {problem && <div role="alert">{problem}</div>}
    <Attributes row={row}/>
    {keys.map(property)}
    {deletion && !editing && <button type="button" disabled={busy}
      onClick={() => apply(deletion.command,deletion.args)}>Delete {label(row.kind).toLowerCase()} {row.id}</button>}
  </div>;
}
