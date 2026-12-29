import { resultPlace, type ResultBasis, type ViewArray, type ViewReading } from "@swbpipe/app";
import type { Session } from "../../session.js";
import type { Location } from "../workspace/modelSelection.js";
import type { ResultRow, ResultTable } from "../result-export/csvTable.js";
import { sameSource } from "../result-export/csvProvenance.js";
import { cell, displayed, filterKey } from "../result-export/csvValues.js";

export function tablePlace(page:ResultTable, item:ResultRow) {
  return resultPlace(page.names,filterKey(page,item,"entity"),filterKey(page,item,"kind"),filterKey(page,item,"station"));
}

function matchesReading(page: ResultTable, item: ResultRow, entry: ViewReading, sign: ViewArray["sign"]) {
  const { row } = entry;
  // Why: Combination rows can have different sign conventions from the group.
  if ((!row.basis_ref || row.basis_ref.ref_type === "load_case") && sign !== item.sign) return false;

  // Why: Equal rounded numbers can come from different operands. The table keeps the stored value even in SI.
  const source = cell(page, item, "source_value");
  const amount = row.unit && source.slice(0, -row.unit.length - 1);
  if (!Object.is(row.value, item.value) || !amount?.trim() || !source.endsWith(" " + row.unit) ||
      !Object.is(Number(amount), row.value)) return false;

  const si = page.columns.some(([key]) => key === "si_unit");
  // Why: Positive unit scales preserve sign, but a nonzero value can underflow to zero.
  if (si && (!Number.isFinite(entry.si_value) ||
      (row.value && entry.si_value && (row.value < 0) !== (entry.si_value < 0)) ||
      ((entry.si_unit === row.unit || row.value === 0) && !Object.is(entry.si_value, row.value)))) return false;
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
  const sources = item.sources ?? [];
  const refs = row.source_result_refs ?? [];
  const supportScalar = kind === "support_reaction_along_direction_v1" ||
    kind === "support_reaction_force_magnitude_v2" || kind === "support_reaction_moment_magnitude_v2";
  if ((supportScalar && data.place !== "support") ||
      refs.length !== sources.length || refs.some((id, i) => id !== sources[i])) {
    throw Error("The drawing and table disagree about the selected reading or its sources. Choose the result again.");
  }
  if (kind === "support_reaction_component_v2") {
    const entry = found[0];
    const si = page.columns.some(([key]) => key === "si_unit");
    const axes = row.metadata?.coordinate_system;
    const frame = axes?.trim() ? axes : "unstated";
    const unitsMatch = si
      ? entry.si_unit === cell(page, item, "si_unit") && cell(page, item, "source_value").endsWith(" " + row.unit)
        && (entry.si_unit !== row.unit || Object.is(entry.si_value, row.value))
      : row.unit === cell(page, item, "unit");
    // Why: A combination's array describes the group, while its table can give each row a distinct sign convention.
    if (data.place !== "support" || !Object.is(row.value, item.value) || !unitsMatch
        || (si ? entry.si_shown : entry.shown) !== displayed(page, item)
        || (row.metadata?.component ?? "") !== filterKey(page, item, "component")
        || frame !== filterKey(page, item, "frame")
        || (row.metadata?.location ?? "") !== filterKey(page, item, "station")
        || ((!basis || basis.ref_type === "load_case") && data.sign !== item.sign)) {
      throw Error("The support reading and the solved table disagree. Choose the result again.");
    }
  } else if ((supportScalar || (data.place !== "support" && sources.length > 0)) &&
      !matchesReading(page, item, found[0], data.sign)) {
    throw Error("The drawing and table disagree about the selected reading or its sources. Choose the result again.");
  }
  const bend = kind === "curved_bend_macro_element_review";
  const id = resultPlace(data.names,row.entity_ref,kind,row.metadata?.location);
  const record = data.names && Object.hasOwn(data.names, row.entity_ref) ? data.names[row.entity_ref].kind : undefined;
  const tableRecord = page.names && Object.hasOwn(page.names, row.entity_ref) ? page.names[row.entity_ref].kind : undefined;
  const target = data.place === "member" || data.place === "connector" ? record : data.place;
  if (bend && (record !== "bend" || id !== filterKey(page, item, "station"))) {
    throw Error("The bend input and its member disagree in this solve.");
  }
  if (!target || !id || tablePlace(page,item)!==id || (record && record !== target)
      || (tableRecord && tableRecord !== target)) {
    throw Error("The selected reading has no matching record in this solve.");
  }
  const reading = {ordinal: item.ordinal, kind, quantity: data.quantity, value: displayed(page, item),
    station: filterKey(page, item, "station"), component: filterKey(page, item, "component"),
    frame: filterKey(page, item, "frame"), row};
  return {key: {kind: target, id}, source, basis, reading};
}
