import {useId, useMemo, type KeyboardEvent} from "react";
import {axes,kinds,supportIdFor} from "./runSheetModel.js";
import {columns,offers} from "./runSheetLedger.js";
import {componentFields,needsSectionChoice,nodeChoices,supportFields,supportKinds,type Field} from "./runSheetComponents.js";
import {carryCell, pendingValues} from "./runSheetView.js";
import type {Store} from "./runSheetStore.js";

const captions = new Map([["family",supportKinds],["kind",kinds],
  ["place",new Map([["whole_bend","Whole bend including both ends"]])]]);
type CellProps = {label:string; name:string; content:string; options?:string[]; mark?:string;
  hint?:string; change:(text:string)=>void; locked?:boolean};

export function EditorCell({label,name,content,options,mark,hint,change,locked}:CellProps) {
  const id=useId();
  const status=useId();
  return <div className="layout-field">
    <label htmlFor={id}>{label}</label>
    {options ?
      <select id={id} name={name} value={content} disabled={locked} onChange={event=>change(event.target.value)}>
        <option value="">Choose…</option>
        {options.map(key=><option key={key} value={key}>{captions.get(name)?.get(key) || key}</option>)}
      </select> :
      <input type="text" name={name} id={id} value={content} placeholder={hint} onChange={event=>change(event.target.value)}/>}
    {mark!==undefined && <div className="layout-mark">
      <span id={status}>{label} source</span>
      <output aria-labelledby={status}>{mark}</output>
    </div>}
  </div>;
}

function advance(event:KeyboardEvent<HTMLFormElement>) {
  if (event.key!=="Enter" || event.nativeEvent.isComposing || event.altKey) return;
  const form=event.currentTarget;
  if (event.metaKey || event.ctrlKey) {
    event.preventDefault();
    form.requestSubmit();
    return;
  }
  const target=event.target as HTMLElement;
  if (!target.matches("input,select")) return;
  event.preventDefault();
  const fields=[...form.querySelectorAll<HTMLElement>("input:enabled,select:enabled")];
  fields.push(form.querySelector<HTMLButtonElement>("button[type=submit]")!);
  fields[fields.indexOf(target)+(event.shiftKey ? -1 : 1)]?.focus();
}

const lengths=["m","mm","in","ft"];
export function RowEditor({store}: {store:Store}) {
  const draft=store.draft!;
  // Why: A superseded draft must still show the choices and carries the person saw when typing.
  const {rows,input,proposed,placement,offset}=draft;
  const pending=useMemo(()=>offset ? pendingValues(rows.filter(row =>
    row.kind === "node" && (offset.moving.has(row.id) || row.id === offset.start))) : undefined,[offset,rows]);
  function offsetMark(axis:typeof axes[number]) {
    const sources=pending ? [...pending.values()].flatMap(fields=>fields.get(axis) ?? []) : [];
    const review=sources.length ? " · Pending · "+sources.join(" / ") : "";
    return "Current "+offset!.current[axis]+" m"+review;
  }
  const disabled=store.busy || store.stale;
  const data={...proposed,...input};
  const nodes=nodeChoices(rows);
  const refs=offers(rows,data.from);
  const change=(key:string,text:string)=>{
    const values={...input,[key]:text};
    if (key==="family") delete values.hanger_type;
    if (key==="node") {
      store.setDraft({...draft,input:values,proposed:{...proposed,id:text ? supportIdFor(text) : ""}});
    } else store.setDraft({...draft,input:values});
  };
  function field(name:string,label:string,options?:string[],hint?:string,locked=false) {
    const marked=Object.hasOwn(input,name) ? "Entered" : "Offered";
    const mark=proposed[name] ? marked : undefined;
    return <EditorCell key={name} name={name} label={label} options={options} hint={hint} locked={locked}
      content={data[name] || ""} mark={mark} change={text=>change(name,text)}/>;
  }
  const spec=(item:Field)=>field(item.key,item.label,item.choices,item.quantity ? "Value and unit" : undefined);
  const axisFields=(prefix:string,name:string)=>axes.map(axis=>field(prefix+axis,name+" "+axis.toUpperCase()));
  const choice=needsSectionChoice(data.kind);
  const locked=Boolean(data.dunit) && axes.some(axis=>Boolean(data["d"+axis]));
  if (offset) return <form className="layout-editor" autoComplete="off"
    onKeyDown={advance} onSubmit={event=>{event.preventDefault();void store.commit();}}>
    <div className="layout-edit-actions">
      <strong>Offset of {offset.id}</strong>
      <span>Measure from {offset.start}. Leave a component blank to keep it.
        This moves {offset.end} and all branches beyond it.</span>
      <label>Nodes to move <output>{offset.moving.size}</output></label>
      <button type="button" disabled={store.busy} onClick={store.cancel}>Cancel</button>
      <button type="submit" className="primary" disabled={disabled}>Apply offset</button>
    </div>
    <fieldset disabled={disabled}>
      {field("dunit","Offset unit",lengths,undefined,locked)}
      {axes.map(axis=><EditorCell key={axis} name={"d"+axis} label={"Offset "+axis.toUpperCase()}
        mark={offsetMark(axis)} content={input["d"+axis] || ""}
        change={text=>change("d"+axis,text)}/>)}
    </fieldset>
  </form>;
  return <form className="layout-editor" autoComplete="off"
    onKeyDown={advance}
    onSubmit={event=>{event.preventDefault();void store.commit();}}>
    <div className="layout-edit-actions">
      <strong>{placement ? "New support" : "New element"}</strong>
      <span>{placement ? "Restraints accept UX, UY, UZ, RX, RY, RZ or * for all six. Use - for none." :
        "Enter offsets from the chosen node. Give quantities with their unit."}</span>
      <button type="button" disabled={store.busy} onClick={store.cancel}>Cancel</button>
      <button type="submit" className="primary" disabled={disabled}>{placement ? "Place support" : "Enter row"}</button>
    </div>
    <fieldset disabled={disabled}>
      {placement ? <>
        {field("node","Support node",nodes)}
        {field("id","Support ID")}
        {field("family","Support kind",[...supportKinds.keys()])}
        {field("restraints","Restraints",undefined,"UX, UY, …")}
        {field("name","Support label")}
        {supportFields(data.family).map(spec)}
      </> : <>
        {field("from","From node",nodes)}
        {!data.from && <>
          {field("startId","Start node ID")}
          {field("startunit","Start unit",lengths)}
          {axisFields("start","Start")}
        </>}
        {field("dunit","Offset unit",lengths,undefined,locked)}
        {axisFields("d","Offset")}
        {field("kind","Element kind",[...kinds.keys()])}
        {field("orientation","Local Y",undefined,"x, y, z")}
        {field("number","End number")}
        {field("nodeId","End node ID")}
        {field("pipeId","Element ID")}
        {field("name","Element label")}
        {choice && field("use_pipe_section","Pipe section",["Use section","Without section"])}
        {data.kind==="expansion_joint" && field("span","Replaced pipe ID")}
        {componentFields(data.kind).map(spec)}
        {data.kind==="bend" && <>
          {field("inPlane","In-plane SIF",undefined,"Value and unit")}
          {field("outOfPlane","Out-of-plane SIF",undefined,"Value and unit")}
          {field("place","SIF location",["start","end","whole_bend"])}
        </>}
        {columns(rows).map(column=>{
          if (column.key==="section" && choice && data.use_pipe_section!=="Use section") return null;
          const shown=carryCell(input,refs,column);
          return <EditorCell key={column.key} label={column.label} name={column.key}
            options={column.choices} hint={column.quantity ? "Value and unit" : undefined}
            content={shown.text} mark={shown.mark} change={raw=>change(column.key,raw)}/>;
        })}
      </>}
    </fieldset>
  </form>;
}
