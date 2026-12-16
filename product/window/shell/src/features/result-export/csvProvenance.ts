import type { Job, Source } from "./csvTable.js";

export function belongsTo(source: Source, expected: Job) {
  return source.solve === expected.solve && source.revision === expected.revision && !!source.state.trim();
}

export function sameSource(left: Source, right: Source) {
  return belongsTo(left, right) && left.state === right.state;
}

export function resultAge(current: boolean, revision: number, openRevision?: number) {
  return current && revision === openRevision ? "Current revision" : "Earlier revision";
}
