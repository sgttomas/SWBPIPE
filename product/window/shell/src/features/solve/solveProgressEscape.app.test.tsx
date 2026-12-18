import "../../test/dom.js";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { test } from "node:test";
import assert from "node:assert/strict";
import { outcome, trial, view } from "../../test/session.js";
import { Window } from "../../Window.js";
import activity from "./SolvePanel.js";

test("Escape hides the activity without losing an outcome, and an edit makes it stale", async () => {
  const { session, emit } = await trial();
  render(<Window session={session} additions={[activity]} />);
  assert.ok(screen.queryByRole("complementary") === null);
  act(() => emit({ event: "preview_discarded", solve: "earlier" }));
  assert.ok(screen.queryByRole("complementary") === null);
  act(() => emit({ event: "progress", solve: "job-1", revision: 1, state: "queued" }));
  assert.ok(screen.getByText("Queued"));
  fireEvent.keyDown(screen.getByRole("complementary"), { key: "Escape" });
  assert.ok(screen.queryByRole("complementary") === null);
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
