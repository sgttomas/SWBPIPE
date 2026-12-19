import "../../test/dom.js";
import { render, screen } from "@testing-library/react";
import assert from "node:assert/strict";
import { test } from "node:test";
import { outcome } from "../../test/session.js";
import { MemoryPoolPanel } from "./MemoryPoolPanel.js";

test("reads worker peaks and pool directly and distinguishes unavailable from zero", () => {
  const resource = outcome().resource;
  const page = render(<MemoryPoolPanel resource={resource} />);
  assert.ok(screen.getByText("200,000 bytes"));
  assert.ok(screen.getByText("58,000 bytes"));
  assert.ok(screen.getByText("35,000 bytes"));
  page.rerender(<MemoryPoolPanel resource={{ ...resource, worker_peak_grant_bytes: null, worker_peak_footprint_bytes: 0 }} />);
  assert.ok(screen.getByText("Unavailable"));
  assert.ok(screen.getByText("0 bytes"));
  assert.ok(screen.queryByText("35,000 bytes") === null);
});
