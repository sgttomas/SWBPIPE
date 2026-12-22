import type { Datum, Quantity, TableRow } from "./tableState.js";
import { label, rowName } from "./tableState.js";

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
  const pending = Object.entries(row.fields).filter(([, cell]) => cell.entered?.source.pending);
  const [field, cell] = pending[0] ?? [];
  const detail = cell?.entered && label(field) + " " + shown(cell.entered.value);
  const summary = [detail, pending.length > 1 && "+" + (pending.length - 1)].filter(Boolean).join(" ");
  const search = [name, row.id, label(row.kind), summary].join(" ").toLowerCase();
  return {row, name, search, summary, pending: Boolean(summary || row.source.pending)};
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
