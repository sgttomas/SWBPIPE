import "../../../test/dom.js";
import assert from "node:assert/strict";
import { afterEach, test } from "node:test";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { EntityContextMenu } from "./EntityContextMenu.js";
import { keyboardMenuRequest, pointerMenuRequest } from "./ContextMenu.js";

afterEach(cleanup);

test("commands act on the supplied record key without holding a copy of the document", () => {
  const seen: unknown[] = [];
  const target = { kind: "support", id: "S-7" };
  const host = document.createElement("button");
  const request = keyboardMenuRequest(host);
  const command = { kind: "command", id: "follow", label: "Follow", run: () => seen.push("follow") } as const;
  const leading = [{ ...command, id: "edit", label: "Edit", run: () => seen.push("edit") }];
  const env = { entries: (key: unknown) => {
    assert.equal(key, target);
    return [command];
  } };
  const close = () => { seen.push("close"); };
  render(<EntityContextMenu env={env} target={target} leading={leading} request={request} onClose={close} />);
  assert.ok(screen.getByRole("menu", { name: "Commands for support S-7" }));
  assert.equal(screen.getAllByRole("separator").length, 1);
  assert.deepEqual(screen.getAllByRole("menuitem").map(e => e.textContent), ["Edit", "Follow"]);
  fireEvent.click(screen.getByText("Follow"));
  assert.deepEqual(seen, ["close", "follow"]);
});

test("a single source of entries needs no separator and keeps its anchor", () => {
  const request = pointerMenuRequest({clientX: 42, clientY: 56}, null);
  assert.deepEqual(request.anchor, {x: 42, y: 56});
  const target = { kind: "pipe", id: "P" };
  const entries = [{ kind: "command", id: "edit", label: "Edit", run: () => {} }] as const;
  const close = () => {};
  const view = render(<EntityContextMenu env={{entries: () => entries}} target={target} request={request} onClose={close} />);
  assert.ok(screen.queryByRole("separator") === null);
  view.rerender(<EntityContextMenu env={{entries: () => []}} target={target} leading={entries}
    request={request} onClose={close} testId="surface" />);
  assert.ok(screen.queryByRole("separator") === null);
  assert.equal(screen.getByTestId("surface-item-edit").textContent, "Edit");
});
