import type { ResourceRefusal } from "./session.js";

const pressure = "The system is under memory pressure. Try Solve again when memory pressure returns to normal.";
const elevated = new Set<unknown>([
  "Memory unavailable: PressureElevated { level: Warning }",
  "Memory unavailable: PressureElevated { level: Critical }",
]);

// Why: A refusal before the job starts reaches the window as a command error without a job report.
export function commandFailure(name: string, reason: unknown): unknown {
  if (name !== "solve") return reason;
  if (elevated.has(reason)) return pressure;
  if (reason === "Memory unavailable: PressureUnknown") return solveRefusal({ kind: "pressure_unknown" });
  const text = String(reason);
  if (text !== reason) return reason;
  if (/^Memory unavailable: RetentionFull \{ retained: \d+, limit: \d+ \}$/.test(text)) {
    return solveRefusal({ kind: "retention_full" });
  }
  if (/^Memory unavailable: QueueFull \{ queued: \d+, limit: \d+ \}$/.test(text)) {
    return solveRefusal({ kind: "queue_full" });
  }
  return reason;
}

export function solveRefusal(reason?: ResourceRefusal | null): string | undefined {
  switch (reason?.kind) {
    case "pressure_elevated":
      return pressure;
    case "pressure_unknown":
      return "The system could not report memory pressure. Try Solve again later.";
    case "worker_growth_refused": {
      const cause = solveRefusal(reason.cause);
      if (cause) return cause;
      return "The solve could not reserve more memory.";
    }
    case "headroom_insufficient":
      return "There was too little memory available for this solve.";
    case "pool_exhausted":
      return "The application has used its memory allowance. Wait for a job to finish or discard a completed preview.";
    case "queue_full":
      return "The solve queue is full. Wait for a job to finish, then try Solve again.";
    case "retention_full":
      return "Discard a completed preview in Solve activity before starting another solve.";
    case "worker_cap_exceeded":
    case "worker_footprint_exceeded":
      return "This solve needs more memory than its limit allows.";
  }
}
