import "../../test/dom.js";
import { render, screen } from "@testing-library/react";
import assert from "node:assert/strict";
import { test } from "node:test";
import { run } from "../../test/session.js";
import { SolveProgressPanel } from "./SolveProgressPanel.js";

test("every progress message is shown in native order, even with repeated states", () => {
  const progress = ["not_started", "queued", "running", "running", "cancelling", "cancelled", "failed", "refused", "completed", "new state", "constructor"];
  render(<SolveProgressPanel run={{ ...run(), progress }} />);
  assert.deepEqual(screen.getAllByRole("listitem").map(item => item.textContent),
    ["Not started", "Queued", "Running", "Running", "Cancelling", "Cancelled", "Failed", "Refused", "Completed", "new state", "constructor"]);
});
