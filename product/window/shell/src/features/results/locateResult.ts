import { resultPlace, type ResultBasis, type ViewArray, type ViewReading } from "@swbpipe/app";
import type { Session } from "../../session.js";
import type { Location } from "../workspace/modelSelection.js";
import type { ResultRow, ResultTable } from "../result-export/csvTable.js";
import { sameSource } from "../result-export/csvProvenance.js";
import { cell, displayed, filterKey } from "../result-export/csvValues.js";

export function tablePlace(page:ResultTable, item:ResultRow) {
  return resultPlace(page.names,filterKey(page,item,"entity"),filterKey(page,item,"kind"),filterKey(page,item,"station"));
}

// The model's element_ref records other than straight pipes are drawn as components.
const components = new Set(["bend", "tee", "branch", "reducer", "valve", "flange", "expansion_joint",
  "rigid", "olet", "instrument", "cap", "unclassified"]);

function matchesSI({ row, si_unit, si_value, si_shown }: ViewReading) {
  if (row.value === null || si_value === null || !Number.isFinite(si_value)) return false;
  if ((row.value === 0 || row.unit === si_unit) && !Object.is(si_value, row.value)) return false;
  // Why: Scaling can underflow and the reader's zero offset can remove a negative sign.
  // Use the published SI zero, including its sign, without repeating the conversion.
  if (si_value === 0) return si_shown === (Object.is(si_value, -0) ? "-0.00000 " : "0.00000 ") + si_unit;
  return (row.value < 0) === (si_value < 0);
}

function matchesReading(page: ResultTable, item: ResultRow, entry: ViewReading, data: ViewArray) {
  const { row } = entry;
  // Why: Derived combinations can have a different sign statement for each row.
  const shared = !row.basis_ref || row.basis_ref.ref_type === "load_case" ||
    data.combine === "separate" || data.combine === "state";
  if (!data.sign?.trim() || (shared && data.sign !== item.sign)) return false;

  // Why: Equal rounded numbers can come from different operands. The table keeps the stored value even in SI.
  const source = cell(page, item, "source_value");
  const amount = row.unit && source.slice(0, -row.unit.length - 1);
  if (!Object.is(row.value, item.value) || !amount?.trim() || !source.endsWith(" " + row.unit) ||
      !Object.is(Number(amount), row.value)) return false;

  const si = page.columns.some(([key]) => key === "si_unit");
  if (!matchesSI(entry)) return false;
  const axes = row.metadata?.coordinate_system;
  return (si ? entry.si_unit === cell(page, item, "si_unit") : row.unit === cell(page, item, "unit")) &&
    (si ? entry.si_shown : entry.shown) === displayed(page, item) &&
    (row.metadata?.location ?? "") === filterKey(page, item, "station") &&
    (row.metadata?.component ?? "") === filterKey(page, item, "component") &&
    (axes?.trim() ? axes : "unstated") === filterKey(page, item, "frame");
}

/** Resolve the published ordinal in the same solve, using the kind's declared place. */
export async function locateResult(session: Session, page: ResultTable, item: ResultRow,
  revision: number): Promise<Location | undefined> {
  if (item.value === null) return;
  const source = page.identity;
  const group = filterKey(page, item, "case");
  const colon = group.indexOf(":");
  if (group !== "unstated" && (colon <= 0 || colon === group.length - 1)) return;
  const basis: ResultBasis | undefined = group === "unstated" ? undefined :
    {ref_type: group.slice(0, colon), ref_id: group.slice(colon + 1)};
  const kind = filterKey(page, item, "kind");
  const args = {solve: source.solve, revision: source.revision, kind, basis: basis ?? {model:true}};
  const data = await session.send("read_view_array", JSON.stringify(args), {model: revision}) as ViewArray;
  if (!sameSource(data.identity, source) || data.current !== (revision === source.revision)) {
    throw Error("The drawing and table refer to different solves. Choose the result again.");
  }
  if (!["node", "support", "member", "connector"].includes(data.place)) return;
  const found = data.entries.filter(entry => entry.ordinal === item.ordinal);
  const row = found[0]?.row;
  if (found.length !== 1 || row.kind !== kind || row.entity_ref !== filterKey(page, item, "entity")
      || row.id !== filterKey(page, item, "id") || row.basis_ref?.ref_type !== basis?.ref_type
      || row.basis_ref?.ref_id !== basis?.ref_id) {
    throw Error("The selected reading is missing or ambiguous in the solved model.");
  }
  const bend = kind === "curved_bend_macro_element_review";
  const id = resultPlace(data.names,row.entity_ref,kind,row.metadata?.location);
  const record = data.names && Object.hasOwn(data.names, row.entity_ref) ? data.names[row.entity_ref].kind : undefined;
  const tableRecord = page.names && Object.hasOwn(page.names, row.entity_ref) ? page.names[row.entity_ref].kind : undefined;
  const member = data.place === "member" || data.place === "connector";
  const target = member ? record : data.place;
  if (member && record && !(components.has(record) || (data.place === "member" && record === "pipe"))) {
    throw Error("The drawing place and solved record disagree. Choose the result again.");
  }
  if (bend && (record !== "bend" || id !== filterKey(page, item, "station"))) {
    throw Error("The bend input and its member disagree in this solve.");
  }
  if (!target || !id || tablePlace(page,item)!==id || (record && record !== target)
      || (tableRecord && tableRecord !== target)) {
    throw Error("The drawing and table disagree. The selected reading has no matching record in this solve.");
  }
  const sources = item.sources ?? [];
  const refs = row.source_result_refs ?? [];
  if (refs.length !== sources.length || refs.some((id, i) => id !== sources[i]) ||
      ((data.place === "support" || sources.length > 0) && !matchesReading(page, item, found[0], data))) {
    throw Error("The drawing and table disagree about the selected reading or its sources. Choose the result again.");
  }
  const reading = {ordinal: item.ordinal, kind, quantity: data.quantity, value: displayed(page, item),
    station: filterKey(page, item, "station"), component: filterKey(page, item, "component"),
    frame: filterKey(page, item, "frame"), row};
  return {key: {kind: target, id}, source, basis, reading};
}
