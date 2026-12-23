// Why: Forces and moments have different units and need separate drawing scales.
import { statesFor, type StateName } from "./supportState.js";
import type { GeometryIndex, Vec3 } from "./geometry.js";
import { field } from "./geometry.js";
import { reactionKind, signedComponent, triple, type Sources, type VectorComponent } from "./arraySource.js";

export const REACTION_FORCE_MAX_DISPLAY_LENGTH = 0.9;
export const REACTION_MOMENT_MAX_DISPLAY_LENGTH = 0.9;
const SUPPORT_ON_PIPE = new Set([
  "support-on-pipe; positive global force and right-hand couple about attached node; force and moment norms remain separate",
  "support_on_pipe_positive_global_force_right_hand_couple_at_attachment_node",
]);
export const forceAxes = ["Fx", "Fy", "Fz"] as const;
export const momentAxes = ["Mx", "My", "Mz"] as const;

export type ReactionVector = Readonly<{
  supportId: string;
  nodeId: string;
  components: Vec3;
  direction: Vec3;
  displayLength: number;
}>;

type Participation = "locked" | "left_out" | "as_designed" | "unstated";
function declared(value:string):value is Exclude<Participation,"unstated"> {
  return ["locked","as_designed","left_out"].includes(value);
}

export type SupportReadings = Readonly<{
  node: string;
  participation: Participation;
  state?:StateName;
  components: ReadonlyMap<string, VectorComponent>;
}>;
export type ReactionOverlay = Readonly<{
  readings: ReadonlyMap<string, SupportReadings>;
  // Why: A zero vector has readings but no arrow.
  forces: ReadonlyMap<string, ReactionVector>;
  moments: ReadonlyMap<string, ReactionVector>;
}>;

function choices(source: Sources) {
  const states = new Map<string, Participation>();
  if (source.basis.ref_type !== "load_case") return states;
  for (const row of source.view.document.records) {
    if (row.kind !== "support_choice" || field(row, "case") !== source.basis.ref_id) continue;
    const id = field(row, "support");
    const behaviour = field(row, "behaviour");
    if (!id) continue;
    if (!behaviour) continue;
    if (states.has(id)) throw Error("Ambiguous support behaviour for " + id);
    if (declared(behaviour)) states.set(id, behaviour);
    else throw Error("Unknown support behaviour for " + id);
  }
  return states;
}

function vectors(readings: ReactionOverlay["readings"], axes: readonly string[], scale: number) {
  const complete = [];
  let longest = 0;
  for (const [supportId, { node, components, participation }] of readings) {
    if (participation === "left_out") continue;
    const vector = triple(axes.flatMap(key => components.get(key) ?? []));
    if (!vector) continue;
    const length = Math.hypot(vector.x, vector.y, vector.z);
    if (!Number.isFinite(length)) throw Error("Reaction outside the drawing range at " + supportId);
    longest = Math.max(longest, length);
    complete.push({ supportId, nodeId: node, components: vector, length });
  }
  const result = new Map<string, ReactionVector>();
  for (const { supportId, nodeId, components, length } of complete) {
    const { x, y, z } = components;
    result.set(supportId, {
      supportId, nodeId, components,
      direction: length === 0 ? components : { x: x / length, y: y / length, z: z / length },
      displayLength: longest === 0 ? 0 : scale * (length / longest),
    });
  }
  return result;
}

export function buildReactionOverlay(index: GeometryIndex, source: Sources): ReactionOverlay {
  const states = choices(source);
  const status=[...source.arrays].flatMap(([key,array])=>
    !key.startsWith("model:") && array.place==="support" && array.combine==="state" ? array.entries : []);
  const labels=statesFor(index,status);
  const readings = new Map<string, SupportReadings>();
  const groups = new Map<string, Map<string, VectorComponent>>();
  for (const { id, node } of index.supports) {
    const components = new Map<string, VectorComponent>();
    groups.set(id, components);
    const state=labels.get(id);
    const participation=states.get(id) ?? "unstated";
    readings.set(id, { node, participation, components, ...(state ? {state} : {}) });
  }
  const array = source.arrays.get(reactionKind);
  if (array) {
    if (array.place !== "support") throw Error("Expected support results at supports.");
    for (const entry of array.entries) {
      const { entity_ref: id, metadata } = entry.row;
      const components = groups.get(id);
      const key = metadata?.component;
      const invalid = "Expected one reading per model axis at support " + id;
      if (!components) throw Error(invalid);
      if (!key) throw Error(invalid);
      if (!/^[FM][xyz]$/.test(key) || components.has(key)) throw Error(invalid);
      if (states.get(id) === "left_out" && entry.si_value !== null) {
        throw Error("Unexpected reaction at omitted support " + id);
      }
      const signed = entry.si_unit === (key.startsWith("F") ? "N" : "N*m") &&
        signedComponent(source, array, entry, "recovered_from_assembled_support_law", sign => SUPPORT_ON_PIPE.has(sign));
      components.set(key, { key, reading: entry, signed });
    }
  }
  return {
    readings,
    forces: vectors(readings, forceAxes, REACTION_FORCE_MAX_DISPLAY_LENGTH),
    moments: vectors(readings, momentAxes, REACTION_MOMENT_MAX_DISPLAY_LENGTH),
  };
}
