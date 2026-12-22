// Operating minus sustained is a two-case algebraic sum (PRD REQ-018).
// No case contents, support choices or code classification are inferred.
import {exactInteger} from "@swbpipe/tables";
import type {TermDraft} from "./combinationAuthoring.js";

export const OPERATING_DIFFERENCE_TEMPLATE_LABEL = "Operating minus sustained difference";
export const OPERATING_DIFFERENCE_SOLVE_NOTE =
  "Choose two complete cases. Enter +1 for the operating result and −1 for the sustained result.";

export function differenceTerms(positive:string, negative:string, add:string, subtract:string): TermDraft[] {
  if (!positive || !negative || positive === negative) throw Error("Choose two different cases.");
  if (exactInteger(add,1,1) !== 1 || exactInteger(subtract,-1,-1) !== -1) throw Error("Enter +1 and −1 for the difference.");
  return [{kind:"load_case",ref:positive,factor:add},{kind:"load_case",ref:negative,factor:subtract}];
}
