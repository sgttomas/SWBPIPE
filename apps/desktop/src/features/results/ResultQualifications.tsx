/** What qualifies the numbers the results panel lists, kept in view above its tables whatever the
 * route or entry (a fresh solve, a reopened run, the bundled reference), with or without the
 * headline (DEL-07-05 REQ-006):
 * - the solver's warning that a spring hanger's entered loads are not applied as preload
 *   (`hangerPreload.ts`), in its existing words;
 * - the one published limitation that names particular cases, the producer's pressure-elongation
 *   statement when it says elongation is included only in the operating load cases the model
 *   settings name, word for word, with each load case's own statement of it from the case's
 *   pressure evidence (`pressureElongationLabel.ts`). The other two fixed pressure-elongation
 *   statements (not included in any case; set but with no effect) hold for every case alike, and
 *   stay with the other limitations in the standing statement.
 * A view only. */

import type { MechanicsResult, ResultBasisRef } from "../../types";
import { hangerPreloadStanding } from "./hangerPreload";
import { pressureElongationLabel } from "./pressureElongationLabel";

/** The start of the producer's included statement (`core/product_physics/src/exact_admission.rs`
 * `PRESSURE_ELONGATION_INCLUDED_LIMITATION`), a whole fixed string of which a limitation list
 * carries at most one. */
export const PRESSURE_ELONGATION_CASES_STATEMENT_START = "Pressure elongation is included only in the operating load cases the model settings name";

/** The published limitations that name particular cases. */
export function caseSpecificLimitations(result: Pick<MechanicsResult, "formulation_basis"> | null | undefined): string[] {
  const limitations = result?.formulation_basis?.limitations;
  return Array.isArray(limitations) ? limitations.filter((text) => typeof text === "string" && text.startsWith(PRESSURE_ELONGATION_CASES_STATEMENT_START)) : [];
}

/** Each load case's own pressure-elongation statement, in the order its pressure evidence first
 * names it; a case whose regions state no one agreed value states nothing. */
export function pressureElongationByCase(contractEvidence: unknown): { caseId: string; label: string }[] {
  const regions = contractEvidence && typeof contractEvidence === "object" ? (contractEvidence as Record<string, unknown>).pressure : undefined;
  if (!Array.isArray(regions)) return [];
  const cases: string[] = [];
  for (const region of regions) {
    const id = region && typeof region === "object" ? (region as Record<string, unknown>).load_case_id : undefined;
    if (typeof id === "string" && !cases.includes(id)) cases.push(id);
  }
  return cases.flatMap((caseId) => {
    const label = pressureElongationLabel(contractEvidence, { ref_type: "load_case", ref_id: caseId } as ResultBasisRef);
    return label ? [{ caseId, label }] : [];
  });
}

export function ResultQualifications({ result }: { result: Pick<MechanicsResult, "diagnostics" | "formulation_basis" | "contract_evidence"> | null }) {
  if (!result) return null;
  const preload = hangerPreloadStanding(result);
  const statements = caseSpecificLimitations(result);
  const byCase = statements.length > 0 ? pressureElongationByCase(result.contract_evidence) : [];
  if (!preload && statements.length === 0) return null;
  return (
    <div className="result-qualifications" data-testid="result-qualifications">
      {preload ? <p className="results-headline-warning" role="note" data-testid="results-hanger-preload">{preload}</p> : null}
      {statements.map((text) => (
        <p className="result-case-statement" key={text} data-testid="results-case-statement">
          {text}
          {byCase.length > 0 ? (
            <>
              {" "}
              <span data-testid="results-case-elongation">
                By case: {byCase.map((item) => `${item.caseId}, ${item.label}`).join("; ")}.
              </span>
            </>
          ) : null}
        </p>
      ))}
    </div>
  );
}
