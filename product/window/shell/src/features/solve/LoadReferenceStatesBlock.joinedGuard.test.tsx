import "../../test/dom.js";
import assert from "node:assert/strict";
import { test } from "node:test";
import { render, screen } from "@testing-library/react";
import { run, outcome } from "../../test/session.js";
import { LoadReferenceStatesBlock } from "./LoadReferenceStatesBlock.js";

test("a matching revision cannot override an outcome marked stale by the native side", () => {
  render(<LoadReferenceStatesBlock run={run(outcome(), false)} revision={1} />);
  assert.ok(screen.getByText("Earlier revision"));
  assert.ok(screen.queryByText("Current revision") === null);
});
