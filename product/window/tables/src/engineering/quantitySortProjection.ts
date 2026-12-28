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

function supportChoice(row: TableRow) {
  if (row.kind !== "support_choice") return;
  const {behaviour, friction_override, support, case:loadCase} = row.fields;
  if (!behaviour && friction_override?.entered) return;
  const {entered, offered} = behaviour ?? {};
  const pair = loadCase?.entered && support?.entered &&
    "Case " + shown(loadCase.entered.value) + " · Support " + shown(support.entered.value);
  const offer = offered !== undefined ? "Default offered · " + label(shown(offered)) : undefined;
  const aliases = [entered && "Behaviour " + shown(entered.value), offered].filter(Boolean).join(" ");
  let answer = "Behaviour · Not entered";
  if (entered) {
    const value = label(shown(entered.value));
    const {origin,author,confirmation,pending} = entered.source;
    const credit = origin.kind === "proposed" ?
      (author === "assistant" ? "assistant applied proposal" : "from proposal") : label(origin.kind);
    const confirmed = confirmation ? ", confirmed by " + confirmation.by : "";
    answer = pending ? "Behaviour " + value : "Behaviour · " + value + " (" + credit + confirmed + ")";
  }
  return {pair,answer,offer,aliases};
}

export function entry(row: TableRow) {
  const name = rowName(row);
  const choice = supportChoice(row);
  const pending = Object.entries(row.fields).flatMap(([field, cell]) => {
    if (!cell.entered?.source.pending) return [];
    const text = choice && field === "behaviour" ? choice.answer :
      fieldLabel(row.kind,field) + " " + shown(cell.entered.value);
    const {origin} = cell.entered.source;
    const credit = [label(origin.kind), origin.file, origin.version, origin.proposal].filter(Boolean).join(" · ");
    return [{field,text,origin:credit}];
  });
  const quantities = Object.entries(row.fields).flatMap(([field, {entered}]) =>
    entered && !entered.source.pending && isQuantity(entered.value) ? [fieldLabel(row.kind,field) + " " + shown(entered.value)] : []);
  const terms = [name, row.id, label(row.kind), ...quantities];
  for (const mark of pending) {
    if (choice && mark.field === "behaviour") terms.push("Pending · " + mark.text, mark.origin);
    else terms.push(mark.text);
  }
  if (choice) {
    terms.push(choice.aliases);
    if (!row.fields.behaviour?.entered?.source.pending) terms.push(choice.answer);
    if (choice.offer) terms.push(choice.offer);
    if (choice.pair) terms.push(choice.pair);
  }
  return {row, name, search:terms.join(" ").toLowerCase(), pending, quantities, choice};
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
