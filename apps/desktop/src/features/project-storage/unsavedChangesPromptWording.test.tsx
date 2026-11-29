import { render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UnsavedChangesPrompt } from "./UnsavedChangesPrompt";
import type { UnappliedWork } from "./unsavedChangesGuard";

// The prompt's words for every combination of what is at stake (DEL-07-11 REQ-006): one short paragraph per kind,
// the three choices with short labels in one row, and the Save button described by what a save does not keep.

const KINDS = ["edited", "queued", "enterAgain", "rows", "editedRows"] as const;

function stake(kinds: readonly string[]): { edited: boolean; unapplied: UnappliedWork } {
  const has = (kind: string) => kinds.includes(kind);
  return {
    edited: has("edited"),
    unapplied: {
      runSheetRows: has("rows") ? 2 : 0,
      runSheetEditedRows: has("editedRows") ? 1 : 0,
      queuedChanges: has("queued") ? 1 : 0,
      enterAgainChanges: has("enterAgain") ? 1 : 0,
      enterAgainUnsaved: has("enterAgain") ? 1 : 0
    }
  };
}

describe("the unsaved-changes prompt's words, in every combination", () => {
  const combinations: string[][] = Array.from({ length: 2 ** KINDS.length - 1 }, (_, mask) => KINDS.filter((_, bit) => ((mask + 1) >> bit) & 1));
  it.each(combinations.map((kinds) => [kinds.join(" + "), kinds] as const))("%s", (_label, kinds) => {
    const { edited, unapplied } = stake(kinds);
    const view = render(<UnsavedChangesPrompt prompt={{ action: "Quitting SWBPIPE", verb: "quit", consequence: "Quitting SWBPIPE closes the working model.", edited, unapplied, opener: null, choose: vi.fn() }} />);
    const detail = screen.getByTestId("unsaved-changes-detail");
    const paragraphs = within(detail).getAllByRole("paragraph", { hidden: true });
    const expected = 1 + ["queued", "enterAgain", "rows", "editedRows"].filter((kind) => kinds.includes(kind)).length;
    expect(paragraphs).toHaveLength(expected);
    // Each paragraph is short: at most two sentences, apart from the opening one.
    for (const paragraph of paragraphs.slice(1)) expect((paragraph.textContent ?? "").split(". ").length).toBeLessThanOrEqual(3);
    const buttons = within(screen.getByTestId("unsaved-changes-actions")).getAllByRole("button");
    const saves = edited || kinds.includes("queued") || kinds.includes("enterAgain");
    expect(buttons.map((button) => button.textContent)).toEqual(["Cancel", ...(saves ? ["Save Local Project, then quit"] : []), expect.stringMatching(/^Discard (edits|everything|it|them) and quit$/)]);
    if (saves && (kinds.includes("rows") || kinds.includes("editedRows") || kinds.includes("enterAgain"))) {
      expect(screen.getByTestId("unsaved-changes-save").getAttribute("aria-describedby")).toBeTruthy();
    }
    if (kinds.includes("enterAgain")) expect(screen.getByTestId("unsaved-changes-enter-again")).toHaveTextContent("Cancel to go back and apply it.");
    view.unmount();
  });
});
