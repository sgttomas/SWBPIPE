// Outcomes of a person's Apply, as the session returns them to the control (applyOutcome.ts), for tests of the places.
import type { ApplyFinding, ApplyOutcome } from "../features/workspace/applyOutcome";

export const APPLIED: ApplyOutcome = Object.freeze({ kind: "applied", warnings: [], resultsCleared: false, notice: null });
export const finding = (code: string, message: string, remediation = "", severity = "blocking", affected_refs: string[] = []): ApplyFinding =>
  ({ code, severity, message, remediation, affected_refs });
export const refusedWith = (...findings: ApplyFinding[]): ApplyOutcome => ({ kind: "refused", findings, step: null, ranStep: false });
