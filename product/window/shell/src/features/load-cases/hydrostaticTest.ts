import type {TableRow} from "@swbpipe/tables";
import type {Change} from "../entry/types.js";
import {findingFor, type Diagnostic} from "./findingRoles.js";

/** IF-02 stores this choice separately from the per-element test inputs. */
export function testConditionIntent(loadCase: TableRow, next: boolean|null): Change {
  if (loadCase.kind !== "case") throw Error("Choose a load case.");
  if (next === null) return {operation:"clear_load_case_test_condition",
    arguments:{target:loadCase.id,field:"hydrostatic"}};
  return {operation:"set_load_case_test_condition",arguments:{target:loadCase.id,values:{hydrostatic:next}}};
}

/** The model checks' findings for `caseId`, as the checks return them, in the report's order: `named`,
 * those whose references give the case at their code's case position (`findingRoles.ts`, the engine's
 * roles); and `unread`, those whose code the table does not read for roles but whose references include the
 * case's id. Nothing is grouped, worded or inferred: each finding is shown with its own code and message. */
export function caseFindings(findings: readonly Diagnostic[], caseId: string, model: readonly TableRow[]): { named: Diagnostic[]; unread: Diagnostic[] } {
  const named: Diagnostic[] = [];
  const unread: Diagnostic[] = [];
  for (const finding of findings) {
    const found = findingFor(finding, caseId, model);
    if (found.kind === "belongs") named.push(finding);
    else if (found.kind === "unread") unread.push(finding);
  }
  return { named, unread };
}
