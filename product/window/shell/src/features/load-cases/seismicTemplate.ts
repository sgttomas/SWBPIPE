// The three-axis static seismic template starts from four user-chosen
// complete states. It creates three algebraic differences and one unsigned
// combination. Nothing here creates loads or supplies gravity or factors.
import type {TableRow} from "@swbpipe/tables";
import type {Change} from "../entry/types.js";
import {createCombinationIntent, buildCreateCombinationTermIntent, parseFiniteFactor, termId} from "./combinationAuthoring.js";
import {differenceTerms} from "./operatingDifferenceTemplate.js";

type Records = readonly TableRow[];
export const SEISMIC_AXES = ["x", "y", "z"] as const;
export type SeismicAxis = (typeof SEISMIC_AXES)[number];
export type SeismicUnsignedBasis = "srss" | "absolute";

export type SeismicTemplateDraft = {
  baseId: string;
  add: string;
  subtract: string;
  axisIds: Record<SeismicAxis, string>;
  /** No default: the person chooses. */
  basis: "" | SeismicUnsignedBasis;
  /** Each difference's factor in the unsigned combination, entered by the person; no default. */
  factors: Record<SeismicAxis, string>;
  differenceIds: Record<SeismicAxis, string>;
  combinationId: string;
};

export const SEISMIC_TEMPLATE_LABEL = "Three-axis static seismic";
const AXIS_LABEL: Record<SeismicAxis, string> = { x: "X", y: "Y", z: "Z" };

/** Why the template cannot be applied, or null when it can. */
export function seismicTemplateProblem(model: Records, draft: SeismicTemplateDraft): string | null {
  const isLoadCase = (id: string) => model.some(row=>row.kind === "case" && row.id === id);
  if (!draft.baseId) return "choose the base case";
  if (!isLoadCase(draft.baseId)) return `${draft.baseId} is not a load case of this model`;
  const chosen = [draft.baseId];
  for (const axis of SEISMIC_AXES) {
    const id = draft.axisIds[axis];
    if (!id) return `choose the ${AXIS_LABEL[axis]} axis-state case`;
    if (!isLoadCase(id)) return `${id} is not a load case of this model`;
    if (chosen.includes(id)) return `the ${AXIS_LABEL[axis]} axis-state case ${id} is already chosen; the base and the three axis states are four distinct cases`;
    chosen.push(id);
  }
  if (!draft.basis) return "choose SRSS or absolute sum";
  for (const axis of SEISMIC_AXES) {
    if (!draft.factors[axis].trim()) return `not entered: the factor of the ${AXIS_LABEL[axis]} difference`;
    if (parseFiniteFactor(draft.factors[axis]) === null) return `enter a finite factor for the ${AXIS_LABEL[axis]} difference`;
  }
  const ids = [...SEISMIC_AXES.map((axis) => draft.differenceIds[axis].trim()), draft.combinationId.trim()];
  for (const id of ids) {
    if (!id) return "enter an id for each of the four combinations";
    if (model.some(row=>row.id === id)) return `id=${id} already exists; choose a new combination id`;
  }
  if (new Set(ids).size !== ids.length) return "the four combination ids must be distinct";
  return null;
}

export function seismicTemplateIntents(model: Records, draft: SeismicTemplateDraft): Change[] {
  const reason = seismicTemplateProblem(model,draft);
  if (reason) throw Error(reason);
  const edits: Change[] = [];
  const used = new Set([...model.map(row=>row.id), ...Object.values(draft.differenceIds), draft.combinationId]);
  const add = (target: string, method: string, terms: ReturnType<typeof differenceTerms>) => {
    edits.push(createCombinationIntent(target,method,model.length + edits.length));
    for (const [i,term] of terms.entries()) {
      edits.push(buildCreateCombinationTermIntent(termId(used,target,i),target,term,model.length + edits.length));
    }
  };
  for (const axis of SEISMIC_AXES) {
    add(draft.differenceIds[axis],"algebraic",differenceTerms(draft.axisIds[axis],draft.baseId,draft.add,draft.subtract));
  }
  add(draft.combinationId, draft.basis, SEISMIC_AXES.map(axis=>({
    kind:"combination",ref:draft.differenceIds[axis],factor:draft.factors[axis]
  })));
  return edits;
}
