// B5 (DEL-07-01 Design `split-and-slope-entry.md` §2): split one pipe into N equal parts in one
// atomic group of existing operations. Nothing here writes the model.
//
// Operations, for k = 1 … N−1 in order:
//   - `split_pipe_run` on the piece that still ends at the original end B (k = 1: the source
//     pipe), at fraction g_k = 1 / (N − k + 1). The applier places its node at
//     S_k = n_{k−1} + (B − n_{k−1}) · g_k (split.rs `join`).
//   - `set_field` Node `x|y|z` on the new node, for each component where S_k is not
//     bit-identical to the stated position P_k (the inspector's node position edit).
// The stated position is, per component, in binary64 with round to nearest:
//   P_k = A + (B − A) · (k / N)
// which is exactly what one existing split of the original pipe at fraction k / N would store.
// −0 becomes +0. Node k is never computed from node k−1, so rounding does not accumulate.
//
// Native validation owns the record shape, frame and attachment checks. Keep only
// the planned coordinates and operation arguments here, never a simulation of the model.
import {exactInteger, type TableRow} from "@swbpipe/tables";
import type {Change} from "../entry/types.js";
import {describeIdentity, field, type Records} from "./batchFormSupport.js";
import {AXES, normalizeZero, type Axis, type Convert, type Vec3} from "./directionArithmetic.js";

/** A bound on the batch size for one edit, not an engineering limit. */
export const MAX_PARTS = 100;
export const NUMBER_TOKEN = "{k}";

export type SplitPartsRequest = {
  pipeId: string;
  parts: string;
  nodeIdPattern: string;
  nodeLabelPattern: string;
  pipeIdPattern: string;
  pipeLabelPattern: string;
  provenance: string;
  firstNumber: string;
  step: string;
};
export const emptySplitPartsRequest = (pipeId = ""): SplitPartsRequest => ({
  pipeId, parts: "", nodeIdPattern: "", nodeLabelPattern: "", pipeIdPattern: "", pipeLabelPattern: "", provenance: "", firstNumber: "", step: ""
});

export type PlannedNode = { k: number; id: string; label: string; position: Vec3 };
export type PlannedPiece = { id: string; label: string; from: string; to: string };
export type PlannedCorrection = { node: string; axis: Axis; split: number; stated: number };
export type PlannedStep = {
  source: string;
  fraction: number;
  node: { id: string; label: string; provenance: string };
  pipe: { id: string; label: string; provenance: string };
  corrections: PlannedCorrection[];
};
export type SplitPartsPlan =
  | { ok: false; reason: string }
  | { ok: true; units: Record<Axis,string>; parts: number; nodes: PlannedNode[]; pieces: PlannedPiece[]; steps: PlannedStep[]; corrections: number };

function coordinate(node: TableRow, key: Axis) {
  const quantity = node.fields[key]?.entered?.value;
  if (typeof quantity !== "object" || !("unit" in quantity) || !Number.isFinite(quantity.value)) {
    throw Error(`Enter ${node.id} ${key.toUpperCase()} with its unit.`);
  }
  return quantity;
}

export async function positionIn(node: TableRow, units: string | Record<Axis,string>, convert: Convert): Promise<Vec3> {
  const [x,y,z] = await Promise.all(AXES.map(key => {
    const {value,unit} = coordinate(node,key);
    return convert(value,unit,typeof units === "string" ? units : units[key],"length");
  }));
  return {x,y,z};
}

function wholeNumber(text: string, label: string, min: number): number {
  try { return exactInteger(text,min,Number.MAX_SAFE_INTEGER); }
  catch { throw new Error(`${label} must be a whole number from ${min} to ${Number.MAX_SAFE_INTEGER}.`); }
}

/** Each pattern's `{k}` is replaced by first + (k − 1) · step. */
export function patternText(pattern: string, number: number): string {
  return pattern.trim().replaceAll(NUMBER_TOKEN, String(number));
}

/** The stated position of node k: A + (B − A) · (k / N) per component, −0 as +0. */
export function statedSplitPosition(a: Vec3, b: Vec3, k: number, parts: number): Vec3 {
  const t = k / parts;
  return { x: normalizeZero(a.x + (b.x - a.x) * t), y: normalizeZero(a.y + (b.y - a.y) * t), z: normalizeZero(a.z + (b.z - a.z) * t) };
}

/** What the applier's split stores: from + (to − from) · fraction per component (no −0 handling). */
export function appliedSplitPosition(from: Vec3, to: Vec3, fraction: number): Vec3 {
  return { x: from.x + (to.x - from.x) * fraction, y: from.y + (to.y - from.y) * fraction, z: from.z + (to.z - from.z) * fraction };
}

function requestIssue(request: SplitPartsRequest) {
  if (!request.pipeId) throw new Error("Choose the pipe to split.");
  const parts = wholeNumber(request.parts, "Number of parts", 2);
  if (parts > MAX_PARTS) throw new Error(`Split into at most ${MAX_PARTS} parts in one batch.`);
  for (const [pattern, label] of [[request.nodeIdPattern, "Node ID pattern"], [request.pipeIdPattern, "Pipe ID pattern"]] as const) {
    if (!pattern.includes(NUMBER_TOKEN)) throw new Error(`${label} must contain ${NUMBER_TOKEN}, which is replaced by each part's number.`);
  }
  if (!request.nodeLabelPattern.trim()) throw new Error("Node label pattern is required.");
  if (!request.pipeLabelPattern.trim()) throw new Error("Pipe label pattern is required.");
  if (!request.provenance.trim()) throw new Error("Provenance is required.");
  const first = wholeNumber(request.firstNumber, "First number", 0);
  const step = wholeNumber(request.step, "Number step", 1);
  return { parts, first, step };
}

/** The plan for a request on the current model, or the first reason it is refused. */
export async function planSplitIntoParts(model: Records, request: SplitPartsRequest, convert: Convert): Promise<SplitPartsPlan> {
  try {
    return await plan(model, request, convert);
  } catch (error) {
    return { ok: false, reason: error instanceof Error ? error.message : String(error) };
  }
}

async function plan(model: Records, request: SplitPartsRequest, convert: Convert): Promise<SplitPartsPlan> {
  const { parts, first, step } = requestIssue(request);
  const source = model.find(row => row.kind === "pipe" && row.id === request.pipeId);
  if (!source) throw Error(`Pipe ${request.pipeId} does not resolve to a pipe.`);
  const endpoint = (id: string) => {
    const node = model.find(row => row.kind === "node" && row.id === id);
    if (!node) throw Error(`Unknown endpoint ${id}.`);
    return node;
  };
  const fromId = field(source,"from_node");
  const toId = field(source,"to_node");
  const from = endpoint(fromId);
  const units = {x:coordinate(from,"x").unit, y:coordinate(from,"y").unit, z:coordinate(from,"z").unit};
  const a = await positionIn(from,units,convert);
  const b = await positionIn(endpoint(toId),units,convert);

  // Identities: valid, distinct, and new to the whole model.
  const taken = new Set(model.map(row => row.id));
  const identity = (pattern: string, labelPattern: string, k: number) => {
    const number = first + (k - 1) * step;
    if (!Number.isSafeInteger(number)) throw Error("The generated number is outside the exact integer range.");
    return { id: patternText(pattern, number), label: patternText(labelPattern, number), provenance: request.provenance };
  };
  const steps: PlannedStep[] = [];
  const identities: Array<{ node: PlannedStep["node"]; pipe: PlannedStep["pipe"] }> = [];
  for (let k = 1; k < parts; k++) {
    const node = identity(request.nodeIdPattern, request.nodeLabelPattern, k);
    const pipe = identity(request.pipeIdPattern, request.pipeLabelPattern, k);
    for (const id of [node.id, pipe.id]) {
      if (!id || id.trim() !== id) throw Error("Supply unpadded IDs.");
      if (taken.has(id)) throw new Error(`${id} is already used in the model or in this split.`);
      taken.add(id);
    }
    identities.push({ node, pipe });
  }

  let pieceId = source.id;
  let start = a;
  let startId = fromId;
  const nodes: PlannedNode[] = [];
  const pieces: PlannedPiece[] = [];
  let corrections = 0;
  for (let k = 1; k < parts; k++) {
    const fraction = 1 / (parts - k + 1);
    const split = appliedSplitPosition(start, b, fraction);
    if (!AXES.every((axis) => Number.isFinite(split[axis]))) throw new Error("A split coordinate would overflow.");
    const { node, pipe } = identities[k - 1];
    const stated = statedSplitPosition(a, b, k, parts);
    if ([start,b].some(point => AXES.every(axis => point[axis] === stated[axis]))) {
      throw Error(`The split at ${node.id} would leave a zero-length piece.`);
    }
    const stepCorrections: PlannedCorrection[] = AXES.filter((axis) => !Object.is(split[axis], stated[axis]))
      .map((axis) => ({ node: node.id, axis, split: split[axis], stated: stated[axis] }));
    corrections += stepCorrections.length;
    steps.push({ source:pieceId, fraction, node, pipe, corrections: stepCorrections });
    nodes.push({ k, id: node.id, label: node.label, position: stated });
    pieces.push({ id:pieceId, label: k === 1 ? field(source,"name") : identities[k-2].pipe.label, from: startId, to: node.id });
    pieceId = pipe.id;
    start = stated;
    startId = node.id;
  }
  pieces.push({ id:pieceId, label:identities[parts-2].pipe.label, from: startId, to: toId });
  return { ok: true, units, parts, nodes, pieces, steps, corrections };
}

export function buildSplitIntoPartsBatch(plan: SplitPartsPlan): Change[] {
  if (!plan.ok) throw Error(plan.reason);
  const operations: Change[] = [];
  for (const {source,fraction,node,pipe,corrections} of plan.steps) {
    operations.push({operation:"split_pipe_run",arguments:{
      target:source,split:{fraction,new_node:node.id,new_pipe:pipe.id},
    }});
    if (corrections.length) {
      const values = Object.fromEntries(corrections.map(({axis,stated}) =>
        [axis,{value:stated,unit:plan.units[axis]}]));
      operations.push({operation:"set_field",arguments:{target:node.id,record:"node",values}});
    }
    describeIdentity(operations,"node",node);
    describeIdentity(operations,"pipe",pipe);
  }
  return operations;
}
