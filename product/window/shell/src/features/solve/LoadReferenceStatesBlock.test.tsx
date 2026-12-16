import "../../test/dom.js";
import { cleanup, render, screen } from "@testing-library/react";
import assert from "node:assert/strict";
import { afterEach, test } from "node:test";
import { run, outcome } from "../../test/session.js";
import { LoadReferenceStatesBlock } from "./LoadReferenceStatesBlock.js";

afterEach(cleanup);

test("the job's own basis remains visible when the current revision changes", () => {
  const job = run(outcome("case-A", 13));
  const page = render(<LoadReferenceStatesBlock run={job} revision={13} />);
  assert.ok(screen.getByText("Current revision"));
  assert.equal(screen.getByLabelText("Model revision").textContent, "13");
  assert.equal(screen.getByLabelText("Job").textContent, "case-A");
  assert.equal(screen.getByLabelText("Preview").textContent, "Current revision");
  page.rerender(<LoadReferenceStatesBlock run={job} revision={14} />);
  assert.ok(screen.getByText("case-A"));
  assert.ok(screen.getByText("13"));
  assert.ok(screen.getByText("Earlier revision"));
  assert.ok(screen.queryByText("Current revision") === null);
});

test("no preview is claimed while the job is running or if no result is available", () => {
  const page = render(<LoadReferenceStatesBlock run={{id: "running", revision: 1, progress: []}} />);
  assert.ok(screen.queryByText("Preview") === null);
  page.rerender(<LoadReferenceStatesBlock run={run({...outcome(), result_available: false})} revision={1} />);
  assert.ok(screen.queryByText("Preview") === null);
});
