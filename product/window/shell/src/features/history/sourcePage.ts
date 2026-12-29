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
export type LibraryInput = {
  input_id:string; value:Quantity; source:Source;
  origin?:{record:string; field:string; note:string; dof?:"UX"|"UY"|"UZ"};
};
type Evaluation = {
  ordinal:number; rule:string; case:string|null; basis:"load_case"|"combination"|null; outcome:"within"|"exceeding"|"no_outcome";
  value:Quantity|null; limit:Quantity|null; inputs:LibraryInput[];
};
type Rows = {kind:"library"; rows:LibraryUse[]} | {kind:"runs"; rows:RuleRun[]} | {kind:"evaluations"; rows:Evaluation[]};
export type Page = Rows & {more:boolean};
export type Request = {
  session:Session; revision:number; state:string; offset:number; limit?:number; solve?:Job; selected?:RuleRun;
};

export const pageSize = 4;

// Why: Native whitespace differs from JavaScript trim on U+0085 and U+FEFF.
// Why: A note, unlike an identifier, can include NUL.
function supplied(s:unknown):s is string {
  return typeof s === "string" && !/\p{Cs}/u.test(s) && /\P{White_Space}/u.test(s);
}

function text(s:unknown) {
  return supplied(s) && !s.includes("\0");
}

// Why: Invisible characters and literal copies of the escape notation can identify different sources.
export function sourceLabel(value:string) {
  const invisible = /(?! )[\p{Default_Ignorable_Code_Point}\p{Cc}\p{Cf}\p{White_Space}]/gu;
  if (!value.startsWith("(escaped) ") && !/^ | $|  /.test(value)
      && !invisible.test(value)) return value;
  // Why: WebKit collapses spaces even inside quotes. Escape only after JSON has protected literal backslashes.
  const quoted = JSON.stringify(value);
  const spaced = quoted.replace(/ +/g, (spaces,start) =>
    spaces.length > 1 || start === 1 || start === quoted.length-2 ? "\\u0020".repeat(spaces.length) : spaces);
  return "(escaped) " + spaced.replace(invisible, c =>
    c.split("").map(unit => "\\u" + unit.charCodeAt(0).toString(16).toUpperCase().padStart(4,"0")).join(""));
}

function digest(s:unknown) {
  return typeof s === "string" && /^[0-9a-f]{64}$/.test(s);
}

function leaf(s:string) {
  // Why: IF-02 also counts U+FEFF as blank around a dot or double dot in a file name.
  return text(s) && !/[\\/]/.test(s) && !/^[\p{White_Space}\ufeff]*(?:\.{1,2}[\p{White_Space}\ufeff]*)?$/u.test(s);
}

export function validSource(s:Source) {
  if (!text(s?.name) || (s.version !== "" && !text(s.version)) || !digest(s.content_sha256)) return false;
  if (s.source === "saved") return leaf(s.file) && !("opened_from" in s);
  return s.source === "draft" && !("file" in s) && (s.opened_from === null ||
    (Array.isArray(s.opened_from) && s.opened_from.length === 2 && leaf(s.opened_from[0]) && digest(s.opened_from[1])));
}

export function sameSource(s:Source, expected:Source) {
  if (!validSource(s) || s.name !== expected.name || s.version !== expected.version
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
  return digest(row?.run) && text(row.recorded) && validSource(row.source)
    && Number.isSafeInteger(row.count) && row.count >= 0;
}

function quantity(q:Quantity|null) {
  return q === null || (Number.isFinite(q?.value) && typeof q.unit === "string");
}

function validInput(input:LibraryInput) {
  if (!text(input?.input_id) || !validSource(input.source) || Object.keys(input.source).length !== 5
      || !Number.isFinite(input.value?.value) || !text(input.value.unit) || Object.keys(input.value).length !== 2) return false;
  if (!("origin" in input)) return Object.keys(input).length === 3;
  const {origin, source, input_id} = input;
  const padded = /^\p{White_Space}|\p{White_Space}$/u;
  return Object.keys(input).length === 4 && source.source === "saved" && source.version !== ""
    && origin?.record === source.name && !padded.test(origin.record) && !padded.test(input_id)
    && typeof origin.field === "string" && /^[a-z][a-z0-9_]*$/.test(origin.field) && supplied(origin.note)
    && (origin.field === "spring_stiffness"
      ? Object.keys(origin).length === 4 && (origin.dof === "UX" || origin.dof === "UY" || origin.dof === "UZ")
      : Object.keys(origin).length === 3 && !("dof" in origin));
}

function sameQuantity(a:Quantity|null,b:Quantity|null) {
  return a === null || b === null ? a === b : Object.is(a.value,b.value) && a.unit === b.unit;
}

function sameInput(a:LibraryInput,b:LibraryInput) {
  return a.input_id===b.input_id && sameSource(a.source,b.source) && sameQuantity(a.value,b.value)
    && a.origin?.record===b.origin?.record && a.origin?.field===b.origin?.field
    && a.origin?.dof===b.origin?.dof && a.origin?.note===b.origin?.note;
}

export function sameEvaluation(a:Evaluation,b:Evaluation) {
  return a.ordinal===b.ordinal && a.rule===b.rule && a.case===b.case && a.basis===b.basis
    && a.outcome===b.outcome && sameQuantity(a.value,b.value) && sameQuantity(a.limit,b.limit)
    && a.inputs.length===b.inputs.length && a.inputs.every((input,i)=>sameInput(input,b.inputs[i]));
}

// Why: All readings of an input on this page belong to the same checked run.
function consistentInputs(rows:Evaluation[]) {
  const seen = new Map<string,LibraryInput>();
  let known:boolean|undefined;
  for (const {inputs} of rows) {
    if (inputs.length > 128 || !inputs.every(validInput) ||
        new Set(inputs.map(input=>input.input_id)).size !== inputs.length) return false;
    for (const input of inputs) {
      known ??= !!input.origin;
      if (known !== !!input.origin) return false;
      const prior = seen.get(input.input_id);
      if (prior && !sameInput(input,prior)) return false;
      seen.set(input.input_id,input);
    }
  }
  return true;
}

function evaluation(row:Evaluation, ordinal:number) {
  return row?.ordinal === ordinal && text(row.rule) && (row.case === null ? row.basis === null :
    text(row.case) && (row.basis === "load_case" || row.basis === "combination"))
    && ["within","exceeding","no_outcome"].includes(row.outcome) && quantity(row.value) && quantity(row.limit)
    && (row.outcome !== "no_outcome" || (row.value === null && row.limit === null))
    && Array.isArray(row.inputs);
}

export async function readSources({session, revision, state, solve, selected, offset, limit=pageSize}:Request):Promise<Page> {
  const kind = selected ? "evaluations" : solve ? "runs" : "library";
  const query = {kind, offset, limit, ...(solve && {solve:solve.solve, revision:solve.revision}),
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
  if (!Array.isArray(rows) || typeof more !== "boolean" || rows.length > limit
      || (more && rows.length !== limit) || (offset > 0 && !rows.length)) {
    throw Error("Incomplete source page.");
  }
  if (selected) {
    if (sameSource(data.source, selected.source) && rows.length === Math.min(limit, selected.count - offset)
        && more === (offset + rows.length < selected.count) && rows.every((row,i) => evaluation(row, offset+i))
        && consistentInputs(rows)) {
      return {kind:"evaluations", rows, more};
    }
  } else if (solve) {
    if (rows.every(run) && new Set(rows.map(row => row.run)).size === rows.length) return {kind:"runs", rows, more};
  } else if (rows.every(library) && new Set(rows.map(row => JSON.stringify([row.record,row.field]))).size === rows.length) {
    return {kind:"library", rows, more};
  }
  throw Error("The recorded source identity or evidence is incomplete.");
}
