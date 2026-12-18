import "../../test/dom.js";
import { render, screen } from "@testing-library/react";
import { test } from "node:test";
import assert from "node:assert/strict";
import { run, trial } from "../../test/session.js";
import { SolvePanel } from "./SolvePanel.js";

test("a completed preview describes the job without numerical use claims or a release action the session lacks", async () => {
  const { session } = await trial();
  const snapshot = { ...session.snapshot(), runs: [run()] };
  const page = render(<SolvePanel session={session} snapshot={snapshot} close={() => {}} />);
  assert.equal(screen.getByRole("status").textContent, "Outcome for job-1Completed");
  assert.doesNotMatch(page.container.textContent!, /standing|numerical health|not assessed|sensitive|quality unresolved|solve failed/i);
  assert.doesNotMatch(page.container.textContent!, /checks passed|checks found no problem|approved|qualified|compliant|eligible/i);
  assert.ok(screen.queryByRole("button") === null);
  page.rerender(<SolvePanel session={session} snapshot={{runs: [run()]}} close={() => {}} />);
  assert.ok(screen.queryByText("Current revision") === null);
});
