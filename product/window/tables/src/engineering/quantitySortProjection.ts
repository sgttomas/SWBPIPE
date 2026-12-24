import type { Datum, Quantity, TableRow } from "./tableState.js";
import { fieldLabel, label, rowName } from "./tableState.js";

export function isQuantity(value?: Datum): value is Quantity {
  return typeof value === "object" && "unit" in value;
}

export function shown(value: Datum) {
  if (isQuantity(value)) return (Object.is(value.value, -0) ? "-0" : String(value.value)) + " " + value.unit;
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (typeof value === "string") return value;
  return value.length ? value.join(", ") : "Empty list";
}

const byName = new Intl.Collator("en", {numeric: true, sensitivity: "base"});

export function entry(row: TableRow) {
  const name = rowName(row);
  const pending = Object.entries(row.fields).flatMap(([field, cell]) => {
    if (!cell.entered?.source.pending) return [];
    const text = fieldLabel(row.kind,field) + " " + shown(cell.entered.value);
    const {origin} = cell.entered.source;
    const credit = [label(origin.kind), origin.file, origin.version, origin.proposal].filter(Boolean).join(" · ");
    return [{field,text,origin:credit}];
  });
  const quantities = Object.entries(row.fields).flatMap(([field, {entered}]) =>
    entered && !entered.source.pending && isQuantity(entered.value) ? [fieldLabel(row.kind,field) + " " + shown(entered.value)] : []);
  const search = [name, row.id, label(row.kind), ...quantities, ...pending.map(item => item.text)].join(" ").toLowerCase();
  return {row, name, search, pending, quantities};
}

export type Entry = ReturnType<typeof entry>;

export function sortedGroups(rows: readonly TableRow[]) {
  const groups = new Map<string, Entry[]>();
  for (const row of rows) {
    const group = groups.get(row.kind) ?? [];
    group.push(entry(row));
    groups.set(row.kind, group);
  }
  for (const group of groups.values()) group.sort((a,b) =>
    byName.compare(a.name,b.name) || byName.compare(a.row.id,b.row.id));
  return [...groups].sort(([a],[b]) => byName.compare(a,b));
}
