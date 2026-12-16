import "../../test/dom.js";
import { render, screen } from "@testing-library/react";
import assert from "node:assert/strict";
import { test } from "node:test";
import { outcome } from "../../test/session.js";
import { SolveWithheldNotice } from "./SolveWithheldNotice.js";

test("only the native reason appears on failure and cancellation has no invented diagnosis", () => {
  const page = render(<SolveWithheldNotice report={outcome()} />);
  assert.equal(page.container.textContent, "");
  const cancelled = { ...outcome(), result_available: false, state: "cancelled" };
  page.rerender(<SolveWithheldNotice report={cancelled} />);
  assert.equal(page.container.textContent, "No preview was produced.");
  page.rerender(<SolveWithheldNotice report={{...cancelled, state: "failed", error_message: "Worker unavailable"}} />);
  assert.equal(screen.getByRole("alert").textContent, "Worker unavailable");
});
