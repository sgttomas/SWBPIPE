// Review findings N2 and N3 (PR #38) on the fill and copy controls. Invented ids.
import "../../test/dom.js";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import {afterEach,it,mock} from "node:test";
import assert from "node:assert/strict";
import type { DraftRecord } from "./loadStateAuthoring.js";
import { CopyFromCase, TemplateFill } from "./BulkFillControls.js";

afterEach(cleanup);
const TARGETS = ["pipe:A", "pipe:B", "pipe:C"].map(value => ({ value, label: value }));

function Harness({ initial }: { initial: DraftRecord[] }) {
  const [list, setList] = useState(initial);
  return <>
    <TemplateFill name="Element state" noun="pipe" list={list} keyName="pipe_ref" targets={TARGETS} onChange={setList} />
    <button type="button" onClick={() => setList(list.slice(1))}>Remove first row</button>
    <output data-testid="rows">{JSON.stringify(list)}</output>
  </>;
}

it("N3: a chosen template lapses when its row is removed, instead of becoming the next row", () => {
  render(<Harness initial={[{ pipe_ref: "pipe:A", t: "20" }, { pipe_ref: "pipe:B", t: "200" }]} />);
  fireEvent.change(screen.getByLabelText("Element state template"), { target: { value: "0" } });
  fireEvent.change(screen.getByLabelText("Element state fill targets"), { target: { value: "missing" } });
  assert.equal((screen.getByRole("button", { name: "Fill element states" }) as HTMLButtonElement).disabled, false);
  fireEvent.click(screen.getByRole("button", { name: "Remove first row" }));
  assert.equal((screen.getByLabelText("Element state template") as HTMLSelectElement).value,"");
  assert.equal((screen.getByRole("button", { name: "Fill element states" }) as HTMLButtonElement).disabled, true);
  assert.ok(screen.getByText("The rows changed; choose the template row again."));
});

it("N2: a source case no longer offered cannot be copied from", () => {
  const onCopy = mock.fn(() => "copied");
  const { rerender } = render(<CopyFromCase what="pressure regions" cases={[{ value: "load:A", label: "A" }, { value: "load:B", label: "B" }]} onCopy={onCopy} />);
  fireEvent.change(screen.getByLabelText("Copy pressure regions from case"), { target: { value: "load:A" } });
  rerender(<CopyFromCase what="pressure regions" cases={[{ value: "load:B", label: "B" }]} onCopy={onCopy} />);
  assert.equal((screen.getByLabelText("Copy pressure regions from case") as HTMLSelectElement).value,"");
  const button = screen.getByRole("button", { name: "Replace this draft's pressure regions with the copy" });
  assert.equal((button as HTMLButtonElement).disabled, true);
  fireEvent.click(button);
  assert.equal(onCopy.mock.callCount(),0);
});

it("a refused copy reports why and leaves the draft to the caller unchanged", () => {
  const onCopy = mock.fn(() => { throw new Error("load:A has no pressure regions to copy."); });
  render(<CopyFromCase what="pressure regions" cases={[{ value: "load:A", label: "A" }]} onCopy={onCopy} />);
  fireEvent.change(screen.getByLabelText("Copy pressure regions from case"), { target: { value: "load:A" } });
  fireEvent.click(screen.getByRole("button", { name: "Replace this draft's pressure regions with the copy" }));
  assert.equal(screen.getByRole("status").textContent,"load:A has no pressure regions to copy.");
});
