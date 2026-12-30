import type {EntryProps} from "../entry/types.js";
import {identityLabel} from "../entry/recordOptions.js";
import {field, type Records} from "./batchFormSupport.js";
import {buildReconnectBatch, emptyGeometryDraft} from "./geometryDraft.js";

/** On demand only. An example is never a preview or a draft. */
export const RECONNECT_EXAMPLE_CANDIDATE_CAP = 32;

/** Deterministic candidates: pipes by id, `to` then `from`, targets by node id. */
export function reconnectCandidates(model: Records): Array<{ pipe: string; end: "from" | "to"; target: string }> {
  const pipes = model.filter(row => row.kind === "pipe").sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  const nodes = model.filter(n => n.kind === "node").map((n) => n.id).sort();
  const out: Array<{ pipe: string; end: "from" | "to"; target: string }> = [];
  for (const pipe of pipes) {
    for (const end of ["to", "from"] as const) {
      for (const target of nodes) {
        if (target === field(pipe,"from_node") || target === field(pipe,"to_node")) continue;
        out.push({ pipe: pipe.id, end, target });
        if (out.length === RECONNECT_EXAMPLE_CANDIDATE_CAP) return out;
      }
    }
  }
  return out;
}

export async function reconnectOperationExample({records,read}: EntryProps) {
  const candidates = reconnectCandidates(records);
  for (const candidate of candidates) {
    const draft = { ...emptyGeometryDraft(), action: "reconnect" as const, pipeRefs: [candidate.pipe], reconnectEnd: candidate.end, targetNode: candidate.target };
    try {
      const changes = buildReconnectBatch(records, draft).map(op => ({...op,id:"example"}));
      await read("check_changes", {changes});
      return `Example only · Move the ${candidate.end} end of ${identityLabel(candidate.pipe)} to ${identityLabel(candidate.target)}.`;
    } catch {
      // Why: A blocked attachment rules out this candidate but other pipes may still be eligible.
    }
  }
  return `No verified reconnect example among ${candidates.length} candidates.`;
}
