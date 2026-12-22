// DEL-07-11 REQ-002 (the silent Apply), at a table cell: every outcome its Apply can come to is said in the table's own
// region (Agent 0's words, the field by its column's label), what the person typed stays in the cell after any outcome
// that did not apply, the cell chooses P5 or C9 by its own check, and focus is never left on the body.
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { act, cleanup, createEvent, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import type { ApplyOutcome } from "../applyOutcome";
import { entityKey } from "../selectionState";
import { APPLIED, expectBroughtIntoViewOnce, expectFindingsInPopover, expectPopoverByKeyboard, expectPopoverClosedToDetails, expectWindowDetailsByKeyboard, finding, refusedWith, stubPopoverApi, watchScrollIntoView, WINDOW } from "../../../test-support/applyOutcomes";
import { placeOutcomePopover } from "../ApplyOutcomeRegion";
import { EngineeringTable, type TableApplyResult } from "./EngineeringTable";
import { nodeCoordinateColumns } from "./modelTableAdapter";
import type { TableRow } from "./tableState";

const columns = nodeCoordinateColumns("m");
const rows = (x = "0"): TableRow[] => [0, 1].map((i) => ({ key: entityKey({ type: "node", id: `n:${i}` }), label: `n:${i}`, cells: { x: { value: i === 0 ? x : "1", unit: "m" }, y: { value: "0", unit: "m" }, z: { value: "0", unit: "m" } } }));

let complete!: (result: TableApplyResult) => void;
let applies = 0;
function Harness({ compact = false, bounded = compact, density = "comfortable" }: { compact?: boolean; bounded?: boolean; density?: "comfortable" | "compact" }) {
  const [model, setModel] = useState(rows());
  return <>
    <button type="button" data-testid="change-this-cell" onClick={() => setModel(rows("9"))}>change</button>
    <button type="button" data-testid="elsewhere">elsewhere</button>
    <button type="button" data-testid="change-another-cell" onClick={() => setModel((current) => current.map((row, i) => i === 1 ? { ...row, cells: { ...row.cells, y: { value: "5", unit: "m" } } } : row))}>other</button>
    <EngineeringTable label="Node coordinates" compact={compact} bounded={bounded} rows={model} columns={columns} generation="p:1" density={density} filter="" selectedKey={model[0].key} onSelect={() => {}}
      onApply={(capture, text) => new Promise<TableApplyResult>((resolve) => { applies += 1; complete = (result) => { if ("outcome" in result && result.outcome.kind === "applied") setModel((current) => current.map((row) => row.key === capture.rowKey ? { ...row, cells: { ...row.cells, [capture.columnKey]: { value: text, unit: capture.unit } } } : row)); resolve(result); }; })} />
  </>;
}
const cell = () => screen.getByTestId("table-cell-n:0-x");
const input = () => screen.getByRole("textbox", { name: "n:0 X [m]" });
async function press(outcome: ApplyOutcome, during?: () => void, compact = false, bounded = compact) {
  applies = 0;
  render(<Harness compact={compact} bounded={bounded} />);
  fireEvent.doubleClick(cell());
  fireEvent.change(input(), { target: { value: "42" } });
  fireEvent.click(screen.getByRole("button", { name: "Apply" }));
  // While it runs the editor is read-only and Apply is disabled: focus may be lost to the body.
  act(() => { (document.activeElement as HTMLElement | null)?.blur(); });
  during?.();
  await act(async () => complete({ outcome }));
}
const region = () => screen.getByTestId("table-apply-outcome");
const cleanupHarness = () => cleanup();
const line = () => screen.getByTestId("table-apply-outcome-line").textContent;

describe("a table cell's Apply, said at the cell", () => {
  it("applied: P1 as a status, and focus is not left on the body", async () => {
    await press({ ...APPLIED, resultsCleared: true } as ApplyOutcome);
    expect(region().querySelector("[role=status]")).not.toBeNull();
    expect(line()).toBe("Applied. The solve results were cleared; run the model again.");
    expect(cell()).toHaveTextContent("42");
    expect(document.activeElement).not.toBe(document.body);
  });
  it("applied with warnings: P1w, every warning behind Details, kept until another change starts there", async () => {
    await press({ ...APPLIED, warnings: [finding("OP-WARN", "Check the support spacing.", "", "warning")] } as ApplyOutcome);
    expect(line()).toBe("Applied, with 1 warning from the engine.");
    expect(screen.getByTestId("table-apply-outcome-details")).toHaveTextContent("OP-WARN (warning): Check the support spacing.");
    fireEvent.doubleClick(screen.getByTestId("table-cell-n:1-x"));
    expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
  });
  it.each([
    ["refused, one finding", refusedWith(finding("OP-VALUE-NOT-POSITIVE", "Replacement value `0` for `x` must be greater than zero.", "Provide a positive value.")),
      "Not applied: the engine refused the change to X. Provide a positive value.", "OP-VALUE-NOT-POSITIVE"],
    ["refused, several findings", refusedWith(finding("A", "a"), finding("B", "b")), "Not applied: the engine refused the change to X for 2 reasons.", null],
    ["failed to run", { kind: "failed", failure: "Error: NATIVE-MEMORY-POOL-REFUSED: Refused by the native memory pool" } as ApplyOutcome,
      "Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.", "NATIVE-MEMORY-POOL-REFUSED"],
    ["the window's state", WINDOW,
      "This window can no longer check or apply a change to the model. Reload the window or restart SWBPIPE.", null],
    ["busy", { kind: "busy" } as ApplyOutcome, "Another operation is running. Apply again when it finishes.", null]
  ])("%s: an alert, what was typed kept, focus back in the cell's editor", async (_name, outcome, expected, code) => {
    await press(outcome);
    expect(region().querySelector("[role=alert]")).not.toBeNull();
    expect(line()).toBe(expected);
    expect(screen.queryByTestId("table-apply-outcome-code")?.textContent ?? null).toBe(code);
    expect(input()).toHaveValue("42");
    expect(input()).toHaveFocus();
    // The Review changes tab and its panels are nowhere in this: the outcome is said here.
    expect(screen.queryByTestId("operation-apply-message")).toBeNull();
  });
  it("the region is brought into view by the smallest scroll, focus left in the cell's editor (Agent 0's ruling on the region in view)", async () => {
    const watch = watchScrollIntoView();
    try {
      await press(refusedWith(finding("A", "a")));
      expectBroughtIntoViewOnce(watch, "table-apply-outcome", input());
    } finally { watch.restore(); }
  });
  it("the window's state: the edit's own native sentence behind Details, reached and opened by keyboard (Agent 0's ruling on commit 17)", async () => {
    await press(WINDOW);
    expectWindowDetailsByKeyboard("table-apply-outcome");
    // Focus moved from the cell's editor to Details: the edit stays open and is not applied again.
    expect(applies).toBe(1);
    expect(input()).toHaveValue("42");
  });
  it("focus moved from the cell's editor to the region's Close: the edit is not applied again, and Close returns focus to the editor", async () => {
    await press(refusedWith(finding("A", "a")));
    const close = screen.getByTestId("table-apply-outcome-close");
    act(() => close.focus());
    expect(applies).toBe(1);
    fireEvent.click(close);
    expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
    expect(input()).toHaveValue("42");
    expect(input()).toHaveFocus();
  });
  it.each([["changes-and-batches", "pending changes and batches"], ["operations", "pending operations"]] as const)(
    "overtaken by %s's Clear: the control that ran named, Apply again, the typed value kept (Agent 0's fourth ruling)", async (control, words) => {
      await press({ kind: "overtaken", by: "cleared", control });
      expect(line()).toBe(`Not applied: ${words} were cleared while this was being applied. Apply again.`);
      expect(input()).toHaveValue("42");
    });
  it("overtaken, the cell's value unchanged: P5, the typed value kept", async () => {
    await press({ kind: "overtaken", by: "model" }, () => fireEvent.click(screen.getByTestId("change-another-cell")));
    expect(line()).toBe("Not applied: the model changed while this change was being checked. Apply again.");
    expect(input()).toHaveValue("42");
  });
  it("overtaken, the cell's value changed under it: the cell's own C9, no region (Agent 0's second ruling, 4)", async () => {
    await press({ kind: "overtaken", by: "model" }, () => fireEvent.click(screen.getByTestId("change-this-cell")));
    expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
    expect(screen.getByRole("alert")).toHaveTextContent("This cell or project changed after editing began. Cancel and edit the current value.");
    expect(input()).toHaveValue("42");
  });

  describe("round one, B1: the cell's keyboard while a region is shown for its open edit", () => {
    const refusal = () => refusedWith(finding("A", "a", "Do b."));
    const summary = () => screen.getByTestId("table-apply-outcome-details").querySelector("summary")!;
    it("Tab from the editor goes to the region's Details and applies nothing; Shift+Tab from Details comes back and applies nothing", async () => {
      await press(refusal());
      fireEvent.keyDown(input(), { key: "Tab" });
      expect(document.activeElement).toBe(summary());
      fireEvent.keyDown(summary(), { key: "Tab", shiftKey: true });
      expect(input()).toHaveFocus();
      expect(applies).toBe(1);
      expect(input()).toHaveValue("42");
      expect(screen.getByTestId("table-apply-outcome")).toBeInTheDocument();
    });
    it("Escape in the editor, or in the region, is the edit's Cancel, and the region goes with the edit", async () => {
      await press(refusal());
      fireEvent.keyDown(input(), { key: "Escape" });
      expect(screen.queryByRole("textbox", { name: "n:0 X [m]" })).toBeNull();
      expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
      expect(applies).toBe(1);
      cleanupHarness();
      await press(refusal());
      act(() => summary().focus());
      fireEvent.keyDown(summary(), { key: "Escape" });
      expect(screen.queryByRole("textbox", { name: "n:0 X [m]" })).toBeNull();
      expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
      expect(applies).toBe(1);
    });
    it("Close takes the footer's pointer guard, and a blur that goes nowhere (WebKit's) applies nothing; Close returns to the editor", async () => {
      await press(refusal());
      const close = screen.getByTestId("table-apply-outcome-close");
      const down = createEvent.pointerDown(close);
      fireEvent(close, down);
      expect(down.defaultPrevented).toBe(true);
      act(() => input().blur());
      expect(applies).toBe(1);
      fireEvent.click(close);
      expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
      expect(input()).toHaveFocus();
      expect(input()).toHaveValue("42");
    });
    it("leaving the cell any other way still commits the edit: focus moved elsewhere with a region shown, and a blur with none", async () => {
      await press(refusal());
      act(() => screen.getByTestId("elsewhere").focus());
      expect(applies).toBe(2);
      cleanupHarness();
      applies = 0;
      render(<Harness />);
      fireEvent.doubleClick(cell());
      fireEvent.change(input(), { target: { value: "7" } });
      act(() => input().blur());
      expect(applies).toBe(1);
    });
  });

  it("round one, B2: in the compact grid the region is beneath the footer's rail, at full width, never inside it", async () => {
    await press(refusedWith(finding("A", "a", "Do b.")), undefined, true);
    const region = screen.getByTestId("table-apply-outcome");
    expect(region.closest(".table-overflow-rail")).toBeNull();
    expect(region.closest(".engineering-table-footer")).toBeNull();
    const footer = screen.getByRole("group", { name: "Node coordinates footer" });
    expect(footer.querySelector(".table-overflow-rail.enabled")).not.toBeNull();
    expect(footer.compareDocumentPosition(region) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(region.parentElement).toBe(screen.getByTestId("engineering-table"));
  });

  describe("round one, B2 (Agent 0's word): an applied change's info findings behind Details, after its warnings, never counted", () => {
    const info = finding("OP-INFO", "Noted for the record.", "", "info");
    const warn = finding("OP-WARN", "Check the support spacing.", "", "warning");
    it.each([
      ["info only", [], [info], "Applied.", ["OP-INFO (info): Noted for the record."]],
      ["warnings only", [warn], [], "Applied, with 1 warning from the engine.", ["OP-WARN (warning): Check the support spacing."]],
      ["both", [warn], [info], "Applied, with 1 warning from the engine.", ["OP-WARN (warning): Check the support spacing.", "OP-INFO (info): Noted for the record."]]
    ] as const)("%s", async (_name, warnings, infos, line, details) => {
      await press({ ...APPLIED, warnings: [...warnings], info: [...infos] } as ApplyOutcome);
      expect(screen.getByTestId("table-apply-outcome-line").textContent).toBe(line);
      expect([...screen.getByTestId("table-apply-outcome-details").querySelectorAll("p")].map((item) => item.textContent)).toEqual(details);
    });
  });

  describe("F2 and the Table view (Agent 0's rulings after the fourth and fifth launches): a bounded table's region is capped so the header and the edited row stay shown", () => {
    // jsdom has no layout: the table's, the header's, the footer's and a message's heights are given; a row is 36 px.
    const sizes = () => {
      const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
        const height = this.classList.contains("engineering-table-header-clip") ? 32 : this.classList.contains("engineering-table-footer") ? 34
          : this.classList.contains("engineering-table-message") ? 22 : 0;
        return { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: height, width: 0, height, toJSON: () => ({}) } as DOMRect;
      });
      const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
        return (this as HTMLElement).dataset?.testid === "engineering-table" ? 230 : 0;
      });
      return () => { rect.mockRestore(); client.mockRestore(); };
    };
    it("the compact grid: what the drawer's table leaves after the header, one row and the footer", async () => {
      const restore = sizes();
      try {
        await press(refusedWith(finding("A", "a", "Do b.")), undefined, true);
        // 230 - 32 (header) - 34 (footer) - 36 (the edited row) - 1 = 127 px.
        expect(screen.getByTestId("engineering-table").style.getPropertyValue("--table-outcome-cap")).toBe("127px");
      } finally { restore(); }
    });
    it("the Table view's bounded table, not compact: the same cap, less anything else in its column", async () => {
      const restore = sizes();
      try {
        await press(refusedWith(finding("A", "a", "Do b.")), undefined, false, true);
        const table = screen.getByTestId("engineering-table");
        expect(table.classList.contains("compact-table")).toBe(false);
        const messages = table.querySelectorAll(":scope > .engineering-table-message").length;
        expect(table.style.getPropertyValue("--table-outcome-cap")).toBe(`${230 - 32 - 34 - 36 - 1 - 22 * messages}px`);
      } finally { restore(); }
    });
    it("an unbounded table takes no measured cap", async () => {
      await press(refusedWith(finding("A", "a", "Do b.")));
      expect(screen.getByTestId("engineering-table").style.getPropertyValue("--table-outcome-cap")).toBe("");
    });
    it("the stylesheet takes the cap for every bounded table", () => {
      const css = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "../../../styles.css"), "utf8");
      expect(css).toMatch(/^\.engineering-table\.bounded > \.apply-outcome \{[^}]*max-height: min\(12rem, 30vh, var\(--table-outcome-cap, 12rem\)\);/m);
    });
  });

  describe("round one's second reader: SF3 and SF4", () => {
    it("SF3: a new Apply clears the earlier refusal first, before its own check or the close of an unchanged value", async () => {
      await press(refusedWith(finding("OP-A", "a", "Do b.")));
      expect(region()).toBeInTheDocument();
      fireEvent.change(input(), { target: { value: "not-a-coordinate" } });
      fireEvent.click(screen.getByRole("button", { name: "Apply" }));
      expect(input()).toHaveAttribute("aria-invalid", "true");
      expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
      cleanupHarness();
      await press(refusedWith(finding("OP-A", "a", "Do b.")));
      fireEvent.change(input(), { target: { value: "0" } });
      fireEvent.click(screen.getByRole("button", { name: "Apply" }));
      expect(screen.queryByRole("textbox", { name: "n:0 X [m]" })).toBeNull();
      expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
    });
    it("SF4: the compact grid's cap is measured again when the row density changes", async () => {
      const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
        const height = this.classList.contains("engineering-table-header-clip") ? 29 : this.classList.contains("engineering-table-footer") ? 32 : 0;
        return { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: height, width: 0, height, toJSON: () => ({}) } as DOMRect;
      });
      const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
        return (this as HTMLElement).dataset?.testid === "engineering-table" ? 200 : 0;
      });
      try {
        applies = 0;
        const shown = render(<Harness compact density="compact" />);
        fireEvent.doubleClick(cell());
        fireEvent.change(input(), { target: { value: "42" } });
        fireEvent.click(screen.getByRole("button", { name: "Apply" }));
        await act(async () => complete({ outcome: refusedWith(finding("OP-A", "a")) }));
        const cap = () => screen.getByTestId("engineering-table").style.getPropertyValue("--table-outcome-cap");
        // 200 - 29 - 32 - 30 (a compact row) - 1 = 108; at comfortable density the row is 36: 102.
        expect(cap()).toBe("108px");
        shown.rerender(<Harness compact density="comfortable" />);
        expect(cap()).toBe("102px");
      } finally { rect.mockRestore(); client.mockRestore(); }
    });
  });
});


// Agent 0's rulings after the stopped last launch (journey 36 at 1280×800, picture 3618: the compact grid's cap was 99 px,
// and Details opened showed no finding at all). jsdom has no layout: the heights are given (a header of 29 px, the footer
// 32 px, the region's first line 18 px, Details' button 18 px, Close 26 px, a finding 16 px); the drawn result is the
// relaunch's.
const tableSizes = (table: () => number, regionContent = () => 95) => {
  const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const height = this.classList.contains("engineering-table-header-clip") ? 29 : this.classList.contains("engineering-table-footer") ? 32
      : this.classList.contains("apply-outcome-text") ? 18 : this.tagName === "SUMMARY" ? 18 : this.classList.contains("apply-outcome-close") ? 26
      : this.tagName === "P" && this.parentElement?.tagName === "DETAILS" ? 16 : 0;
    return { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: height, width: 0, height, toJSON: () => ({}) } as DOMRect;
  });
  const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
    return (this as HTMLElement).dataset?.testid === "engineering-table" ? table() : 0;
  });
  const scroll = vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(function (this: Element) {
    return this.classList.contains("apply-outcome") ? regionContent() : 0;
  });
  return () => { rect.mockRestore(); client.mockRestore(); scroll.mockRestore(); };
};
const tableCap = () => screen.getByTestId("engineering-table").style.getPropertyValue("--table-outcome-cap");
const twoFindings = refusedWith(finding("A", "a", "Do b."), finding("B", "b"));
const summary = () => screen.getByTestId("table-apply-outcome-details").querySelector("summary")!;

describe("the floor at a bounded table (Agent 0's ruling after the stopped last launch, (a))", () => {
  it("the region is never capped below its first line, Details and Close", async () => {
    // The region as drawn with Details closed: its first line, Details and Close, 62 px.
    const restore = tableSizes(() => 120, () => 62);
    try {
      await press(twoFindings, undefined, true);
      // 120 - 29 - 32 - 36 - 1 = 22 px measured, under the floor of 62 px.
      expect(tableCap()).toBe("62px");
    } finally { restore(); }
  });
  it("round two, should-fix 1: the floor is the region as drawn, not its parts summed (Gemini's probe 3)", async () => {
    // The parts sum to 18 + 18 + 26 = 62 px; the region draws 76 px (its padding, borders and gaps among them).
    const restore = tableSizes(() => 120, () => 76);
    try {
      await press(twoFindings, undefined, true);
      expect(tableCap()).toBe("76px");
    } finally { restore(); }
  });
  it("where the table leaves more than the floor, the cap is what it leaves, as before", async () => {
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      expect(tableCap()).toBe(`${200 - 29 - 32 - 36 - 1}px`);
    } finally { restore(); }
  });
});

describe("the findings' popover at a bounded table (Agent 0's ruling after the stopped last launch, (b))", () => {
  it("the compact grid: with too little room, Details opens the popover; Escape returns to Details and leaves the edit open", async () => {
    const api = stubPopoverApi();
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      // A cap of 102 px around 95 px of content: 7 px of room, under the two findings (32 px) and three lines.
      fireEvent.click(summary());
      expectFindingsInPopover("table-apply-outcome");
      fireEvent.keyDown(screen.getByTestId("table-apply-outcome-popover"), { key: "Escape" });
      expectPopoverClosedToDetails("table-apply-outcome");
      // Escape there is the popover's, not the cell's Cancel.
      expect(input()).toHaveValue("42");
    } finally { restore(); api.restore(); }
  });
  it("round two, should-fix 5: Escape on the region's Close, focus outside the popover, closes the popover, not the edit", async () => {
    const api = stubPopoverApi();
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      fireEvent.click(summary());
      expectFindingsInPopover("table-apply-outcome");
      act(() => screen.getByTestId("table-apply-outcome-close").focus());
      fireEvent.keyDown(screen.getByTestId("table-apply-outcome-close"), { key: "Escape" });
      expectPopoverClosedToDetails("table-apply-outcome");
      expect(input()).toHaveValue("42");
      // A second Escape, the popover closed, is the edit's Cancel as before (round one, B1).
      fireEvent.keyDown(summary(), { key: "Escape" });
      expect(screen.queryByRole("textbox", { name: "n:0 X [m]" })).toBeNull();
    } finally { restore(); api.restore(); }
  });
  it("the compact grid's keyboard: Tab to Details, Enter opens, Escape returns, the edit still open", async () => {
    const api = stubPopoverApi();
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      expectPopoverByKeyboard("table-apply-outcome");
      expect(input()).toHaveValue("42");
    } finally { restore(); api.restore(); }
  });
  it("the edit ending closes it: the table's Cancel ends the edit, and the region and its popover go with it", async () => {
    const api = stubPopoverApi();
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      fireEvent.click(summary());
      const popover = screen.getByTestId("table-apply-outcome-popover");
      fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
      expect(screen.queryByRole("textbox", { name: "n:0 X [m]" })).toBeNull();
      expect(screen.queryByTestId("table-apply-outcome-popover")).toBeNull();
      expect(api.hidden).toContain(popover);
    } finally { restore(); api.restore(); }
  });
  it("the region's Close closes it, as Close closes the region", async () => {
    const api = stubPopoverApi();
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      fireEvent.click(summary());
      const popover = screen.getByTestId("table-apply-outcome-popover");
      fireEvent.click(screen.getByTestId("table-apply-outcome-close"));
      expect(screen.queryByTestId("table-apply-outcome-popover")).toBeNull();
      expect(api.hidden).toContain(popover);
      expect(input()).toHaveValue("42");
    } finally { restore(); api.restore(); }
  });
  it("the Table view's bounded table: the popover where the room is short, inline Details where it holds the findings", async () => {
    const api = stubPopoverApi();
    let content = 95;
    const restore = tableSizes(() => 200, () => content);
    try {
      await press(twoFindings, undefined, false, true);
      expect(screen.getByTestId("engineering-table").classList.contains("compact-table")).toBe(false);
      fireEvent.click(summary());
      expectFindingsInPopover("table-apply-outcome");
      cleanupHarness();
      // 102 - 62 = 40 px of room holds both findings (32 px): inline.
      content = 62;
      await press(twoFindings, undefined, false, true);
      fireEvent.click(summary());
      expect((screen.getByTestId("table-apply-outcome-details") as HTMLDetailsElement).open).toBe(true);
      expect(screen.getByTestId("table-apply-outcome-popover").dataset.open).toBeUndefined();
    } finally { restore(); api.restore(); }
  });
  it("where the popover API is absent, the compact grid's Details opens inline with its own scroll; it never opens nothing", async () => {
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      fireEvent.click(summary());
      expect((screen.getByTestId("table-apply-outcome-details") as HTMLDetailsElement).open).toBe(true);
    } finally { restore(); }
  });
  it("round two: where the popover API is absent, the closed popover draws nothing (no empty box in the region)", async () => {
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      const popover = screen.getByTestId("table-apply-outcome-popover");
      expect(popover.dataset.open).toBeUndefined();
      expect(popover.querySelector("p, button")).toBeNull();
      const css = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "../../../styles.css"), "utf8");
      expect(css).toMatch(/^\.apply-outcome-popover:not\(\[data-open="true"\]\) \{ display: none; \}/m);
    } finally { restore(); }
  });
  it("round two, the second reader's 8b (Agent 0 kept the inline fallback): without the popover API, the compact grid's inline findings get under one line", async () => {
    // The measurement Agent 0 keeps: 3618's proportions, a cap of 102 px around a 95 px floor, a finding 16 px tall.
    const restore = tableSizes(() => 200);
    try {
      await press(twoFindings, undefined, true);
      const cap = parseFloat(tableCap());
      const floor = 95;
      fireEvent.click(summary());
      // Inline, as ruled where the API is absent; it opens, but the room for its findings is the cap less the floor.
      expect((screen.getByTestId("table-apply-outcome-details") as HTMLDetailsElement).open).toBe(true);
      expect(cap - floor).toBe(7);
      expect(cap - floor).toBeLessThan(16);
    } finally { restore(); }
  });
  it("an unbounded table has no cap and no popover", async () => {
    const api = stubPopoverApi();
    try {
      await press(twoFindings);
      expect(screen.queryByTestId("table-apply-outcome-popover")).toBeNull();
      fireEvent.click(summary());
      expect((screen.getByTestId("table-apply-outcome-details") as HTMLDetailsElement).open).toBe(true);
    } finally { api.restore(); }
  });
});

describe("where the popover is placed (Agent 0's ruling: above the region where that clears Apply and the edited row, otherwise below)", () => {
  const view = { width: 1280, height: 768 };
  const size = { width: 480, height: 100 };
  it("3618's compact grid: the edited row and the rail's Apply lie directly above the region, so it goes above them", () => {
    const region = { top: 645, bottom: 744, left: 56, right: 896 };
    const row = { top: 576, bottom: 612, left: 56, right: 896 };
    const apply = { top: 614, bottom: 641, left: 800, right: 850 };
    expect(placeOutcomePopover(region, size, [row, apply], view)).toEqual({ top: 576 - 6 - 100, left: 56 });
  });
  it("3619's Inspector: Apply lies below the region, so it goes directly above it", () => {
    const region = { top: 607, bottom: 690, left: 908, right: 1226 };
    const apply = { top: 698, bottom: 725, left: 1150, right: 1226 };
    // Aligned to the region's left edge it would run past the window's side (908 + 480 > 1272): moved in to 792.
    expect(placeOutcomePopover(region, size, [apply], view)).toEqual({ top: 607 - 6 - 100, left: 1280 - 8 - 480 });
  });
  it("where above does not fit the window, below; where nothing clears, the place that covers least, inside the window", () => {
    expect(placeOutcomePopover({ top: 40, bottom: 80, left: 100, right: 500 }, size, [], view)).toEqual({ top: 86, left: 100 });
    const everywhere = { top: 0, bottom: 768, left: 0, right: 1280 };
    const placed = placeOutcomePopover({ top: 300, bottom: 340, left: 100, right: 500 }, size, [everywhere], view);
    expect(placed.top).toBeGreaterThanOrEqual(8);
    expect(placed.left + size.width).toBeLessThanOrEqual(1280 - 8);
  });
});

describe("round two, G1 (Agent 0): the popover does not cover the edited row in a table without a persistent editor", () => {
  it("the compact Node fields' edited row is found by its cell being edited, and the popover goes above it (3618's geometry)", async () => {
    const api = stubPopoverApi();
    const at = (top: number, bottom: number, left: number, right: number) => ({ x: left, y: top, top, bottom, left, right, width: right - left, height: bottom - top, toJSON: () => ({}) }) as DOMRect;
    const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      if (this.classList.contains("engineering-table-header-clip")) return at(0, 29, 0, 0);
      if (this.classList.contains("engineering-table-footer")) return at(0, 32, 0, 0);
      if (this.classList.contains("apply-outcome-popover")) return at(0, 100, 0, 480);
      if (this.classList.contains("apply-outcome")) return at(645, 744, 56, 896);
      if (this.getAttribute("role") === "row" && this.querySelector(".engineering-table-cell.editing")) return at(576, 612, 56, 896);
      if ((this as HTMLElement).dataset?.tableAction === "apply") return at(614, 641, 800, 850);
      return at(0, this.classList.contains("apply-outcome-text") || this.tagName === "SUMMARY" ? 18 : this.classList.contains("apply-outcome-close") ? 26
        : this.tagName === "P" && this.parentElement?.tagName === "DETAILS" ? 16 : 0, 0, 0);
    });
    const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
      return (this as HTMLElement).dataset?.testid === "engineering-table" ? 200 : 0;
    });
    const scroll = vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(function (this: Element) {
      return this.classList.contains("apply-outcome") ? 95 : 0;
    });
    try {
      await press(twoFindings, undefined, true);
      expect(document.querySelector("[data-editor-anchor]")).toBeNull();
      expect(document.querySelector(".engineering-table-cell.editing")).not.toBeNull();
      fireEvent.click(summary());
      expectFindingsInPopover("table-apply-outcome");
      // Above the region it would cover the edited row (576-612); it goes above the row: 576 - 6 - 100 = 470.
      expect(screen.getByTestId("table-apply-outcome-popover").style.top).toBe("470px");
    } finally { rect.mockRestore(); client.mockRestore(); scroll.mockRestore(); api.restore(); }
  });
});

describe("round two, should-fix 7 (Astra): a corrected cell left through its region's Details commits as leaving the table does", () => {
  it("after a refusal: 33 entered, Tab to Details, then focus out of the table applies 33; to Close or back to the cell it does not", async () => {
    await press(refusedWith(finding("OP-A", "a", "Do b.")));
    expect(applies).toBe(1);
    fireEvent.change(input(), { target: { value: "33" } });
    fireEvent.keyDown(input(), { key: "Tab" });
    const details = screen.getByTestId("table-apply-outcome-details").querySelector("summary")!;
    expect(details).toHaveFocus();
    // Within the region (its Close) and back to the cell: no apply.
    act(() => screen.getByTestId("table-apply-outcome-close").focus());
    act(() => details.focus());
    act(() => input().focus());
    expect(applies).toBe(1);
    fireEvent.keyDown(input(), { key: "Tab" });
    expect(details).toHaveFocus();
    // Out of the table, from Details: the edit is applied, as moving out of the table from the cell is.
    await act(async () => { screen.getByTestId("elsewhere").focus(); });
    expect(applies).toBe(2);
    await act(async () => complete({ outcome: APPLIED }));
    expect(cell()).toHaveTextContent("33");
  });
});

describe("leaving the table commits an open edit only from the cell or its outcome region; B4's boundaries do not", () => {
  it("after a refusal: 25 entered, Tab to Details, a header's Sort, then out of the table: nothing is applied (the boundary as it was before round three)", async () => {
    // Astra's round-three should-fix (R5), recorded and not repaired: leaving from a header's Sort is not leaving from
    // the outcome region, and the table's chrome and controls do not commit (B4).
    await press(refusedWith(finding("OP-A", "a", "Do b.")));
    expect(applies).toBe(1);
    fireEvent.change(input(), { target: { value: "25" } });
    fireEvent.keyDown(input(), { key: "Tab" });
    expect(screen.getByTestId("table-apply-outcome-details").querySelector("summary")).toHaveFocus();
    const sort = screen.getByRole("button", { name: /^Sort Y/ });
    act(() => sort.focus());
    fireEvent.click(sort);
    expect(applies).toBe(1);
    await act(async () => { screen.getByTestId("elsewhere").focus(); });
    expect(applies).toBe(1);
    // The editor is still open with the draft: nothing was applied and nothing was cancelled.
    expect(input()).toHaveValue("25");
  });
  it("an editor left on the footer's Cancel, then focus out of the table: the draft stays unapplied", async () => {
    applies = 0;
    render(<Harness />);
    fireEvent.doubleClick(cell());
    fireEvent.change(input(), { target: { value: "17" } });
    const cancel = screen.getByRole("button", { name: "Cancel" });
    act(() => cancel.focus());
    expect(cancel).toHaveFocus();
    expect(applies).toBe(0);
    await act(async () => { screen.getByTestId("elsewhere").focus(); });
    expect(applies).toBe(0);
    // The editor is still open with the draft: nothing was applied and nothing was cancelled.
    expect(input()).toHaveValue("17");
  });
  it("Escape at the focused Sort cancels the edit before any focus move, and leaving the table afterwards applies nothing", async () => {
    // The close (the bounded reader): Escape is sent to the element that has focus, the header's Sort, not to Details.
    await press(refusedWith(finding("OP-A", "a", "Do b.")));
    fireEvent.change(input(), { target: { value: "25" } });
    fireEvent.keyDown(input(), { key: "Tab" });
    const sort = screen.getByRole("button", { name: /^Sort Y/ });
    act(() => sort.focus());
    expect(sort).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: "Escape" });
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByTestId("table-apply-outcome")).toBeNull();
    await act(async () => { screen.getByTestId("elsewhere").focus(); });
    expect(applies).toBe(1);
    expect(cell()).not.toHaveTextContent("25");
  });
});
