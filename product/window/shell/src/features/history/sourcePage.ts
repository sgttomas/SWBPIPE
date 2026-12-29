import type { Session } from "../../session.js";
import type { Job } from "../result-export/csvTable.js";

type Identity = {name:string; version:string; content_sha256:string};
export type Source = Identity & (
  {source:"saved"; file:string} | {source:"draft"; opened_from:[string,string] | null}
);
type LibraryUse = {
  record:string; record_kind:string; field:string|null;
  origin:{kind:"library"; record:string; file:string; version:string; content_sha256:string};
};
export type RuleRun = {run:string; recorded:string; source:Source; count:number};
type Quantity = {value:number; unit:string};
type Evaluation = {
  ordinal:number; rule:string; case:string|null; basis:"load_case"|"combination"|null; outcome:"within"|"exceeding"|"no_outcome";
  value:Quantity|null; limit:Quantity|null; inputs:{input_id:string; source:Source}[];
};
type Rows = {kind:"library"; rows:LibraryUse[]} | {kind:"runs"; rows:RuleRun[]} | {kind:"evaluations"; rows:Evaluation[]};
export type Page = Rows & {more:boolean};
export type Request = {
  session:Session; revision:number; state:string; offset:number; solve?:Job; selected?:RuleRun;
};

export const pageSize = 4;

function text(s:unknown) {
  return typeof s === "string" && !!s.trim();
}

function digest(s:unknown) {
  return typeof s === "string" && /^[0-9a-f]{64}$/.test(s);
}

function leaf(s:string) {
  return text(s) && ![".", ".."].includes(s.trim()) && !/[\\/\0]/.test(s);
}

function source(s:Source) {
  if (!text(s?.name) || typeof s.version !== "string" || !digest(s.content_sha256)) return false;
  if (s.source === "saved") return leaf(s.file) && !("opened_from" in s);
  return s.source === "draft" && !("file" in s) && (s.opened_from === null ||
    (Array.isArray(s.opened_from) && s.opened_from.length === 2 && leaf(s.opened_from[0]) && digest(s.opened_from[1])));
}

function sameSource(s:Source, expected:Source) {
  if (!source(s) || s.name !== expected.name || s.version !== expected.version
      || s.content_sha256 !== expected.content_sha256) return false;
  if (s.source === "saved") return expected.source === "saved" && s.file === expected.file;
  return expected.source === "draft" && s.opened_from?.[0] === expected.opened_from?.[0]
    && s.opened_from?.[1] === expected.opened_from?.[1];
}

function library(row:LibraryUse) {
  const origin = row?.origin;
  return text(row?.record) && text(row.record_kind) && (row.field === null || text(row.field))
    && origin?.kind === "library" && text(origin.record) && leaf(origin.file) && text(origin.version)
    && digest(origin.content_sha256);
}

function run(row:RuleRun) {
  return digest(row?.run) && text(row.recorded) && source(row.source)
    && Number.isSafeInteger(row.count) && row.count >= 0;
}

function quantity(q:Quantity|null) {
  return q === null || (Number.isFinite(q?.value) && typeof q.unit === "string");
}

function evaluation(row:Evaluation, ordinal:number) {
  return row?.ordinal === ordinal && text(row.rule) && (row.case === null ? row.basis === null :
    text(row.case) && (row.basis === "load_case" || row.basis === "combination"))
    && ["within","exceeding","no_outcome"].includes(row.outcome) && quantity(row.value) && quantity(row.limit)
    && Array.isArray(row.inputs) && row.inputs.every(input => text(input?.input_id) && source(input.source));
}

export async function readSources({session, revision, state, solve, selected, offset}:Request):Promise<Page> {
  const kind = selected ? "evaluations" : solve ? "runs" : "library";
  const query = {kind, offset, limit:pageSize, ...(solve && {solve:solve.solve, revision:solve.revision}),
    ...(selected && {run:selected.run})};
  const data = await session.send("read_project_sources", JSON.stringify({state,query}), {model:revision}) as {
    state:string; current:boolean; project_revision:number; query:Record<string,unknown>;
    rows:unknown; more:boolean; source:Source;
  };
  if (data?.current !== false || data.state !== state || data.project_revision !== revision || !data.query
      || Object.keys(data.query).length !== Object.keys(query).length
      || Object.entries(query).some(([key,value]) => data.query[key] !== value)) {
    throw Error("The source page does not match the selected history.");
  }
  const {rows, more} = data;
  if (!Array.isArray(rows) || typeof more !== "boolean" || rows.length > pageSize
      || (more && rows.length !== pageSize) || (offset > 0 && !rows.length)) {
    throw Error("Incomplete source page.");
  }
  if (selected) {
    if (sameSource(data.source, selected.source) && rows.length === Math.min(pageSize, selected.count - offset)
        && more === (offset + rows.length < selected.count) && rows.every((row,i) => evaluation(row, offset+i))) {
      return {kind:"evaluations", rows, more};
    }
  } else if (solve) {
    if (rows.every(run) && new Set(rows.map(row => row.run)).size === rows.length) return {kind:"runs", rows, more};
  } else if (rows.every(library) && new Set(rows.map(row => JSON.stringify([row.record,row.field]))).size === rows.length) {
    return {kind:"library", rows, more};
  }
  throw Error("The recorded source identity or evidence is incomplete.");
}
