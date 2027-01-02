import { useId, useState } from "react";
import type { SolvedView, ViewReading } from "@swbpipe/app";
import type { Session } from "../../session.js";
import type { ResultRow, ResultTable, Source } from "../result-export/csvTable.js";
import { sameSource } from "../result-export/csvProvenance.js";
import { cell, filterKey } from "../result-export/csvValues.js";
import { formatIdentity } from "../entry/recordOptions.js";
import { contactInventory, contactState, normalKind, stateSelection, supportStateKind } from "./contactState.js";

const component = "support_reaction_component_v2";
const finalReaction = "nonlinear_support_final_reaction";
type Props = { session: Session; page: ResultTable; item: ResultRow; revision: number };
type Publication = {
  identity: Source; current: boolean; offset: number; total: number;
  rows: readonly Pick<ViewReading, "ordinal" | "row">[];
};

async function read({ session, page, item, revision }: Props, entity: string, kind: string, basis: string) {
  const { solve, revision: solved } = page.identity;
  const job = { solve, revision: solved };
  const expected = { model: revision };
  const view = await session.send("read_solved_view", JSON.stringify(job), expected) as SolvedView;
  if (!sameSource(view, page.identity) || view.current !== (revision === solved)) return;
  const caseId = basis.slice("load_case:".length);
  const law = contactInventory(view)(entity, caseId);
  if (!law) return;
  const declaration = (id: string) => {
    const matches = view.quantities?.filter(q => q.kind === id &&
      q.basis?.ref_type === "load_case" && q.basis.ref_id === caseId);
    return matches?.length === 1 && matches[0].place === "support" ? matches[0] : undefined;
  };
  const state = declaration(supportStateKind);
  if (state?.combine !== "state" || state.axes !== "support" ||
      state.units.state_code?.dimension !== "dimensionless" ||
      state.sign !== "Zero means inactive, one active, two sticking and three sliding.") return;
  // Why: An entered normal and a bearing reaction can have the same value and unit.
  if (law.family === "friction") {
    const normal = declaration(normalKind);
    if (normal?.combine !== "separate" || normal.axes !== "support" ||
        normal.units.N?.dimension !== "force" || normal.section !== "not_applicable" ||
        normal.sign !== "Nonnegative bearing force from the named normal source used as the friction normal.") return;
  } else if (kind === normalKind) return;
  const selected = declaration(kind);
  const unit = cell(page,item,"unit") || cell(page,item,"si_unit");
  if (!selected?.sign || !Object.hasOwn(selected.units,unit)) return;
  const prefix = kind === finalReaction ? "Force along model " + law.axis[1].toUpperCase() + ". " : "";
  // Why: The native page may state the declared sign alone. The exact row below must still name the solved axis.
  if (item.sign !== selected.sign && item.sign !== prefix + selected.sign) return;
  if ((kind === component || kind === finalReaction) && (selected.axes !== "model" ||
      selected.units[unit].dimension !== (unit === "N" ? "force" : "moment") ||
      selected.combine !== (kind === component ? "signed_component" : "separate"))) return;

  // Why: The same zero force can occur with a holding pad or with no contact. Read its case outside the visible filter.
  const required = stateSelection(entity, law);
  const { entities, kinds } = required;
  const extra = kinds.includes(kind) ? 0 : entities.length * (kind === component ? 6 : 1);
  const query = {offset: 0, limit: required.limit + extra,
    filter: {case: basis, entities, kinds: extra ? [...kinds, kind] : kinds}};
  const raw = await session.send("read_result_page", JSON.stringify({...job, query}), expected) as Publication;
  if (!sameSource(raw.identity, page.identity) || raw.current !== view.current ||
      raw.offset !== 0 || raw.rows.length !== raw.total || raw.total > query.limit ||
      new Set(raw.rows.map(r => r.ordinal)).size !== raw.total ||
      raw.rows.some(({row,ordinal}) => !Number.isSafeInteger(ordinal) || ordinal < 0 ||
        !entities.includes(row.entity_ref) || !query.filter.kinds.includes(row.kind) ||
        row.basis_ref?.ref_type !== "load_case" || row.basis_ref.ref_id !== caseId || row.source_result_refs?.length)) return;
  const row = raw.rows.find(r => r.ordinal === item.ordinal)?.row;
  if (!row || row.kind !== kind || row.entity_ref !== entity || row.id !== filterKey(page,item,"id") ||
      !Object.is(row.value,item.value) || row.unit !== unit ||
      row.metadata?.location !== filterKey(page,item,"station") ||
      row.metadata.component !== filterKey(page,item,"component") ||
      row.metadata.coordinate_system !== filterKey(page,item,"frame")) return;
  if (kind === finalReaction && (row.metadata.location !== law.axis ||
      row.metadata.component !== finalReaction || row.metadata.coordinate_system !== "solver_iteration" || unit !== "N")) return;
  if (kind === component && (row.metadata.location !== "node" || row.metadata.coordinate_system !== "global" ||
      !/^[FM][xyz]$/.test(row.metadata.component) || unit !== (row.metadata.component.startsWith("F") ? "N" : "N*m"))) return;
  if (kind === supportStateKind && (cell(page,item,"value") !== row.value?.toFixed(5) ||
      cell(page,item,"source_value") !== row.value + " state_code")) return;
  const evidence = raw.rows.filter(r => kinds.includes(r.row.kind));
  const direct = evidence.filter(r => r.row.entity_ref === entity && r.row.kind === supportStateKind);
  if (evidence.length !== required.limit || direct.length !== 1 ||
      (kind === supportStateKind && direct[0].ordinal !== item.ordinal)) return;
  const word = contactState(law, direct[0].row, evidence);
  if (!word) return;
  if (kind === finalReaction) {
    // Why: The reaction repeats the final state and may append a share range. Zero alone cannot identify contact.
    const tags = row.metadata.basis.split("; ").filter(part => part.startsWith("final_state="));
    if (tags.length !== 1 || tags[0] !== direct[0].row.metadata?.basis.split("; ").at(-1)) return;
  }
  const support = view.document.records.find(r => r.kind === "support" && r.id === entity);
  const name = support?.fields.name?.entered?.value;
  const normal = law.family === "friction" ? formatIdentity(law.normal, []) + " · " + law.normalAxis.toUpperCase() : undefined;
  return {word, normal, label: typeof name === "string" && name.trim() ? name + " · " + entity : entity};
}

export function CaseSupport(props: Props) {
  const { session, page, item } = props;
  const id = useId();
  const [answer, setAnswer] = useState<Awaited<ReturnType<typeof read>> | null>();
  const [busy, setBusy] = useState(false);
  const entity = filterKey(page,item,"entity");
  const kind = filterKey(page,item,"kind");
  const basis = filterKey(page,item,"case");
  if (!session.offered.has("read_solved_view") || !session.offered.has("read_result_page") ||
      ![component, finalReaction, supportStateKind, normalKind].includes(kind) || item.value === null || item.sources.length ||
      !basis.startsWith("load_case:") || !page.names || !Object.hasOwn(page.names,entity) ||
      page.names[entity].kind !== "support") return null;
  async function show() {
    setBusy(true);
    const result = await read(props,entity,kind,basis).catch(() => undefined);
    setAnswer(result ?? null);
    setBusy(false);
  }
  return answer ? <>
    <span className="result-reading"><span id={id}>Solved support</span><output aria-labelledby={id}>{answer.label}</output></span>
    <span className="result-reading"><span id={id+"-state"}>Support state</span><output aria-labelledby={id+"-state"}>{answer.word}</output></span>
    {answer.normal && <span className="result-reading"><span id={id+"-normal"}>Normal source</span>
      <output aria-labelledby={id+"-normal"}>{answer.normal}</output></span>}
  </> : <>
    {answer === null && <span role="alert">No verified support state for this case.</span>}
    <button type="button" disabled={busy} onClick={show}>Show support state</button>
  </>;
}
