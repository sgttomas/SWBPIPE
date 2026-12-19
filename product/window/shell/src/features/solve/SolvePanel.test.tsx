import "../../test/dom.js";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, test } from "node:test";
import assert from "node:assert/strict";
import { outcome, run, service, trial } from "../../test/session.js";
import { SolvePanel } from "./SolvePanel.js";

afterEach(cleanup);

test("the job list is empty until there is real progress and an outcome is distinct from progress", async () => {
  const { session, emit } = await trial();
  const panel = () => <SolvePanel session={session} snapshot={session.snapshot()} close={() => {}} />;
  const page = render(panel());
  assert.ok(screen.getByText("No solve activity to show."));
  emit({ event: "progress", state: "running", solve: "job-1", revision: 1 });
  page.rerender(panel());
  assert.ok(screen.getByText("Running"));
  assert.ok(screen.queryByRole("status") === null);
  emit({ event: "outcome", current: true, revision: 1, report: { ...outcome(), result_available: false, state: "cancelled" } });
  page.rerender(panel());
  assert.ok(screen.getByText("Cancelled"));
  assert.ok(screen.queryByRole("button") === null);
});

test("discard targets the one preview and its original revision", async () => {
  const { session, calls } = await trial({ discard_solve_preview: service("Release") });
  const snapshot = { ...session.snapshot(), runs: [run(outcome("second", 2)), run()] };
  render(<SolvePanel session={session} snapshot={snapshot} close={() => {}} />);
  const button = screen.getByRole("button", {name: "Discard preview second"});
  fireEvent.click(button);
  assert.equal(button.hasAttribute("disabled"), true);
  assert.equal(calls.at(-1)?.name, "discard_solve_preview");
  assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments, {solve: "second", revision: 2});
});

test("a refused disposal keeps the preview and allows retry", async () => {
  const { session } = await trial({ discard_solve_preview: service("Release") }, () => { throw Error("Still in use"); });
  const snapshot = { ...session.snapshot(), runs: [run()] };
  render(<SolvePanel session={session} snapshot={snapshot} close={() => {}} />);
  const button = screen.getByRole("button");
  fireEvent.click(button);
  assert.match((await screen.findByRole("alert")).textContent!, /Still in use/);
  assert.ok(!button.hasAttribute("disabled"));
  assert.ok(screen.getByText("Current revision"));
});
