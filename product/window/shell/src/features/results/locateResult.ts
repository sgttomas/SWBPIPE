import { resultPlace, type ResultBasis, type ViewArray } from "@swbpipe/app";
import type { Session } from "../../session.js";
import type { Location } from "../workspace/modelSelection.js";
import type { ResultRow, ResultTable } from "../result-export/csvTable.js";
import { sameSource } from "../result-export/csvProvenance.js";
import { displayed, filterKey } from "../result-export/csvValues.js";

export function tablePlace(page:ResultTable, item:ResultRow) {
  return resultPlace(page.names,filterKey(page,item,"entity"),filterKey(page,item,"kind"),filterKey(page,item,"station"));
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
  if (kind === "support_reaction_component_v2") {
    const shown = page.columns.some(([key]) => key === "si_unit") ? found[0].si_shown : found[0].shown;
    // Why: A combination's array describes the group, while its table can give each row a distinct sign convention.
    if (data.place !== "support" || row.value !== item.value || shown !== displayed(page, item)
        || row.metadata?.component !== filterKey(page, item, "component")
        || row.metadata?.coordinate_system !== filterKey(page, item, "frame")
        || row.metadata?.location !== filterKey(page, item, "station")
        || (basis?.ref_type === "load_case" && data.sign !== item.sign)) {
      throw Error("The support reading and the solved table disagree. Choose the result again.");
    }
  }
  const bend = kind === "curved_bend_macro_element_review";
  const id = resultPlace(data.names,row.entity_ref,kind,row.metadata?.location);
  const record = data.names && Object.hasOwn(data.names, row.entity_ref) ? data.names[row.entity_ref].kind : undefined;
  const target = data.place === "member" || data.place === "connector" ? record : data.place;
  if (bend && (record !== "bend" || id !== filterKey(page, item, "station"))) {
    throw Error("The bend input and its member disagree in this solve.");
  }
  if (!target || !id || tablePlace(page,item)!==id || (record && record !== target)) {
    throw Error("The selected reading has no matching record in this solve.");
  }
  const reading = {ordinal: item.ordinal, kind, quantity: data.quantity, value: displayed(page, item),
    station: filterKey(page, item, "station"), component: filterKey(page, item, "component"),
    frame: filterKey(page, item, "frame"), row};
  return {key: {kind: target, id}, source, basis, reading};
}
