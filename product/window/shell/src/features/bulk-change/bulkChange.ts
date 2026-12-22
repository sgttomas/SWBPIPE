// B2 (DEL-07-02 Design `bulk-change.md`): bulk change and replace over a selection. A plan
// reads the selection in the change's own family and sorts every entity it reaches into
// affected, unchanged, not matched and refused. The batch holds one existing operation per
// affected entity. References and origins stay with the native records.
import type {SelectionKey as EntityRef} from "@swbpipe/app";
import {routes, type TableRow} from "@swbpipe/tables";
import type {EntryProps, Change} from "../entry/types.js";
import {numeric} from "../entry/encoding.js";
import {field,type Records} from "../geometry-tools/batchFormSupport.js";
import {families} from "../model-tree/supportFamilyDraft.js";
import {assignConditionSetIntent} from "../condition-sets/conditionSetIntents.js";

export const DOFS = ["UX", "UY", "UZ", "RX", "RY", "RZ"] as const;
export type Dof = typeof DOFS[number];

export const SUPPORT_FAMILIES = families;
/** The kinds a bulk replacement writes: none needs stiffness, hanger or nonlinear data. */
export const TARGET_SUPPORT_FAMILIES = ["anchor", "guide", "line_stop", "rest"] as const;
export type TargetSupportFamily = typeof TARGET_SUPPORT_FAMILIES[number];

export function familyLabel(family: string): string {
  return family ? family.replaceAll("_", " ") : "no kind recorded";
}

export type BulkChangeRequest =
  | { kind: "section"; sectionId: string }
  | { kind: "material"; materialId: string }
  | { kind: "support-kind"; fromFamily: string; toFamily: string; sense?: string; restraints: "keep" | readonly Dof[] }
  | { kind: "support-remove"; family: string }
  | { kind: "bend-radius"; value: string; unit: string }
  | { kind: "tag"; tag: string }
  /** Clearing removes only the assignment of this condition to each selected pipe. */
  | { kind: "condition-set"; setId: string; clear?: boolean };
export type BulkChangeKind = BulkChangeRequest["kind"];

export const BULK_CHANGE_LABELS: Record<BulkChangeKind, string> = {
  section: "Assign a shared section",
  material: "Reassign the material",
  "support-kind": "Replace a support kind",
  "support-remove": "Remove a support kind",
  "bend-radius": "Set the bend radius",
  tag: "Add a tag",
  "condition-set": "Assign condition set"
};

export type PlanEntry = { ref: EntityRef; before: string; after: string };
export type ReasonEntry = { ref: EntityRef; reason: string };
export type BulkChangePlan = {
  requestError: string | null;
  affected: PlanEntry[];
  unchanged: ReasonEntry[];
  notMatched: ReasonEntry[];
  refused: ReasonEntry[];
};

const key = (ref: EntityRef) => `${ref.kind}\u0000${ref.id}`;
function list(row: TableRow, name: string): readonly string[] {
  const value = row.fields[name]?.entered?.value;
  return Array.isArray(value) ? value : [];
}
function storedFamily(support: TableRow): string {
  return field(support,"family");
}
function isRealizedBend(component: TableRow) {
  return component.fields.flexibility_in_plane?.entered || component.fields.flexibility_out_of_plane?.entered;
}

/** Entities reached once each, in selection order. */
class Reach {
  private readonly seen = new Set<string>();
  readonly refs: EntityRef[] = [];
  add(ref: EntityRef) {
    if (this.seen.has(key(ref))) return;
    this.seen.add(key(ref));
    this.refs.push(ref);
  }
}

function pipeOf(model: Records, id: string): TableRow | undefined {
  return model.find((pipe) => pipe.kind === "pipe" && pipe.id === id);
}

/** Nodes in scope: the selected nodes and both end nodes of the selected pipes, in order. */
function scopeNodes(model: Records, scope: readonly EntityRef[]): string[] {
  const nodes: string[] = [];
  const add = (id: string) => { if (!nodes.includes(id)) nodes.push(id); };
  for (const ref of scope) {
    if (ref.kind === "node") add(ref.id);
    if (ref.kind === "pipe") {
      const pipe = pipeOf(model, ref.id);
      if (pipe) { add(field(pipe,"from_node")); add(field(pipe,"to_node")); }
    }
  }
  return nodes;
}

function refusedTypes(scope: readonly EntityRef[], accepted: readonly EntityRef["kind"][], what: string): ReasonEntry[] {
  return scope.filter((ref) => !accepted.includes(ref.kind)).map((ref) => ({ ref, reason: `${what}; ${ref.kind} ${ref.id} is not one.` }));
}

function missing(ref: EntityRef): ReasonEntry {
  return { ref, reason: `${ref.kind} ${ref.id} is not in the current model.` };
}

function tagError(tag: string): string | null {
  if (!tag.trim()) return "Enter a tag.";
  if (tag !== tag.trim()) return "A tag has no leading or trailing spaces.";
  if (tag.length > 64) return "A tag is at most 64 characters.";
  return null;
}

function radiusError(value: string, unit: string): string | null {
  const number = Number(value.trim());
  if (!value.trim() || !Number.isFinite(number) || number <= 0) return "Enter a finite positive bend radius.";
  if (!unit.trim()) return "Enter the radius unit.";
  return null;
}

function restraintText(restraints: readonly string[]): string {
  return restraints.length ? restraints.join(", ") : "none";
}

function supportSummary(family: string, restraints: readonly string[]): string {
  return `${familyLabel(family)}; restraints ${restraintText(restraints)}`;
}

/** The same degrees of freedom, whatever their order or spelling (UX, Ux, ux). */
function sameSet(a: readonly string[], b: readonly string[]): boolean {
  const left = new Set(a.map((dof) => dof.toUpperCase()));
  const right = new Set(b.map((dof) => dof.toUpperCase()));
  return left.size === right.size && [...left].every((dof) => right.has(dof));
}

const utf8 = new TextEncoder();
function compareBytes(a: string, b: string): number {
  const left = utf8.encode(a);
  const right = utf8.encode(b);
  for (let index = 0; index < Math.min(left.length, right.length); index += 1) {
    if (left[index] !== right[index]) return left[index] - right[index];
  }
  return left.length - right.length;
}
function sortedUniqueByBytes(items: readonly string[]): string[] {
  return [...items].sort(compareBytes).filter((item, index, sorted) => index === 0 || item !== sorted[index - 1]);
}

export function supportDeleteReferences(model: Records, supportId: string): string[] {
  const loadIds = model.filter(row => field(row,"support") === supportId).map(row => row.id);
  const normals = model.filter(row => field(row,"normal_support") === supportId).map(row => row.id);
  return [...sortedUniqueByBytes(loadIds),...normals];
}

function assignment(model: Records, element: string, condition: string) {
  return model.find(row => row.kind === "operating_values" &&
    field(row,"element") === element && field(row,"condition") === condition);
}

/** The change's plan over the scope. Pure: it reads the model and writes nothing. */
export function planBulkChange(model: Records, scope: readonly EntityRef[], request: BulkChangeRequest, offered:EntryProps["offered"]): BulkChangePlan {
  const plan: BulkChangePlan = { requestError: null, affected: [], unchanged: [], notMatched: [], refused: [] };
  switch (request.kind) {
    case "section":
    case "material": {
      const isSection = request.kind === "section";
      const chosen = isSection ? request.sectionId : request.materialId;
      if (isSection) {
        const section = model.find((item) => item.kind === "section" && item.id === chosen);
        if (!section) plan.requestError = "Choose a shared section.";
      } else if (!model.some((item) => item.kind === "material" && item.id === chosen)) {
        plan.requestError = "Choose a material.";
      }
      plan.refused.push(...refusedTypes(scope, ["pipe"], isSection ? "A section is assigned to pipes only" : "A material is assigned to pipes only"));
      for (const ref of scope.filter((item) => item.kind === "pipe")) {
        const pipe = pipeOf(model, ref.id);
        if (!pipe) { plan.refused.push(missing(ref)); continue; }
        const current = field(pipe,request.kind);
        if (current === chosen) plan.unchanged.push({ ref, reason: isSection ? `Already bound to ${chosen}.` : `Already uses ${chosen}.` });
        else plan.affected.push({ ref, before: current || "not entered", after: chosen });
      }
      return plan;
    }
    case "support-kind":
    case "support-remove": {
      const replace = request.kind === "support-kind";
      const fromFamily = replace ? request.fromFamily : request.family;
      if (!fromFamily) plan.requestError = "Choose the support kind to match.";
      if (replace) {
        if (!TARGET_SUPPORT_FAMILIES.includes(request.toFamily as TargetSupportFamily)) plan.requestError = "Choose the kind to write.";
        else if (request.toFamily === "rest" && !request.sense) plan.requestError = "Choose how the rest acts.";
        else if (request.restraints !== "keep" && request.restraints.length === 0) plan.requestError = "Tick the restraints to write; none are inferred from the kind.";
      }
      plan.refused.push(...refusedTypes(scope, ["support", "node", "pipe"], "A support change acts on supports, and on the supports at selected nodes and pipe ends"));
      const reach = new Reach();
      for (const ref of scope) if (ref.kind === "support") reach.add(ref);
      const nodes = scopeNodes(model, scope);
      for (const node of nodes) for (const support of model) if (support.kind === "support" && field(support,"node") === node) reach.add({ kind: "support", id: support.id });
      for (const ref of reach.refs) {
        const support = model.find((item) => item.kind === "support" && item.id === ref.id);
        if (!support) { plan.refused.push(missing(ref)); continue; }
        const family = storedFamily(support);
        if (family !== fromFamily) { plan.notMatched.push({ ref, reason: `Its kind is ${familyLabel(family)}.` }); continue; }
        if (support.fields.boundary_association?.entered) {
          plan.refused.push({ ref, reason: `Support ${support.id} is an equipment boundary; change it in Boundary authoring.` });
          continue;
        }
        if (!replace) {
          const references = supportDeleteReferences(model, support.id);
          if (references.length) { plan.refused.push({ ref, reason: `Support ${support.id} is still referenced by ${references.join(", ")}; delete or retarget them first.` }); continue; }
          plan.affected.push({ ref, before: supportSummary(family, list(support,"restraints")), after: "removed" });
          continue;
        }
        const carried = ["spring_stiffness","rotational_stiffness","hanger_type","snubber_stiffness","gap","friction_coefficient",
          "reference_load","normal_support","movement_limit","constant_load","installed_load","stiffness_axis","hardware"]
          .filter(key => support.fields[key]?.entered);
        if (carried.length) {
          plan.refused.push({ ref, reason: `Support ${support.id} carries ${carried.join(", ")} data that a kind replacement would discard; change it in Support configuration.` });
          continue;
        }
        const restraints = request.restraints === "keep" ? list(support,"restraints") : [...request.restraints];
        if (family === request.toFamily && (family !== "rest" || request.sense === field(support,"sense"))
            && sameSet(restraints, list(support,"restraints"))) {
          plan.unchanged.push({ ref, reason: `Already ${familyLabel(family)} with these restraints.` });
          continue;
        }
        plan.affected.push({ ref, before: supportSummary(family, list(support,"restraints")), after: supportSummary(request.toFamily, restraints) + (request.toFamily === "rest" ? " · "+request.sense : "") });
      }
      return plan;
    }
    case "bend-radius": {
      plan.requestError = radiusError(request.value, request.unit);
      plan.refused.push(...refusedTypes(scope, ["bend", "node", "pipe"], "A bend radius is set on components, and on the components at selected nodes and pipe ends"));
      const reach = new Reach();
      for (const ref of scope) if (ref.kind === "bend") reach.add(ref);
      const nodes = scopeNodes(model, scope);
      for (const component of model.filter(row => row.kind === "bend")) {
        if (nodes.includes(field(component,"from_node")) || nodes.includes(field(component,"to_node"))) {
          reach.add({kind:"bend",id:component.id});
        }
      }
      const entered = Number(request.value.trim());
      for (const ref of reach.refs) {
        const component = model.find((item) => item.kind === "bend" && item.id === ref.id);
        if (!component) { plan.refused.push(missing(ref)); continue; }
        if (isRealizedBend(component)) {
          plan.refused.push({ ref, reason: `${component.id} is a realized bend; its radius forms the arc, so change it in the inspector.` });
          continue;
        }
        const raw = component.fields.radius?.entered?.value;
        const current = typeof raw === "object" && "unit" in raw ? raw : undefined;
        if (current && current.value === entered && current.unit === request.unit.trim()) {
          plan.unchanged.push({ ref, reason: `Already ${current.value} ${current.unit}.` });
          continue;
        }
        plan.affected.push({ ref, before: current ? `${current.value} ${current.unit}` : "not entered", after: `${entered} ${request.unit.trim()}` });
      }
      return plan;
    }
    case "condition-set": {
      if (!model.some((set) => set.kind === "condition" && set.id === request.setId)) plan.requestError = "Choose a condition set.";
      plan.refused.push(...refusedTypes(scope, ["pipe"], "A condition set is assigned to pipes only"));
      for (const ref of scope.filter((item) => item.kind === "pipe")) {
        const pipe = pipeOf(model, ref.id);
        if (!pipe) { plan.refused.push(missing(ref)); continue; }
        const current = assignment(model,ref.id,request.setId);
        if (request.clear && !current) plan.unchanged.push({ref,reason:"No matching assignment."});
        else if (!request.clear && current) plan.unchanged.push({ref,reason:`Already assigned ${request.setId}.`});
        else plan.affected.push({ref,before:current?.id ?? "not assigned",after:request.clear ? "removed" : request.setId});
      }
      return plan;
    }
    case "tag": {
      plan.requestError = tagError(request.tag);
      for (const ref of scope) {
        if (!routes(offered,ref.kind).fields.has("tags")) {
          plan.refused.push({ref,reason:`No editable tags on ${ref.kind}.`}); continue;
        }
        const record = model.find(row => row.id === ref.id && row.kind === ref.kind);
        if (!record) { plan.refused.push(missing(ref)); continue; }
        const tags = list(record,"tags");
        if (tags.includes(request.tag)) { plan.unchanged.push({ ref, reason: `Already tagged ${request.tag}.` }); continue; }
        plan.affected.push({ ref, before: tags.length ? tags.join(", ") : "no tags", after: [...tags, request.tag].join(", ") });
      }
      return plan;
    }
  }
}

/** Why the plan cannot be applied, or null when it can. */
export function planBlockedReason(plan: BulkChangePlan): string | null {
  if (plan.requestError) return plan.requestError;
  if (plan.refused.length) return `${plan.refused.length} ${plan.refused.length === 1 ? "entity is" : "entities are"} refused; narrow the selection or change the request. Nothing is applied while any entity is refused.`;
  if (!plan.affected.length) return "No entity in the selection would change.";
  return null;
}

export function buildBulkChangeBatch({records,offered}: EntryProps, scope: readonly EntityRef[], request: BulkChangeRequest, data: FormData): Change[] {
  const plan = planBulkChange(records,scope,request,offered);
  const blocked = planBlockedReason(plan);
  if (blocked) throw Error(blocked);
  return plan.affected.map(({ref},index) => {
    const target = ref.id;
    switch (request.kind) {
      case "section": return {operation:"assign_section",arguments:{target,section:request.sectionId}};
      case "material": return {operation:"set_field",arguments:{target,record:"pipe",values:{material:request.materialId}}};
      case "support-kind": {
        const values = {
          family:request.toFamily,
          ...(request.toFamily === "rest" ? {sense:request.sense} : {}),
          ...(request.restraints === "keep" ? {} : {restraints:request.restraints}),
        };
        return {operation:"update_support",arguments:{target,record:"support",values}};
      }
      case "support-remove": return {operation:"delete_support",arguments:{target}};
      case "bend-radius": return {operation:"set_field",arguments:{target,record:"bend",
        values:{radius:{value:numeric(request.value),unit:request.unit}}}};
      case "tag": {
        const route = routes(offered,ref.kind).fields.get("tags")!;
        const tags = list(records.find(row => row.id === target)!,"tags");
        return {operation:route.command,arguments:{
          target,...(route.action === "modify" ? {record:ref.kind} : {}),values:{tags:[...tags,request.tag]},
        }};
      }
      case "condition-set": {
        if (request.clear) return {operation:"assign_condition_set",
          arguments:{target:assignment(records,target,request.setId)!.id}};
        const entry = new window.FormData();
        for (const key of ["temperature","temperatureUnit","pressure","pressureUnit","contents_name","contents_density","contents_densityUnit"]) {
          if (data.has(key)) entry.set(key,String(data.get(key)));
        }
        entry.set("element",target);
        entry.set("condition",request.setId);
        entry.set("assignment",String(data.get("assignment-"+index) ?? ""));
        return assignConditionSetIntent(entry,records.length+index);
      }
    }
  });
}
