import { useId } from "react";
import { escapedText } from "../../escapedText.js";

type Quantity = {field: string; value: number; unit: string; source: string; dof: string | null};
export type Row = {name: string; kind: string; family: string | null; values: Quantity[]};
export type Library = {
  file: string;
  version: string;
  content_sha256: string;
  records: Row[];
  unreadable: {name: string; reason: string}[];
};
export const kinds = new Map([
  ["material", "Material"], ["section", "Pipe section"], ["component", "Component"], ["hanger", "Hanger hardware"],
]);
// Why: The reader follows Unicode White_Space, which includes U+0085 and excludes U+FEFF.
const text = (s: unknown): s is string => typeof s === "string" && /\P{White_Space}/u.test(s);
const identity = (s: unknown): s is string => text(s) && !s.includes("\0");

function fileName(value: unknown) {
  if (!identity(value) || /[/\\]/.test(value)) return false;
  // Why: The model's file name rule also treats U+FEFF as blank around dot names.
  return !/^[\p{White_Space}\uFEFF]*(?:\.{1,2}[\p{White_Space}\uFEFF]*)?$/u.test(value);
}

export function display(value: string) {
  // Why: A literal marker could otherwise impersonate an escaped label.
  if (!value.startsWith('(escaped) "') && !/[\p{Default_Ignorable_Code_Point}\p{Cc}]/u.test(value)) return value;
  return escapedText(value);
}

export const familyLabel = (row: Row) => row.family?.replaceAll("_"," ");

export function checked(raw: unknown) {
  const file = raw as Library;
  if (!file || !fileName(file.file) || !identity(file.version) ||
      !/^[a-f0-9]{64}$/.test(file.content_sha256) ||
      !Array.isArray(file.records) || !Array.isArray(file.unreadable) ||
      !(file.records.length + file.unreadable.length) ||
      file.unreadable.some(issue => !text(issue?.name) || !text(issue.reason)) ||
      file.records.some(row => !identity(row?.name) || /^\p{White_Space}|\p{White_Space}$/u.test(row.name) ||
        !kinds.has(row.kind) ||
        !(row.family === null || text(row.family)) || !Array.isArray(row.values) || !row.values.length ||
        row.values.some(q => !text(q?.field) || !Number.isFinite(q.value) || !text(q.unit) ||
          !text(q.source) || !(q.dof === null || text(q.dof))))) {
    throw Error("Incomplete library response. Choose the file again.");
  }
  return file;
}

export function Reading({label, value}: {label: string; value: string}) {
  const id = useId();
  return <div className="library-reading">
    <span id={id}>{label}</span>
    <output aria-labelledby={id}>{value}</output>
  </div>;
}

export function RecordDetails({row}: {row: Row}) {
  return <section className="library-record">
      <h3><bdi>{display(row.name)}</bdi></h3>
      <span>{kinds.get(row.kind)}{row.family && " · " + familyLabel(row)}</span>
      {row.values.map(q => <div className="library-property" key={q.field}>
        <Reading label={q.field.replaceAll("_"," ")}
          value={(Object.is(q.value,-0) ? "-0" : String(q.value)) + " " + q.unit + (q.dof ? " · " + q.dof : "")}/>
        <small>Source <bdi>{display(q.source)}</bdi></small>
      </div>)}
    </section>;
}
