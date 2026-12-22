import {useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent} from "react";
import {exactInteger} from "../engineering/modelTableAdapter.js";
import {numberingProblem,type Key,type Row,type RunSheetHost,type Sheet} from "./runSheetModel.js";
import {reached} from "./runSheetLedger.js";
import {details,layoutPlace,pendingValues,rowsOf} from "./runSheetView.js";
import {useRunSheetStore,type Store} from "./runSheetStore.js";
import {EditorCell,RowEditor} from "./RowEditor.js";

type Command = Readonly<{kind:"command";id:string;label:string;run:()=>void}>;
type RowMenu = {
  key: Key;
  request: {returnFocus:HTMLElement;anchor:{x:number;y:number}};
  entries: readonly Command[];
};

export type RunSheetProps = Readonly<{
  host: RunSheetHost;
  revision: number;
  selected?: Key;
  onSelect: (target:Key)=>void;
  onFit?: (target:Key)=>void;
  menu?: (request:RowMenu)=>void;
}>;

function Reading({label,text}:{label:string;text:string}) {
  const id=useId();
  return <span className="sheet-reading"><span id={id}>{label}</span><output aria-labelledby={id}>{text}</output></span>;
}

function Numbering({store,close}:{store:Store;close:()=>void}) {
  const [start,setStart]=useState(String(store.numbering.start));
  const [step,setStep]=useState(String(store.numbering.step));
  const [pad,setPad]=useState(String(store.numbering.pad || ""));
  const [error,setError]=useState<string>();
  const save=()=>{
    try {
      const whole = (text:string,name:string) => exactInteger(text,Number.MIN_SAFE_INTEGER,Number.MAX_SAFE_INTEGER,name);
      const next={...store.numbering,start:whole(start,"the start"),step:whole(step,"the step"),
        pad:pad ? whole(pad,"the padding") : undefined};
      const problem=numberingProblem(next);
      if (problem) throw Error(problem);
      store.setNumbering(next);
      close();
    } catch(e) {setError(String(e));}
  };
  return <div className="sheet-numbering">
    <label>Numbering start<input type="text" value={start} disabled={store.last!==undefined}
      onChange={event=>setStart(event.target.value)}/></label>
    <EditorCell name="step" label="Numbering step" content={step} change={setStep}/>
    <EditorCell name="pad" label="Digits" content={pad} change={setPad} hint="Optional"/>
    <button type="button" onClick={save}>Set numbering</button>
    <button type="button" onClick={close}>Cancel</button>
    {error && <p className="issue" role="alert">{error}</p>}
  </div>;
}

type Trace = {field:string; rows:string[]};
type DetailProps = {sheet:Sheet;row:Row;show:(trace:Trace)=>void};

function DetailItem({sheet,row,show,item}:DetailProps & {item:ReturnType<typeof details>[number]}) {
  const id=useId();
  const column=item.column;
  return <div>
    <dt id={id}>{item.label}</dt>
    <dd><output aria-labelledby={id}>{item.text}</output> <small>{item.origin}</small></dd>
    {column && <button type="button" aria-label={"Trace "+column.label}
      onClick={()=>show({field:column.label,rows:[...reached(sheet.document.records,row,column)]})}>Show use</button>}
  </div>;
}

function Detail(props:DetailProps) {
  return <dl className="layout-details">
    {details(props.sheet,props.row).map(item=><DetailItem key={item.label} item={item} {...props}/>)}
  </dl>;
}

function Fit({row,fitToView}:{row:Row;fitToView:(target:Key)=>void}) {
  return <button type="button" aria-label={"Fit "+row.id} onClick={event=>{
    event.stopPropagation();
    fitToView({id:row.id,kind:row.kind});
  }}>Fit</button>;
}

function Rows({sheet,selected,onSelect,onFit,menu,rows,editOffset}:RunSheetProps & {
  sheet:Sheet;rows:ReturnType<typeof rowsOf>;editOffset?:(id:string)=>void;
}) {
  const [inspection,setInspection]=useState<string>();
  const [traced,setTraced]=useState<Trace>();
  const pending=useMemo(()=>pendingValues(sheet.document.records),[sheet]);
  function mark(...values:(string | undefined)[]) {
    const text=values.filter(Boolean).join("\n");
    return text ? <span className="layout-pending" role="img" title={text} aria-label={"Pending · "+text}/> : null;
  }
  function choose(row:Key) {
    setInspection(undefined);
    setTraced(undefined);
    onSelect({kind:row.kind,id:row.id});
  }
  function link(row: Row, kind: string, id: string, label = id) {
    if (!id || id === "—") return label;
    const place = row.id===id ? " in layout" : " on " + row.id;
    return <button type="button" className="record-link" title={label}
      aria-label={"Select " + kind.replaceAll("_"," ") + " " + id + place}
      aria-pressed={selected?.kind === kind && selected.id === id}
      onClick={event => {event.stopPropagation(); choose({kind, id});}}>{label}</button>;
  }
  function inspect(id:string) {
    setTraced(undefined);
    setInspection(inspection===id ? undefined : id);
  }
  function actions(row:Row,returnFocus:HTMLElement,x:number,y:number) {
    const {id,kind}=row;
    const detail=inspection===id ? "Hide details for " : "Show details for ";
    const entries:Command[]=[
      {kind:"command",id:"select",label:"Select "+id,run:()=>choose(row)},
      {kind:"command",id:"details",label:detail+id,run:()=>inspect(id)},
    ];
    if (kind==="pipe" && editOffset) {
      entries.push({kind:"command",id:"offset",label:"Change offset of "+id,run:()=>editOffset(id)});
    }
    menu!({key:{id,kind},request:{returnFocus,anchor:{x,y}},entries});
  }
  function navigate(event:KeyboardEvent<HTMLTableRowElement>,row:Row) {
    if (event.target!==event.currentTarget || event.nativeEvent.isComposing) return;
    const shortcut=event.shiftKey && event.key==="F10";
    if (menu && (event.key==="ContextMenu" || shortcut)) {
      if (event.ctrlKey || event.altKey || event.metaKey) return;
      event.preventDefault();
      const cell=event.currentTarget.cells[0].getBoundingClientRect();
      actions(row,event.currentTarget,cell.left,cell.bottom);
      return;
    }
    if (["Enter"," "].includes(event.key)) {
      event.preventDefault();
      choose(row);
    }
    const directions = new Map([["ArrowDown",event.currentTarget.nextElementSibling],
      ["ArrowUp",event.currentTarget.previousElementSibling]]);
    const target=directions.get(event.key);
    if (target instanceof HTMLElement) {
      event.preventDefault();
      target.focus();
    }
  }
  const inspecting=rows.find(line=>line.row.id===inspection);
  const location = layoutPlace(sheet, rows, selected);
  const withLoads=rows.some(line=>line.loads.length);
  const activeRow = useRef<HTMLTableRowElement>(null);
  useLayoutEffect(() => {
    const row = activeRow.current;
    const viewport = row?.closest(".sheet-scroll");
    if (!row || !viewport) return;
    const reveal = () => {
      const bounds = row.getBoundingClientRect();
      const clip = viewport.getBoundingClientRect();
      const top = viewport.querySelector("thead th")?.getBoundingClientRect().bottom ?? clip.top;
      const bottom = clip.top + viewport.clientHeight;
      if (bounds.top < top) viewport.scrollTop -= Math.ceil(top - bounds.top);
      else if (bounds.bottom > bottom) viewport.scrollTop += Math.ceil(bounds.bottom - bottom);
      const target = row.querySelector("td .record-link[aria-pressed=true]");
      if (!target) return;
      const {left, right} = target.getBoundingClientRect();
      const start = row.cells[0].getBoundingClientRect().right;
      const end = clip.left + viewport.clientWidth;
      if (left < start) viewport.scrollLeft -= Math.ceil(start - left);
      else if (right > end) viewport.scrollLeft += Math.ceil(right - end);
    };
    reveal();
    // Why: Opening Results can shrink this table while the same load stays selected.
    if (!window.ResizeObserver) return;
    const observer = new window.ResizeObserver(reveal);
    observer.observe(viewport);
    return () => observer.disconnect();
  }, [location, selected]);
  return <div className="layout-browser">
    <div className="sheet-scroll">
      <table className="run-grid" aria-label="Layout rows">
        <thead><tr>
          {["Element","Kind","From","To","No.","ΔX (m)","ΔY (m)","ΔZ (m)","Material","Section","Supports",
            ...(withLoads ? ["Loads at nodes"] : []),"Label",""].map(
            name=><th key={name} scope="col">{name}</th>)}
        </tr></thead>
        <tbody>
          {rows.map(({row,title,start,end,label,delta,material,section,startSupports,endSupports,loads,name})=>{
            const active = location === row;
            const own=pending.get(row.id);
            const from=pending.get(start), to=pending.get(end);
            return <tr key={row.id} ref={active ? activeRow : undefined} tabIndex={0} aria-selected={active}
              aria-keyshortcuts={menu ? "Shift+F10" : undefined}
              onContextMenu={event=>{
                if (!menu) return;
                event.preventDefault();
                actions(row,event.currentTarget,event.clientX,event.clientY);
              }}
              data-carried={traced?.rows.includes(row.id)}
              onClick={()=>choose(row)}
              onKeyDown={event=>navigate(event,row)}>
              <th scope="row">{link(row,row.kind,row.id)}</th>
              <td>{title}</td>
              <td>{link(row,"node",start)}{mark(own?.get("from_node"))}</td>
              <td>{link(row,"node",end)}{mark(own?.get("to_node"))}</td>
              <td>{label}{mark(to?.get("number"))}</td>
              {delta.map((n,i)=><td className="numeric" key={i}>{n}{mark(from?.get("xyz"[i]),to?.get("xyz"[i]))}</td>)}
              <td>{material}{mark(own?.get("material"))}</td>
              <td>{section}{mark(own?.get("section"),own?.get("use_pipe_section"))}</td>
              <td>{[...startSupports,...endSupports].map(
                (support,i) => <span key={i}>{i !== 0 && ", "}{link(row,"support",support.id,support.text)}
                  {mark(...pending.get(support.id)?.values() ?? [])}</span>
              )}</td>
              {withLoads && <td>{loads.map((load,i)=><span key={load.id}>
                {i!==0 && ", "}{link(row,load.kind,load.id,load.id+" · "+load.node)}{mark(...pending.get(load.id)?.values() ?? [])}
              </span>)}</td>}
              <td>{name}{mark(own?.get("name"))}</td>
              <td>
                <button type="button" aria-label={"Inspect "+row.id} onClick={event=>{
                  event.stopPropagation();
                  inspect(row.id);
                }}>Details</button>{mark(...own?.values() ?? [])}
                {onFit && <Fit row={row} fitToView={onFit}/>}
              </td>
            </tr>;
          })}
        </tbody>
      </table>
      {!rows.length && <p className="sheet-empty">Add the first element to start a run.</p>}
    </div>
    {inspecting && <div className="layout-inspector">
      <div className="layout-summary">
        <Reading label="Inspected element" text={inspecting.row.id}/>
        <Reading label="Row kind" text={inspecting.title}/>
        <Reading label="Row label" text={inspecting.name || "—"}/>
        <Reading label="Row section" text={inspecting.section || "—"}/>
        <Reading label="Start node" text={inspecting.start}/>
        <Reading label="Supports at start" text={inspecting.startSupports.map(s => s.text).join(", ") || "—"}/>
        <Reading label="End node" text={inspecting.end}/>
        <Reading label="Supports at end" text={inspecting.endSupports.map(s => s.text).join(", ") || "—"}/>
        <Reading label="Stored end number" text={inspecting.label}/>
        {["ΔX (m)","ΔY (m)","ΔZ (m)"].map((label,i)=>
          <Reading key={label} label={label} text={inspecting.delta[i]}/>)}
        {inspecting.row.kind==="pipe" && editOffset && <button type="button"
          onClick={()=>editOffset(inspecting.row.id)}>Change offset</button>}
      </div>
      <Detail sheet={sheet} row={inspecting.row} show={setTraced}/>
      {traced && <div className="layout-trace">
        <Reading label="Traced field" text={traced.field}/>
        <Reading label="Carried into" text={traced.rows.join(", ") || "No other rows"}/>
      </div>}
    </div>}
  </div>;
}

export function RunSheet(props: RunSheetProps) {
  const {host,revision,onSelect,selected}=props;
  const store=useRunSheetStore(host,revision,onSelect);
  const [numbering,setNumbering]=useState(false);
  const {sheet,loadingFailure,draft}=store;
  const rows=useMemo(()=>sheet ? rowsOf(sheet) : [],[sheet]);
  if (!sheet) return loadingFailure ? <p role="alert">{loadingFailure}</p> : <p aria-busy="true">Reading layout…</p>;
  const supports=sheet.document.records.filter(row=>row.kind==="support");
  return <div className="run-sheet" aria-busy={store.busy} onKeyDown={event=>{
    if (event.key==="Escape" && !store.busy && (numbering || draft)) {
      event.preventDefault();
      store.cancel();
      setNumbering(false);
    }
  }}>
    {store.problem && <p role="alert" className="issue">
      {store.refused && <><Reading label="Layout entry" text="Refused"/>{" "}</>}{store.problem}
    </p>}
    {draft && <RowEditor store={store}/>}
    {!draft && <>
      {numbering ? <Numbering store={store} close={()=>setNumbering(false)}/> : <div className="sheet-actions">
        <button type="button" className="primary" onClick={()=>store.begin(false)}>Add row</button>
        <button type="button" onClick={()=>store.begin(true,selected)}>Add support</button>
        <button type="button" onClick={()=>setNumbering(true)}>Numbering</button>
        <Reading label="Elements" text={String(rows.length)}/>
        <Reading label="Supports" text={String(supports.length)}/>
        {rows.length>0 && <Reading label="Last element" text={rows[rows.length-1].row.id}/>}
      </div>}
    </>}
    {(!draft || store.problem) && <Rows key={revision} {...props} sheet={sheet} rows={rows}
      editOffset={draft ? undefined : id=>{setNumbering(false);store.beginOffset(id);}}/>}
  </div>;
}
