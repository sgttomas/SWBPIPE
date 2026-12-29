import { useEffect, useMemo, useReducer, useState } from "react";
import { useRecordedLocation, type DrawingLink } from "./useRecordedLocation.js";
import type { PanelProps } from "../../panels.js";
import type { Session } from "../../session.js";
import { sameSource } from "../result-export/csvProvenance.js";
import type { ResultRow, ResultTable, View } from "../result-export/csvTable.js";
import { turn } from "../results/resultsNavigator.js";
import { Reading } from "./Reading.js";
import type { Run } from "./useModelStateHistory.js";

type Point = {id:string; metres:(number|null)[]; shown_metres:(string|null)[]};
type Name = {kind:string; name:string|null; number?:string; member?:string};
export type Page = Omit<ResultTable,"selection"|"names"> & {
  project_revision:number; names:Record<string,Name>; places:Record<string,Point>;
};

function cell(page:Page, row:ResultRow, key:string) {
  return row.cells[page.columns.findIndex(([id]) => id === key)].replace(/^'/, "");
}

function dictionary(value: unknown) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === null || prototype === Object.prototype;
}

function validName(name: Name) {
  return dictionary(name) && typeof name.kind === "string" && !!name.kind.trim()
    && (name.name === null || typeof name.name === "string")
    && (name.member === undefined || typeof name.member === "string")
    && (name.number === undefined || typeof name.number === "string");
}

function validPoint(point: Point) {
  if (!dictionary(point) || typeof point.id !== "string" || !point.id.trim()
      || !Array.isArray(point.metres) || point.metres.length !== 3
      || !Array.isArray(point.shown_metres) || point.shown_metres.length !== 3) return false;
  return point.metres.every((n,i) => {
    const shown = point.shown_metres[i];
    if (n === null) return shown === null;
    return Number.isFinite(n) && typeof shown === "string" && !!shown.trim() && Number.isFinite(Number(shown));
  });
}

async function read(session:Session, revision:number, run:Run, view:View) {
  const query = view.filter.text ? view : { ...view, filter:undefined };
  const args = {solve:run.solve, state:run.state, revision:run.revision, query};
  const page = await session.send("read_project_page", JSON.stringify(args), {model:revision}) as Page;
  if (page?.current !== false || page.project_revision !== revision || !sameSource(page.identity, run)) {
    throw Error("The page does not belong to the selected recorded solve.");
  }
  if (!dictionary(page.names) || !Object.values(page.names).every(validName)
      || !dictionary(page.places) || !Object.values(page.places).every(validPoint)) {
    throw Error("Invalid solved labels or positions.");
  }
  if (!Array.isArray(page.columns) || !page.columns.every(pair => Array.isArray(pair) && pair.length === 2
      && pair.every((field:unknown) => typeof field === "string" && field.trim()))) {
    throw Error("Invalid recorded columns.");
  }
  const keys = new Set(page.columns.map(([id]) => id));
  const signColumns = page.columns.filter(([,title]) => title === "Sign convention");
  const columns = ["quantity","entity","case","station","frame","component","value",
    view.units === "si" ? "si_unit" : "unit","source_value","kind","id","sign_convention"];
  if (keys.size !== page.columns.length || columns.some(key => !keys.has(key))
      || signColumns.length !== 1 || signColumns[0][0] !== "sign_convention"
      || keys.size !== columns.length || !Number.isSafeInteger(page.offset) || page.offset < 0
      || page.offset !== view.offset || !Number.isSafeInteger(page.total) || page.total < 0
      || (page.offset > 0 && page.offset >= page.total)
      || page.total > run.rows || (!view.filter.text && page.total !== run.rows)
      || !Array.isArray(page.rows) || page.rows.length !== Math.min(view.limit, Math.max(0,page.total-page.offset))) {
    throw Error("Incomplete recorded result page.");
  }
  const seen = new Set<number>();
  for (const row of page.rows) {
    if (!Number.isSafeInteger(row.ordinal) || row.ordinal < 0 || row.ordinal >= run.rows || seen.has(row.ordinal)
        || !Array.isArray(row.cells) || row.cells.length !== keys.size || row.cells.some((c:unknown) => typeof c !== "string")
        || typeof row.sign !== "string" || !row.sign.trim() || cell(page,row,"sign_convention") !== row.sign
        || !Array.isArray(row.sources) || row.sources.some((id:unknown) => typeof id !== "string")
        || (row.value !== null && !Number.isFinite(row.value))) throw Error("Invalid recorded row.");
    seen.add(row.ordinal);
    const amount = cell(page,row,"value");
    const units = cell(page,row,view.units === "si" ? "si_unit" : "unit");
    if (row.value === null ? amount !== "" : !amount.trim() || !units.trim() || !Number.isFinite(Number(amount))) {
      throw Error("Invalid recorded value or unit.");
    }
    const id = cell(page,row,"entity");
    const name = Object.hasOwn(page.names,id) ? page.names[id] : undefined;
    if (name?.kind === "support" || name?.kind === "node") {
      if (!Object.hasOwn(page.places,id) || (name.kind === "node" && page.places[id].id !== id)) {
        throw Error("The solved position is missing or belongs to another node.");
      }
    }
  }
  return page;
}

function value(page:Page, row:ResultRow) {
  if (row.value === null) return "No numeric value";
  return cell(page,row,"value") + " " + cell(page,row,page.columns.some(([id]) => id === "si_unit") ? "si_unit" : "unit");
}

function Detail({page, row}: {page:Page; row:ResultRow}) {
  const get = (key:string) => cell(page,row,key);
  const id = get("entity");
  const name = Object.hasOwn(page.names,id) ? page.names[id] : undefined;
  const point = Object.hasOwn(page.places,id) ? page.places[id] : undefined;
  return <div className="history-detail">
    <Reading label="Recorded value" text={value(page,row)}/>
    <Reading label="Solved entity" text={[name?.number,name?.name,id].filter(Boolean).join(" · ")}/>
    {point && <Reading label="Solved position" text={"Node " + point.id + " · (" +
      point.shown_metres.map(n => n ?? "unknown").join(", ") + ") m"}/>}
    <Reading label="Result case" text={get("case")}/>
    <Reading label="Result axes" text={get("frame")}/>
    <Reading label="Result location" text={get("station") || "Unstated"}/>
    <Reading label="Result component" text={get("component") || "Unstated"}/>
    <Reading label="Recorded sign" text={row.sign}/>
    <Reading label="Source value" text={get("source_value") || "No numeric value"}/>
    <Reading label="Result kind" text={get("kind")}/>
    <Reading label="Result ID" text={get("id")}/>
    {row.sources.length > 0 && <Reading label="Source results" text={row.sources.join(", ")}/>}
  </div>;
}

type Props = {session:Session; revision:number; run:Run; view:View; change:(next:View)=>void;
  selected?:PanelProps["selected"]; onLocate?:PanelProps["onLocateResult"]; drawingLink?:DrawingLink;
  drawingNavigation?:number; ordinal?:number; mark:(ordinal:number)=>void};

export function RecordedResults({session, revision, run, view, change, ordinal, mark, selected, onLocate,
  drawingLink, drawingNavigation}: Props) {
  const [attempt,retry] = useReducer((value:number)=>value+1,0);
  const request = useMemo(() => ({session, revision, run, view, attempt}), [session, revision, run, view, attempt]);
  const [reply, setReply] = useState<{request:typeof request; page?:Page; error?:string}>();
  useEffect(() => {
    let obsolete = false;
    read(session,revision,run,view).then(
      page => { if (!obsolete) setReply({request,page}); },
      reason => { if (!obsolete) setReply({request,error:String(reason)}); });
    return () => { obsolete = true; };
  }, [request, session, revision, run, view]);
  const active = reply?.request === request ? reply : undefined;
  const page = active?.page;
  const row = page?.rows.find(item => item.ordinal === ordinal) ?? page?.rows[0];
  const drawing=useRecordedLocation(session, revision, run, view, page, selected, onLocate, drawingLink, drawingNavigation);
  const interrupted=drawing.available && !drawing.busy && page && row && drawing.interrupted(row);
  function navigate(next:View) {
    drawing.leave();
    change(next);
  }
  return <div className="history-results" aria-busy={!active || drawing.busy}>
    <div className="history-controls">
      <label>Find a result
        <input type="search" value={view.filter.text ?? ""} onChange={e =>
          navigate({...view,offset:0,filter:{text:e.currentTarget.value}})}/>
      </label>
      <label>Recorded units
        <select value={view.units} onChange={e => navigate({...view,units:e.currentTarget.value === "si" ? "si" : "stored"})}>
          <option value="stored">Stored</option><option value="si">SI</option>
        </select>
      </label>
    </div>
    {active?.error && <>
      <p role="alert" className="issue">{active.error}</p>
      <button type="button" onClick={retry}>Retry page</button>
    </>}
    {page && <>
      <div className="history-controls">
        <Reading label="Recorded rows" text={page.total ? (page.offset+1) + "–" + (page.offset+page.rows.length)
          + " of " + page.total : "No matching rows"}/>
        <button type="button" disabled={!page.offset} onClick={() => navigate(turn(view,false))}>Previous</button>
        <button type="button" disabled={page.offset+page.rows.length >= page.total}
          onClick={() => navigate(turn(view,true))}>Next</button>
      </div>
      {row && <>
        <Reading label="Recorded precision" text="6 significant digits"/>
        {interrupted && <div className="history-controls">
          <span role="status">Drawing update interrupted. The drawing may show a different result.</span>
          <button type="button" onClick={() => drawing.show(row)}>Retry drawing</button>
        </div>}
        <div className="history-rows">
          {page.rows.map(item => <button type="button" key={item.ordinal} aria-pressed={row === item}
            aria-label={drawing.available ? ["Show recorded row "+item.ordinal,cell(page,item,"quantity"),
              cell(page,item,"component"),cell(page,item,"entity"),cell(page,item,"case"),value(page,item)].filter(Boolean).join(" · ") : undefined}
            onClick={() => {mark(item.ordinal); void drawing.show(item);}}>
            <span>{cell(page,item,"quantity")} · {cell(page,item,"component")}</span>
            <span>{cell(page,item,"entity")} · {cell(page,item,"case")}</span>
            <strong>{value(page,item)}</strong>
          </button>)}
        </div>
        {drawing.available && !interrupted && <div className="history-controls">
          <button type="button" disabled={drawing.busy} onClick={() => drawing.show(row)}>Show recorded in model</button>
          {drawing.busy && <button type="button" onClick={drawing.cancel}>Cancel location</button>}
          {drawing.notice && <span role="status">{drawing.notice}</span>}
        </div>}
        <Detail page={page} row={row}/>
      </>}
    </>}
  </div>;
}
