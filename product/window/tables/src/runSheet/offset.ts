import { encode } from "./runSheetBatch.js";
import { axes, convertComponents, coordinatesOf, elements, number, type RunSheetHost, type Sheet, type Vec3 } from "./runSheetModel.js";
import type { Typed } from "./runSheetLedger.js";

export type Offset = {
  id: string;
  start: string;
  end: string;
  moving: Set<string>;
  current: Vec3;
};

function coordinates(sheet: Sheet) {
  const points = new Map(sheet.geometry.points.map(point => [point.id, point]));
  return (id: string) => {
    const point = points.get(id);
    if (!point) throw Error("Unknown node " + id + ".");
    return coordinatesOf(point);
  };
}

export function planOffset(sheet: Sheet, id: string): Offset {
  const selected = sheet.geometry.connections.find(row => row.id === id);
  if (!selected) throw Error("Missing connections for " + id + ".");
  const {from_node:start, to_node:end} = selected.nodes;
  if (!start || !end) throw Error("Complete both ends of " + id + " before changing its offset.");

  // Why: Removing this pipe from the native connections separates the fixed and moving sides even at a branch.
  const neighbours = new Map<string, Set<string>>();
  for (const row of sheet.geometry.connections) {
    if (row.id === id || !elements.has(row.kind)) continue;
    const ports = Object.values(row.nodes);
    for (const node of ports) {
      const adjacent = neighbours.get(node) ?? new Set<string>();
      for (const port of ports) adjacent.add(port);
      neighbours.set(node, adjacent);
    }
  }
  const moving = new Set([end]);
  for (const node of moving) {
    for (const neighbour of neighbours.get(node) ?? []) moving.add(neighbour);
  }
  if (moving.has(start)) throw Error("This pipe is in a loop. Its end cannot move independently of its start.");
  const point = coordinates(sheet);
  const a = point(start), b = point(end);
  return { id, start, end, moving, current: { x: b.x - a.x, y: b.y - a.y, z: b.z - a.z } };
}

function nodeEdit(host: RunSheetHost) {
  const choices = [...host.offered].filter(([, capability]) => {
    const {action, records} = (capability.operation || {}) as { action?: string; records?: { node?: string[] } };
    return action === "modify" && axes.every(axis => records?.node?.includes(axis));
  });
  if (choices.length !== 1) throw Error("Cannot identify the node coordinate command.");
  const [[operation]] = choices;
  return operation;
}

export async function changeOffset(host: RunSheetHost, sheet: Sheet, plan: Offset, input: Typed) {
  const operation = nodeEdit(host);
  const supplied = axes.filter(axis => input["d" + axis]?.trim());
  if (!supplied.length) throw Error("Enter at least one new offset.");
  if (!input.dunit) throw Error("Choose an offset unit.");
  const entered = supplied.map(id => ({id, value:number(input["d" + id], "Offset " + id.toUpperCase())}));
  const metres = await convertComponents(host, sheet.revision, entered, input.dunit);
  const changed = metres.filter(({axis,value}) => value !== plan.current[axis]);
  if (!changed.length) throw Error("The offset is unchanged.");

  const point = coordinates(sheet);
  const start = point(plan.start), end = point(plan.end);
  const next = { ...end };
  for (const {axis,value} of changed) {
    next[axis] = start[axis] + value;
    if (next[axis] === start[axis] && value !== 0) {
      throw Error("The new offset is below coordinate precision at " + plan.start + ".");
    }
  }
  if (axes.every(axis => start[axis] === next[axis])) throw Error("The offset must reach a distinct end point.");

  const original = { x: new Map<number,number>(), y: new Map<number,number>(), z: new Map<number,number>() };
  const changes = [...plan.moving].map(id => {
    const before = point(id);
    const values = Object.fromEntries(changed.map(({axis}) => {
      // Why: Subtracting a distant coordinate and adding it back can lose the new offset.
      const value = before[axis] === end[axis] ? next[axis] : before[axis] + (next[axis] - end[axis]);
      if (!Number.isFinite(value) || value === before[axis]) {
        throw Error("The new coordinate of " + id + " is outside the numeric range.");
      }
      const previous = original[axis].get(value);
      if (previous !== undefined && previous !== before[axis]) {
        throw Error("This offset would lose coordinate precision at " + id + ".");
      }
      original[axis].set(value, before[axis]);
      return [axis, { value, unit: "m" }];
    }));
    return { id, operation, arguments: { target: id, record: "node", values } };
  });
  await host.send("apply_changes", encode({ changes }), { model: sheet.revision });
  return { kind: "pipe", id: plan.id };
}
