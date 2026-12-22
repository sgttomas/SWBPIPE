// One native operation creates the combination. Each signed term follows in
// the same atomic edit. No factors are supplied implicitly.
import {decimal, type TableRow} from "@swbpipe/tables";
import type {Change} from "../entry/types.js";
import {numeric} from "../entry/controls.js";
import {combinationTerms, type Combination} from "./combinationOperands.js";

type Records = readonly TableRow[];
export type OperandKind = "load_case" | "combination";

/** The bases whose expression is `terms`: at least one term, finite factors, no repeated operand. */
export const TERMS_BASES = ["algebraic", "absolute", "srss"] as const;
export const UNSIGNED_BASES = ["absolute", "srss"] as const;

export function isTermsBasis(basis: string): boolean {
  return (TERMS_BASES as readonly string[]).includes(basis);
}

export function isUnsignedBasis(basis: string): boolean {
  return (UNSIGNED_BASES as readonly string[]).includes(basis);
}

export const OPERAND_CYCLE_CODE = "LOAD_COMBINATION_OPERAND_CYCLE";
export const OPERAND_UNKNOWN_CODE = "LOAD_COMBINATION_OPERAND_UNKNOWN";

const hasLoadCase = (model: Records, id: string) => model.some(row => row.kind === "case" && row.id === id);
const findCombination = (model: Records, id: string) => model.find(row => row.kind === "combination" && row.id === id);

export type ResolvedReference = {
  id: string;
  kind: OperandKind | "unknown";
  /** A combination also has this id; the bare reference names the load case. */
  shadowsCombination: boolean;
};

/** §2 (r1 F3): a bare reference names the load case with the id, else the combination. */
export function resolveReference(model: Records, id: string): ResolvedReference {
  const loadCase = hasLoadCase(model, id);
  const combination = Boolean(findCombination(model, id));
  return {
    id,
    kind: loadCase ? "load_case" : combination ? "combination" : "unknown",
    shadowsCombination: loadCase && combination
  };
}

export function resolvedReferenceText(model: Records, id: string): string {
  if (!id) return "not chosen";
  const resolved = resolveReference(model, id);
  if (resolved.kind === "unknown") return `${id}: no load case or combination has this id (the engine refuses it, ${OPERAND_UNKNOWN_CODE})`;
  const kind = resolved.kind === "load_case" ? "load case" : "combination";
  return `${id} resolves to the ${kind}${resolved.shadowsCombination ? "; a combination also has this id and is not named by it" : ""}`;
}

/** The combinations a stored combination names, in native record order. */
export function namedCombinations(model: Records, combination: Combination): string[] {
  const named: string[] = [];
  for (const term of combinationTerms(model,combination.id)) {
    const ref = term.fields.operand?.entered?.value;
    if (typeof ref === "string" && resolveReference(model,ref).kind === "combination") named.push(ref);
  }
  return named;
}

/** A path of combination ids from `fromId` to `toId` along named operands, or null. */
export function operandPath(model: Records, fromId: string, toId: string): string[] | null {
  const parent = new Map<string, string | null>([[fromId, null]]);
  const pending = [fromId];
  while (pending.length) {
    const current = pending.shift()!;
    if (current === toId) {
      const path: string[] = [];
      for (let step: string | null = current; step !== null; step = parent.get(step) ?? null) path.unshift(step);
      return path;
    }
    const combination = findCombination(model, current);
    if (!combination) continue;
    for (const next of namedCombinations(model, combination)) {
      if (!parent.has(next)) {
        parent.set(next, current);
        pending.push(next);
      }
    }
  }
  return null;
}

/** Why naming combination `operandId` from combination `targetId` is refused, or null. */
export function combinationOperandRefusal(model: Records, targetId: string, operandId: string): string | null {
  if (!operandId) return null;
  if (operandId === targetId) return `${operandId} would name itself (self-reference; the engine refuses it as ${OPERAND_CYCLE_CODE})`;
  const path = operandPath(model, operandId, targetId);
  if (path) return `${operandId} would close a cycle (${[...path, operandId].join(" → ")}; the engine refuses it as ${OPERAND_CYCLE_CODE})`;
  return null;
}

export type TermDraft = { kind: OperandKind; ref: string; factor: string };

export function parseFiniteFactor(raw: string): number | null {
  try { return Number(decimal(raw)); }
  catch { return null; }
}

export function termPayload(combination: string, term: TermDraft) {
  return {combination,operand:term.ref,factor:{value:numeric(term.factor),unit:"1"}};
}

export function termDraftText(term: TermDraft): string {
  return `${term.kind === "combination" ? `combination ${term.ref || "TBD"}` : term.ref || "TBD"} x ${term.factor.trim() || "TBD"}`;
}

/** Why a term list cannot be applied for combination `targetId`, or null when it can. */
export function termsDraftProblem(model: Records, terms: readonly TermDraft[], targetId: string): string | null {
  if (terms.length === 0) return "Add at least one term.";
  const seen = new Set<string>();
  for (const [index, term] of terms.entries()) {
    const place = `term ${index + 1}`;
    if (!term.ref) return `${place}: not chosen: its ${term.kind === "combination" ? "combination" : "load case"}`;
    if (term.kind === "load_case" ? !hasLoadCase(model, term.ref) : !findCombination(model, term.ref)) {
      return `${place}: ${term.ref} is not a ${term.kind === "combination" ? "combination" : "load case"} of this model`;
    }
    if (term.kind === "combination") {
      const refusal = combinationOperandRefusal(model, targetId, term.ref);
      if (refusal) return `${place}: ${refusal}`;
    }
    if (!term.factor.trim()) return `${place}: not entered: its factor`;
    if (parseFiniteFactor(term.factor) === null) return `${place}: enter a finite factor`;
    const key = `${term.kind}\u0000${term.ref}`;
    if (seen.has(key)) return `${place}: repeats ${term.kind === "combination" ? "combination" : "load case"} ${term.ref}; one factor per operand`;
    seen.add(key);
  }
  return null;
}

/** Move the term at `index` by `offset` (−1 up, +1 down); out-of-range moves leave the list as it is. */
export function moveTerm<T>(terms: readonly T[], index: number, offset: -1 | 1): T[] {
  const target = index + offset;
  if (index < 0 || index >= terms.length || target < 0 || target >= terms.length) return [...terms];
  const next = [...terms];
  [next[index], next[target]] = [next[target], next[index]];
  return next;
}

export function createCombinationIntent(target: string, method: string, position: number,
  category?: string, name?: string): Change {
  if (!target.trim() || !isTermsBasis(method)) throw Error("Enter a combination ID and choose its method.");
  return {operation:"create_combination",arguments:{target,position,
    values:{method,...(category?.trim() ? {category} : {}),...(name?.trim() ? {name} : {})}}};
}

export function buildCreateCombinationTermIntent(target: string, combination: string, term: TermDraft, position: number): Change {
  if (!target.trim() || !combination.trim() || !term.ref.trim()) throw Error("Choose an operand and identify the term and combination.");
  return {operation:"create_combination_term",arguments:{target,position,values:termPayload(combination,term)}};
}

export function termId(used: Set<string>, owner: string, offset: number) {
  let id = owner + ":term:" + (offset+1);
  while (used.has(id)) id += "-";
  used.add(id);
  return id;
}

export function combinationChanges(model: Records, target: string, method: string, terms: readonly TermDraft[],
  category?: string, name?: string): Change[] {
  const why = termsDraftProblem(model,terms,target);
  if (why) throw Error(why);
  const used = new Set(model.map(row=>row.id));
  return [createCombinationIntent(target,method,model.length,category,name),
    ...terms.map((term,i)=>buildCreateCombinationTermIntent(termId(used,target,i),target,term,model.length+1+i))];
}
