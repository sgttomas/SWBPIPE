import type { SelectionKey } from "@swbpipe/app";

export type Source = Readonly<{
  origin: {kind: string; file?: string; record?: string; field?: string; proposal?: string; version?: string};
  author: string;
  pending: boolean;
  note?: string;
  confirmation?: {by: string; change: string};
}>;
export type Quantity = Readonly<{value: number; unit: string}>;
export type Datum = Quantity | string | boolean | readonly string[];
export type Cell = Readonly<{entered?: {source: Source; value: Datum}; offered?: Datum}>;
export type Attribute = Readonly<{
  id: string; kind: string; key: string; bytes: readonly number[]; file: string; source_record: string;
}>;
export type TableRow = SelectionKey & Readonly<{
  source: Source;
  fields: Readonly<Record<string, Cell>>;
  kept?: readonly Attribute[];
}>;

export function sameRecord(a: SelectionKey, b?: SelectionKey) {
  return a.kind === b?.kind && a.id === b.id;
}

export function label(key: string) {
  const words = key.replaceAll("_", " ").replace(/\b[xyz]\b/g, letter => letter.toUpperCase());
  return words.charAt(0).toUpperCase() + words.slice(1);
}

const gaugePressure = new Set(["operating_values","test_values","pressure_load"]);
/** The label of a record's field, naming the basis of a pressure the model's definition makes gauge. */
export function fieldLabel(kind: string, field: string) {
  return field === "pressure" && gaugePressure.has(kind) ? "Gauge pressure" : label(field);
}

export function rowName(row: TableRow) {
  const name = row.fields.name?.entered?.value;
  const number = row.fields.number?.entered?.value;
  const parts = [number, name].filter((part): part is string => typeof part === "string" && !!part.trim());
  return [...new Set(parts)].join(" · ") || row.id;
}

export function sourceText(source: Source) {
  const {origin, author, confirmation} = source;
  const text = origin.kind === "entered_by_assistant" ? "Entered" : label(origin.kind);
  return [text, author, origin.proposal, origin.file, origin.version, origin.record, origin.field,
    confirmation && "Confirmed by " + confirmation.by, source.note].filter(Boolean).join(" · ");
}

export function isLoad(kind: string) {
  return kind.endsWith("_load") || kind === "imposed_motion";
}

const plurals = new Map([
  ["case", "Load cases"], ["joint_axes", "Joint axes"], ["operating_values", "Operating values"],
  ["test_values", "Test values"], ["material_basis", "Material bases"], ["branch", "Branches"],
  ["rule_pack_ref", "Rule pack references"], ["tee", "Tees"], ["pipe", "Straight pipes"],
]);
export const groupName = (kind: string) => plurals.get(kind) ?? label(kind) + "s";
