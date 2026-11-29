import { render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UnsavedChangesPrompt } from "./UnsavedChangesPrompt";
import type { UnappliedWork } from "./unsavedChangesGuard";

// The prompt's words for every combination of what is at stake (DEL-07-11 REQ-006): one short paragraph per kind
// and per reason the reopen will refuse a record (in the requeue rule's own words), the three choices with short
// labels in one row, and the Save button described by what a save does not keep.

const KINDS = ["edited", "queued", "refused", "refusedTwoReasons", "rows", "editedRows"] as const;
const PERSON = "This stored record writes a value only you enter (a flexibility factor k, a SIF or another component modifier), and its author cannot be verified after reopening. Enter the value again in the component inspector.";
const SELF_WEIGHT = "This stored record is a self-weight refresh that carries an after value too large to check. It was not queued for review; the record stays stored and nothing of yours is lost. Refresh the self-weight from the model instead.";

function stake(kinds: readonly string[]): { edited: boolean; unapplied: UnappliedWork } {
  const has = (kind: string) => kinds.includes(kind);
  const refused = [
    ...(has("refused") || has("refusedTwoReasons") ? [{ reason: PERSON, count: 1, unsaved: 1 }] : []),
    ...(has("refusedTwoReasons") ? [{ reason: SELF_WEIGHT, count: 2, unsaved: 0 }] : [])
  ];
  return {
    edited: has("edited"),
    unapplied: {
      runSheetRows: has("rows") ? 2 : 0,
      runSheetEditedRows: has("editedRows") ? 1 : 0,
      queuedChanges: has("queued") ? 1 : 0,
      enterAgainChanges: refused.reduce((sum, group) => sum + group.count, 0),
      enterAgainUnsaved: refused.reduce((sum, group) => sum + group.unsaved, 0),
      refused
    }
  };
}

describe("the unsaved-changes prompt's words, in every combination", () => {
  const combinations: string[][] = Array.from({ length: 2 ** KINDS.length - 1 }, (_, mask) => KINDS.filter((_, bit) => ((mask + 1) >> bit) & 1))
    .filter((kinds) => !(kinds.includes("refused") && kinds.includes("refusedTwoReasons")));
  it.each(combinations.map((kinds) => [kinds.join(" + "), kinds] as const))("%s", (_label, kinds) => {
    const { edited, unapplied } = stake(kinds);
    const view = render(<UnsavedChangesPrompt prompt={{ action: "Quitting SWBPIPE", verb: "quit", consequence: "Quitting SWBPIPE closes the working model.", edited, unapplied, opener: null, choose: vi.fn() }} />);
    const detail = screen.getByTestId("unsaved-changes-detail");
    const paragraphs = within(detail).getAllByRole("paragraph", { hidden: true });
    const expected = 1 + (kinds.includes("queued") ? 1 : 0) + unapplied.refused.length + (kinds.includes("rows") ? 1 : 0) + (kinds.includes("editedRows") ? 1 : 0);
    expect(paragraphs).toHaveLength(expected);
    // Each reason the reopen will give is its own paragraph, in the rule's own words.
    for (const group of unapplied.refused) expect(within(detail).getByText((text) => text.includes(group.reason))).toBeInTheDocument();
    const buttons = within(screen.getByTestId("unsaved-changes-actions")).getAllByRole("button");
    const saves = edited || kinds.includes("queued") || unapplied.enterAgainUnsaved > 0;
    expect(buttons.map((button) => button.textContent)).toEqual(["Cancel", ...(saves ? ["Save Local Project, then quit"] : []), expect.stringMatching(/^Discard (edits|everything|it|them) and quit$/)]);
    if (saves && (kinds.includes("rows") || kinds.includes("editedRows") || unapplied.refused.length)) {
      expect(screen.getByTestId("unsaved-changes-save").getAttribute("aria-describedby")).toBeTruthy();
    }
    for (const paragraph of screen.queryAllByTestId("unsaved-changes-enter-again")) expect(paragraph).toHaveTextContent(/Cancel to go back and apply (it|them)\.$/);
    view.unmount();
  });
});
