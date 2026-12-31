import type {Change} from "../entry/types.js";
import {numeric} from "../entry/controls.js";
import {identityLabel, identityValue} from "../entry/recordOptions.js";
import {describeIdentity, field, number, text, type Records} from "./batchFormSupport.js";

export type NewIdentity = { id: string; label: string; provenance: string };
export type CopyIdentity = NewIdentity & { source_ref: string };
export type GeometryDraft = {
  action: "" | "split" | "translate" | "rotate" | "mirror" | "reconnect";
  pipeRefs: string[];
  mode: "" | "copy" | "in_place";
  coordinateSystem: string;
  fraction: string;
  newNode: NewIdentity;
  newPipe: NewIdentity;
  vector: { x: string; y: string; z: string; unit: string };
  direction: { x: string; y: string; z: string };
  angle: { value: string; unit: string };
  copyNodes: (CopyIdentity & {joinable: boolean})[];
  copyPipes: CopyIdentity[];
  joinSource: string;
  joinTarget: string;
  /** Reconnect (W-10): which end of the one source pipe moves. */
  reconnectEnd: "" | "from" | "to";
  /** Reconnect: an existing target node, unless `toNewPoint`. */
  targetNode: string;
  /** Reconnect to a new point: create_node (newNode identity at newPoint), then reconnect. */
  toNewPoint: boolean;
  pointUnit: string;
  newPoint: { x: string; y: string; z: string };
  /** Optional y_reference; all three blank keeps the pipe's own. */
  yReference: { x: string; y: string; z: string };
  /** Append delete_node for the node the pipe leaves (offered only when nothing else names it). */
  deleteOrphan: boolean;
};
export const emptyIdentity = (): NewIdentity => ({ id: "", label: "", provenance: "" });
export const emptyGeometryDraft = (): GeometryDraft => ({
  action: "", pipeRefs: [], mode: "", coordinateSystem: "", fraction: "",
  newNode: emptyIdentity(), newPipe: emptyIdentity(),
  vector: { x: "", y: "", z: "", unit: "" }, direction: { x: "", y: "", z: "" }, angle: { value: "", unit: "" },
  copyNodes: [], copyPipes: [], joinSource: "", joinTarget: "",
  reconnectEnd: "", targetNode: "", toNewPoint: false, pointUnit: "", newPoint: { x: "", y: "", z: "" },
  yReference: { x: "", y: "", z: "" }, deleteOrphan: false
});
function identity(value: NewIdentity, label: string): NewIdentity {
  return { id: text(value.id, `${label} ID`), label: value.label, provenance: value.provenance };
}
export function copyLabel(kind:string, id:string) {
  return `Copied ${kind.replaceAll("_"," ")} ${identityLabel(id)}`;
}
const members = ["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint","rigid","olet","instrument","cap","unclassified"];
export const sourceKinds = (action: GeometryDraft["action"]) =>
  ["translate", "rotate", "mirror"].includes(action) ? members : ["pipe"];

// Why: The same node can be named by several branches, a replaced pipe and a component end.
function copyNodes(model: Records, pipes: Records) {
  const list = (row: Records[number], key: string): readonly string[] => {
    const ids = row.fields[key]?.entered?.value;
    return Array.isArray(ids) ? ids : [];
  };
  const replaced = new Set(pipes.map(row => field(row,"replaces_span")).filter(Boolean));
  const rows = [...pipes, ...model.filter(row => replaced.has(row.id))];
  const owner = new Map(rows.map(row => [row.id,field(row,"replaces_span") || row.id]));
  const nodes = new Map<string,Set<string>>();
  const add = (node:string, id?:string) => {
    if (!node) return;
    if (!nodes.has(node)) nodes.set(node,new Set());
    if (id) nodes.get(node)!.add(owner.get(id)!);
  };
  const ends = new Map<string,Set<string>>();
  for (const row of rows) {
    for (const key of ["from_node","to_node","branch_node","run_node"]) add(field(row,key),row.id);
    for (const key of ["centre","tangent"]) add(field(row,key));
  }
  for (const row of model) {
    for (const id of [field(row,"closed_end"), ...list(row,"ends")]) {
      if (!id) continue;
      if (!ends.has(id)) ends.set(id,new Set());
      ends.get(id)!.add(row.id);
    }
  }
  const unowned = new Map<string,string>();
  for (const end of model.filter(row => row.kind === "end")) {
    const owners = ends.get(end.id) ?? new Set<string>();
    const element = field(end,"element");
    if (element) owners.add(element);
    const node = field(end,"node");
    if (!owners.size && node) unowned.set(end.id,node);
    for (const id of owners) if (owner.has(id)) add(node,id);
  }
  // Why: Only a member without a connection needs a terminal to locate it.
  const connected = new Set([...nodes.values()].flatMap(ids => [...ids]));
  const missing = new Set(rows.filter(row => !connected.has(owner.get(row.id)!)).map(row => row.id));
  const inferred: [string,string][] = [];
  for (const region of model.filter(row => row.kind === "pressure_region")) {
    const ids = list(region,"members");
    if (!ids.every(id => owner.has(id))) continue;
    for (const end of list(region,"terminals")) {
      const node = unowned.get(end);
      if (!node || ids.some(id => nodes.get(node)?.has(owner.get(id)!))) continue;
      for (const id of ids) if (missing.has(id)) inferred.push([node,id]);
    }
  }
  for (const [node,id] of inferred) add(node,id);
  return nodes;
}
export function selectedGeometry(model: Records, refs: string[], kinds = ["pipe"]) {
  if (!refs.length || new Set(refs).size !== refs.length) throw new Error("Select one or more distinct pipe runs.");
  const pipes = refs.map(ref => {
    const matches = model.filter(p => kinds.includes(p.kind) && p.id === ref);
    if (matches.length !== 1) throw new Error(`${kinds.length > 1 ? "Pipe or component" : "Pipe"} ${ref} no longer resolves uniquely.`);
    return matches[0];
  }).sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
  const connections = kinds.length > 1 ? copyNodes(model,pipes) : undefined;
  const ids = !connections
    ? [...new Set(pipes.flatMap(p => [field(p,"from_node"),field(p,"to_node")]))].sort()
    : [...connections.keys()].sort();
  const nodes = ids.map(id => {
    const matches = model.filter(n => n.kind === "node" && n.id === id);
    if (matches.length !== 1) throw new Error(`Endpoint ${id} no longer resolves uniquely.`);
    return matches[0];
  });
  const joinable = new Set(ids.filter(id => connections?.get(id)?.size === 1));
  return { nodes, pipe_segments: pipes, joinable };
}
export const RECONNECT_CHANGE_KIND = "reconnect_pipe_run";
/** The reconnect payload: the engine enforces every rule. */
export function reconnectPayload(model: Records, draft: GeometryDraft): Record<string, unknown> {
  if (draft.pipeRefs.length !== 1) throw new Error("Reconnect requires exactly one source pipe.");
  const [pipe] = selectedGeometry(model, draft.pipeRefs).pipe_segments;
  if (draft.reconnectEnd !== "from" && draft.reconnectEnd !== "to") throw new Error("Choose which end of the pipe moves (from or to).");
  if (!draft.toNewPoint && !draft.targetNode) throw new Error("Target node is required.");
  const target = draft.toNewPoint ? text(draft.newNode.id, "New node ID") : identityValue(draft.targetNode);
  if (draft.toNewPoint) {
    identity(draft.newNode, "New node");
    text(draft.pointUnit, "New point unit");
    for (const axis of ["x", "y", "z"] as const) number(draft.newPoint[axis], `New point ${axis.toUpperCase()}`);
  } else if (!model.some(n => n.kind === "node" && n.id === target)) throw new Error(`Target node ${target} is not a node of the model.`);
  const payload: Record<string, unknown> = { end: draft.reconnectEnd, previous: field(pipe,draft.reconnectEnd+"_node"), node: target };
  const y = draft.yReference;
  const entered = [y.x, y.y, y.z].filter(v => v.trim()).length;
  if (entered === 3) payload.local_y = [y.x, y.y, y.z].map(numeric);
  else if (entered !== 0) throw new Error("Enter all three y_reference components, or leave all three blank to keep the pipe's own.");
  return payload;
}
/** The node the reconnect leaves, when "Also delete node" can be offered:
 * no other pipe ends there and the engine's node-reference set (supports,
 * component nodes, region terminals, nodal primitive loads) names nothing. */
export function orphanCleanupNode(model: Records, draft: GeometryDraft): string | null {
  if (draft.action !== "reconnect" || draft.pipeRefs.length !== 1 || (draft.reconnectEnd !== "from" && draft.reconnectEnd !== "to")) return null;
  const pipe = model.find(p => p.kind === "pipe" && p.id === draft.pipeRefs[0]);
  if (!pipe) return null;
  const old = field(pipe,draft.reconnectEnd+"_node");
  if (!old) return null;
  const attached = model.some(row => row !== pipe && ["node","from_node","to_node","branch_node","run_node"]
    .some(key => field(row,key) === old));
  return attached ? null : old;
}

/** A new point, reconnect and optional deletion travel in the same checked change. */
export function buildReconnectBatch(model: Records, draft: GeometryDraft): Change[] {
  const connection = reconnectPayload(model, draft);
  const operations: Change[] = [];
  if (draft.toNewPoint) {
    const values = Object.fromEntries(Object.entries(draft.newPoint).map(([axis,value]) =>
      [axis,{value:numeric(value),unit:draft.pointUnit}]));
    operations.push({operation:"create_node",arguments:{target:draft.newNode.id,position:model.length,values}});
    describeIdentity(operations,"node",draft.newNode);
  }
  operations.push({operation:RECONNECT_CHANGE_KIND,arguments:{target:draft.pipeRefs[0],connection}});
  if (draft.deleteOrphan) {
    const orphan = orphanCleanupNode(model,draft);
    if (!orphan) throw Error("The old node is still in use.");
    operations.push({operation:"delete_node",arguments:{target:orphan}});
  }
  return operations;
}
export function geometryPayload(model: Records, draft: GeometryDraft): Record<string, unknown> {
  if (draft.action === "reconnect") return reconnectPayload(model, draft);
  const selected = selectedGeometry(model, draft.pipeRefs, sourceKinds(draft.action));
  if (draft.action === "split") {
    if (draft.pipeRefs.length !== 1) throw new Error("Split requires exactly one pipe run.");
    const fraction = number(draft.fraction, "Split fraction");
    if (fraction <= 0 || fraction >= 1) throw new Error("Split fraction must be strictly between 0 and 1.");
    return { fraction:numeric(draft.fraction), new_node: identity(draft.newNode, "New node").id, new_pipe: identity(draft.newPipe, "New pipe").id };
  }
  if (!["translate", "rotate", "mirror"].includes(draft.action)) throw new Error("Choose a geometry tool.");
  if (!["copy", "in_place"].includes(draft.mode)) throw new Error("Choose copy or in-place mode explicitly.");
  if (draft.coordinateSystem !== "global") throw new Error("Confirm the global coordinate system.");
  const vector = { x: numeric(draft.vector.x), y: numeric(draft.vector.y), z: numeric(draft.vector.z), unit: text(draft.vector.unit, "Length unit") };
  let transform: Record<string, unknown> = { kind: "translate", translation: vector };
  if (draft.action !== "translate") {
    const direction = { x: numeric(draft.direction.x), y: numeric(draft.direction.y), z: numeric(draft.direction.z) };
    if (Object.values(draft.direction).every(value => Number(value) === 0)) throw new Error("Axis or plane normal must be nonzero.");
    transform = draft.action === "rotate"
      ? { kind: "rotate", origin: vector, axis: direction, angle: { value: numeric(draft.angle.value), unit: text(draft.angle.unit, "Angle unit") } }
      : { kind: "mirror", origin: vector, normal: direction };
  }
  const payload: Record<string, unknown> = { mode: draft.mode, pipes: [...draft.pipeRefs], transform };
  if (draft.mode === "copy") {
    if (draft.joinSource) {
      if (!selected.joinable.has(draft.joinSource) ||
          model.filter(row => row.kind === "node" && row.id === draft.joinTarget).length !== 1) {
        throw Error("Choose the existing node to join.");
      }
      payload.join = {source:draft.joinSource,target:draft.joinTarget};
    }
    const map = (rows: CopyIdentity[], expected: Records) => {
      const copies = new Map(rows.map(row => [row.source_ref,row]));
      if (rows.length !== expected.length || expected.some(row => !copies.has(row.id))) {
        throw Error("A copy needs an explicit mapping for every source.");
      }
      return expected.map(({id,kind}) => {
        // Why: A join reuses an existing record, whose ID may be just U+FEFF.
        if (id === draft.joinSource) return [id,draft.joinTarget];
        const name = copies.get(id)!.id;
        if (!/\P{White_Space}/u.test(name)) throw Error(`${copyLabel(kind,id)} ID is required.`);
        if (draft.joinSource && name === draft.joinTarget) {
          throw Error(`${copyLabel(kind,id)} ID is required to differ from the join destination.`);
        }
        return [id,identityValue(name)];
      });
    };
    payload.identities = Object.fromEntries([
      ...map(draft.copyNodes,selected.nodes),
      ...map(draft.copyPipes,selected.pipe_segments),
    ]);
  }
  return payload;
}
export function buildGeometryBatch(model: Records, draft: GeometryDraft): Change[] {
  if (draft.action === "reconnect") return buildReconnectBatch(model, draft);
  const payload = geometryPayload(model, draft);
  const target = draft.pipeRefs[0];
  const operations: Change[] = [];
  if (draft.action === "split") {
    operations.push({operation:"split_pipe_run",arguments:{target,split:payload}});
    describeIdentity(operations,"node",draft.newNode);
    describeIdentity(operations,"pipe",draft.newPipe);
  } else {
    operations.push({operation:"transform_pipe_run",arguments:{target,run:payload}});
    if (draft.mode === "copy") {
      for (const node of draft.copyNodes) {
        if (node.source_ref !== draft.joinSource) describeIdentity(operations,"node",node);
      }
      for (const member of draft.copyPipes) {
        const kind = model.find(row => row.id === member.source_ref)!.kind;
        describeIdentity(operations,kind,member);
      }
    }
  }
  return operations;
}
