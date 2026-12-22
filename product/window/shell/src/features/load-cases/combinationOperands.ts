// IF-02 stores each term separately. A missing factor stays visible as absent.
import {shown, type TableRow} from "@swbpipe/tables";

export type Combination = TableRow;
export type CombinationTerm = TableRow;

export function combinationTerms(records: readonly TableRow[], id: string) {
  return records.filter(row=>row.kind === "term" && row.fields.combination?.entered?.value === id);
}

export function combinationTermOperand(term: CombinationTerm, records: readonly TableRow[]) {
  const id = term.fields.operand?.entered?.value;
  if (typeof id !== "string") return "Operand not entered";
  return records.find(row=>row.id === id)?.kind === "combination" ? "combination " + id : id;
}

export function combinationTermText(term: CombinationTerm, records: readonly TableRow[]) {
  const factor = term.fields.factor?.entered;
  return combinationTermOperand(term,records) + " × " + (factor ? shown(factor.value) : "factor not entered");
}

export function combinationTermsText(combination: Combination, records: readonly TableRow[]) {
  const terms = combinationTerms(records,combination.id);
  return terms.length ? terms.map(term=>combinationTermText(term,records)).join(" + ") : null;
}
