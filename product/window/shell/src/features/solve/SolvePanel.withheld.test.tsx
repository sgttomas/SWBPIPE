import "../../test/dom.js";
import { render, screen } from "@testing-library/react";
import assert from "node:assert/strict";
import { test } from "node:test";
import { outcome } from "../../test/session.js";
import { SolveWithheldNotice } from "./SolveWithheldNotice.js";

test("a refused worker reports its own reason, including a refused increase in memory", () => {
  const report = { ...outcome(), state: "refused", result_available: false };
  const pressure = {kind: "pressure_elevated", level: "warning"};
  const growth = {kind: "worker_growth_refused", cause: pressure};
  const notice = "The system is under memory pressure. Try Solve again when memory pressure returns to normal.";
  const page = render(<SolveWithheldNotice report={report} />);
  try {
    const cases = [
      [pressure, notice],
      [growth, notice],
      [{ ...growth, cause: {kind:"pressure_unknown"} }, "The system could not report memory pressure. Try Solve again later."],
      [{ kind:"headroom_insufficient" }, "There was too little memory available for this solve."],
      [{ kind:"retention_full" }, "Discard a completed preview in Solve activity before starting another solve."],
      [{ kind:"queue_full" }, "The solve queue is full. Wait for a job to finish, then try Solve again."],
      [{ kind:"pool_exhausted" }, "The application has used its memory allowance. Wait for a job to finish or discard a completed preview."],
      [{ kind:"worker_cap_exceeded" }, "This solve needs more memory than its limit allows."],
      [{ kind:"worker_footprint_exceeded" }, "This solve needs more memory than its limit allows."],
      [{ kind:"future_reason" }, "No preview was produced."],
      [{ kind:"worker_growth_refused" }, "The solve could not reserve more memory."],
    ] as const;
    for (const [resource_refusal, expected] of cases) {
      page.rerender(<SolveWithheldNotice report={{...report, resource_refusal}} />);
      assert.equal(page.container.textContent, expected);
    }
    page.rerender(<SolveWithheldNotice report={{...report, error_message:"Native explanation", resource_refusal:pressure}} />);
    assert.equal(page.container.textContent, "Native explanation");
    page.rerender(<SolveWithheldNotice report={{...report, state:"cancelled", resource_refusal:pressure}} />);
    assert.equal(page.container.textContent, "No preview was produced.");
    page.rerender(<SolveWithheldNotice report={{...outcome(), resource_refusal:pressure}} />);
    assert.equal(page.container.textContent, "");
  } finally {
    page.unmount();
  }
});

test("only the native reason appears on failure and cancellation has no invented diagnosis", () => {
  const page = render(<SolveWithheldNotice report={outcome()} />);
  assert.equal(page.container.textContent, "");
  const cancelled = { ...outcome(), result_available: false, state: "cancelled" };
  page.rerender(<SolveWithheldNotice report={cancelled} />);
  assert.equal(page.container.textContent, "No preview was produced.");
  page.rerender(<SolveWithheldNotice report={{...cancelled, state: "failed", error_message: "Worker unavailable"}} />);
  assert.equal(screen.getByRole("alert").textContent, "Worker unavailable");
});
