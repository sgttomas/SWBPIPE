import type { NativeRecord, SolvedView, ViewReading } from "@swbpipe/app";

export const supportStateKind = "nonlinear_support_active_set_state_code";
export const normalKind = "nonlinear_support_friction_normal_reaction_derived";
type Row = ViewReading["row"];
type Entry = Pick<ViewReading, "ordinal" | "row">;
type Law = { family: "rest" | "gap"; axis: string } |
  { family: "friction"; axis: string; normal: string; normalAxis: string; oneWay: boolean };

function translation(record: NativeRecord) {
  // Why: A directed support can also name a translation. That alone cannot identify its normal.
  if (record.fields.direction_x || record.fields.direction_y || record.fields.direction_z) return;
  const axes = record.fields.restraints?.entered?.value;
  return Array.isArray(axes) && axes.length === 1 && ["UX", "UY", "UZ"].includes(axes[0])
    ? String(axes[0]).toLowerCase() : undefined;
}

function law(record: NativeRecord, supports: Map<string, NativeRecord | undefined>): Law | undefined {
  const fields = record.fields;
  const family = fields.family?.entered?.value;
  const axis = translation(record);
  const sense = fields.sense?.entered?.value;
  if ((family === "rest" || family === "gap") && axis && (sense === "positive" || sense === "negative")) {
    return { family, axis };
  }
  if (family !== "friction" || !axis) return;
  const normal = fields.normal_support?.entered?.value;
  const node = fields.node?.entered?.value;
  if (typeof normal !== "string" || typeof node !== "string") return;
  const bearing = supports.get(normal);
  if (!bearing || bearing.fields.node?.entered?.value !== node) return;
  const normalAxis = translation(bearing);
  const type = bearing.fields.family?.entered?.value;
  const direction = bearing.fields.sense?.entered?.value;
  const oneWay = type === "rest" && (direction === "positive" || direction === "negative");
  if (!oneWay && !(type === "rest" && direction === "both") &&
      type !== "guide" && type !== "line_stop" && type !== "anchor") return;
  if (normalAxis && axis !== normalAxis) return { family, axis, normal, normalAxis, oneWay };
}

export function contactInventory(view: SolvedView) {
  const supports = new Map<string, NativeRecord | undefined>();
  const cases = new Map<string, { friction: boolean } | undefined>();
  const choices = new Map<string, Set<string>>();
  for (const record of view.document?.records ?? []) {
    const { kind, id, fields } = record;
    if (kind === "support") supports.set(id, supports.has(id) ? undefined : record);
    if (kind === "case") cases.set(id, cases.has(id) || fields.omit_lifted_in ? undefined :
      { friction: fields.friction_active?.entered?.value !== false });
    if (kind === "support_choice") {
      const basis = fields.case?.entered?.value;
      const target = fields.support?.entered?.value;
      if (typeof basis !== "string" || typeof target !== "string") continue;
      // Why: The selected state cannot establish whether a case override was applied.
      if (!choices.has(basis)) choices.set(basis, new Set());
      choices.get(basis)!.add(target);
    }
  }
  const laws = new Map<string, Law>();
  for (const [id, record] of supports) {
    const value = record && law(record, supports);
    if (value) laws.set(id, value);
  }
  return (id: string, basis: string) => {
    const selected = laws.get(id);
    const excluded = choices.get(basis);
    if (!selected || excluded?.has(id)) return;
    const load = cases.get(basis);
    if (!load) return;
    if (selected.family === "friction" && (!load.friction ||
        excluded?.has(selected.normal))) return;
    return selected;
  };
}

export function stateSelection(entity: string, law: Law) {
  if (law.family !== "friction") return { limit: 1, entities: [entity], kinds: [supportStateKind] };
  return { limit: law.oneWay ? 3 : 2, entities: [entity, law.normal], kinds: [supportStateKind, normalKind] };
}

function finalState(row: Row, code: number, axis: string, state: string) {
  const meta = row.metadata;
  const basis = meta?.basis;
  return row.kind === supportStateKind && row.unit === "state_code" && Object.is(row.value, code) &&
    meta?.location === axis && meta.component === "active_set_state_code" &&
    meta.coordinate_system === "solver_iteration" && meta.sign_convention === "0=inactive, 1=active, 2=sticking, 3=sliding" &&
    typeof basis === "string" && basis.split(/final_state\s*=/).length === 2 && basis.endsWith("; final_state=" + state);
}

export function contactState(law: Law, selected: Row, entries: readonly Entry[]) {
  if (law.family !== "friction") {
    if (finalState(selected, 0, law.axis, "inactive")) return law.family === "rest" ? "Lifted off" : "Open";
    if (finalState(selected, 1, law.axis, "active")) return law.family === "rest" ? "Resting" : "Closed";
    return;
  }

  // Why: A pad can hold without a tangential force. Check its own final state and the named bearing together.
  const normal = entries.find(e => e.row.kind === normalKind && e.row.entity_ref === selected.entity_ref)?.row;
  const axis = law.normalAxis;
  const expectedSign = law.oneWay
    ? "positive value is the named one-way or lift-off support's reaction in its bearing sense while that support is active, and +0 while it is inactive or would pull"
    : "positive value is the absolute support reaction at the named normal-source DOF";
  if (!normal || normal.unit !== "N" ||
      normal.metadata?.location !== axis || normal.metadata.coordinate_system !== "solver_iteration" ||
      normal.metadata.component !== "friction_normal_reaction_derived" ||
      normal.metadata.sign_convention !== expectedSign ||
      typeof normal.metadata.basis !== "string") return;
  const suffix = "; derived_support_reaction; source_ref=" + law.normal + "; source_dof=" + axis;
  const basis = normal.metadata.basis;
  if (!basis.endsWith(suffix) || /derived_support_reaction|source_(ref|dof)\s*=/.test(basis.slice(0, -suffix.length))) return;
  const inactive = finalState(selected, 0, law.axis, "inactive");
  // Why: A released bearing publishes +0 N. Any positive normal can carry friction, even with zero tangential force.
  const force = normal.value;
  if (force === null || !Number.isFinite(force) || (inactive ? !Object.is(force, 0) : force <= 0)) return;
  if (law.oneWay) {
    const bearing = entries.find(e => e.row.entity_ref === law.normal && e.row.kind === supportStateKind)?.row;
    // Why: A seated stop sharing a translation can be active at exactly zero load.
    if (!bearing || !(finalState(bearing, 1, axis, "active") ||
        (inactive && finalState(bearing, 0, axis, "inactive")))) return;
  }
  if (inactive) return "Out of contact";
  if (finalState(selected, 2, law.axis, "sticking")) return "Holding";
  if (finalState(selected, 3, law.axis, "sliding")) return "Sliding";
}
