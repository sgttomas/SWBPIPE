// DEL-07-03: which input a load case's controls offer, by document and by case. The controls decide what
// they offer through these predicates, and every sentence that tells a person to enter something again on
// a new case asks the same predicates, so a sentence never names a control that does not offer the input.
import type { PreviewModel } from "../../types";
import { isPressureFree } from "../condition-sets/conditionSetIntents";
import { isLoadStateModel } from "./loadStateAuthoring";

/** Hydrostatic test: the mark and its held choice are offered only on a document with a pressure contract
 * (on any other, a stored test can only be cleared). */
export function testMarkOffered(model: PreviewModel): boolean {
  return !isPressureFree(model);
}

/** Conditions: the members of a case's condition use the control edits. On a pressure-free document the
 * temperature key and the added-weight and wind-exposure marks; on a document with a pressure contract a
 * test case's contents key, and nothing for any other case. */
export function conditionMembersOffered(model: PreviewModel, test: boolean): ReadonlySet<string> {
  if (isPressureFree(model)) return new Set(["temperature", "added_weight", "wind_exposure"]);
  return test ? new Set(["contents_density"]) : new Set();
}

/** The kind of a new case taking over from `loadCase` on `model`: a test case only where the document offers
 * the mark, so that its Conditions offer what a test case's do. */
export type NewCaseKind = Readonly<{ test: boolean }>;
export function newCaseKind(model: PreviewModel, loadCase: { test_condition?: unknown }): NewCaseKind {
  return { test: loadCase.test_condition !== undefined && testMarkOffered(model) };
}

/** The control that offers the input of a member of a load case on a new case of `kind` on `model`, by
 * the name a person reads on the page, or null where no control offers it there. A condition use's member
 * is asked as `condition_use.<member>`. */
export function inputFor(member: string, model: PreviewModel, kind: NewCaseKind): string | null {
  if (member.startsWith("condition_use.")) return conditionMembersOffered(model, kind.test).has(member.slice("condition_use.".length)) ? "Conditions" : null;
  switch (member) {
    case "label":
    case "provenance":
      return "Plan self-weight loads";
    case "kind":
    case "status":
      return "Case";
    case "tags":
    case "notes":
      return "the property inspector's Tags and notes";
    case "modulus_basis_ref":
    case "modulus_basis_temperature":
    case "equivalent_static":
      return "the property inspector";
    case "primitive_loads":
      return "Add load";
    case "pressure_regions":
      return "Pressure";
    case "analysis_state":
      return isLoadStateModel(model) ? "Reference state" : null;
    case "test_condition":
      return testMarkOffered(model) ? "Hydrostatic test" : null;
    default:
      return null;
  }
}
