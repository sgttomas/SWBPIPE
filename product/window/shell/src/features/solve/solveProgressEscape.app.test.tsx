import "../../test/dom.js";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, test } from "node:test";
import assert from "node:assert/strict";
import { outcome, trial, view } from "../../test/session.js";
import { Window } from "../../Window.js";
import activity from "./SolvePanel.js";
import loads from "../case-load/CaseLoadPanel.js";

afterEach(cleanup);

test("a solve cannot replace a load being entered or submit it on the person's behalf", async () => {
  const { session, emit, calls } = await trial();
  render(<Window session={session} additions={[activity, loads]}/>);
  const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
  click("Panels");
  click("Cases and loads");
  await screen.findByLabelText("Case ID");
  click("Point load");
  const input = screen.getByLabelText("Y") as HTMLInputElement;
  const unit = screen.getByLabelText("Y unit") as HTMLSelectElement;
  input.focus();
  fireEvent.change(input, { target: {value: "-312.5"} });
  fireEvent.change(unit, { target: {value: "N"} });
  const before = calls.length;
  for (const notice of [
    {event: "progress", solve: "job-1", revision: 1, state: "queued"},
    {event: "progress", solve: "job-1", revision: 1, state: "running"},
    {event: "outcome", revision: 1, current: true, report: outcome()},
  ]) {
    act(() => emit(notice));
    assert.ok(input.isConnected && document.activeElement === input && unit.isConnected);
    assert.deepEqual([input.value, unit.value], ["-312.5", "N"]);
    assert.equal(calls.length, before);
    assert.ok(screen.getByText("Solve activity updated"));
  }
  click("Panels");
  click("Solve activity");
  assert.ok(screen.getByText("Current revision"));
  assert.ok(screen.queryByText("Solve activity updated") === null);
  click("Close panel");
  act(() => emit({event:"progress", solve:"next", revision:1, state:"queued"}));
  assert.ok(screen.getByText("next"));
  act(() => emit({event:"progress", solve:"next", revision:1, state:"running"}));
  assert.equal(screen.getAllByText("Running").length, 2);
  assert.ok(screen.queryByText("Solve activity updated") === null);
});

test("an entry on a previous revision does not hide a fresh solve of the changed model", async () => {
  const {session, emit} = await trial();
  render(<Window session={session} additions={[activity, loads]}/>);
  fireEvent.click(screen.getByRole("button", {name:"Panels"}));
  fireEvent.click(screen.getByRole("button", {name:"Cases and loads"}));
  fireEvent.change(await screen.findByLabelText("Case ID"), {target:{value:"new-load"}});
  act(() => emit({event:"view", view:view(2)}));
  act(() => emit({event:"progress", solve:"fresh", revision:2, state:"running"}));
  assert.ok(screen.queryByText("fresh") !== null);
  assert.ok(screen.getByText("Running"));
});

test("Escape hides the activity without losing an outcome, and an edit makes it stale", async () => {
  const { session, emit } = await trial();
  render(<Window session={session} additions={[activity]} />);
  assert.ok(screen.queryByRole("complementary") === null);
  act(() => emit({ event: "preview_discarded", solve: "earlier" }));
  assert.ok(screen.queryByRole("complementary") === null);
  act(() => emit({ event: "outcome", revision: 1, report: outcome("previous"), current: true }));
  act(() => emit({ event: "progress", solve: "job-1", revision: 1, state: "queued" }));
  assert.ok(screen.getByText("Queued"));
  fireEvent.keyDown(screen.getByRole("complementary"), { key: "Escape" });
  assert.ok(screen.queryByRole("complementary") === null);
  const saved = session.snapshot();
  act(() => emit({ event: "preview_discarded", solve: "missing" }));
  assert.equal(session.snapshot(), saved);
  assert.equal(screen.queryByRole("complementary"), null);
  act(() => emit({ event: "preview_discarded", solve: "previous" }));
  assert.equal(screen.queryByRole("complementary"), null);
  act(() => emit({ event: "outcome", revision: 1, report: outcome(), current: true }));
  assert.ok(screen.getByText("Current revision"));
  act(() => emit({ event: "view", view: view(2) }));
  assert.ok(screen.queryByText("Current revision") === null);
  assert.ok(screen.getByText("Earlier revision"));
  act(() => emit({ event: "preview_discarded", solve: "job-1" }));
  assert.ok(screen.getByText("No solve activity to show."));
  fireEvent.click(screen.getByRole("button", { name: "Close panel" }));
  assert.ok(screen.queryByRole("complementary") === null);
});
