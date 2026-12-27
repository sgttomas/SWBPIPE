import { render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UnsavedChangesPrompt } from "./UnsavedChangesPrompt";
import { NO_UNAPPLIED_WORK, type UnappliedWork } from "./unsavedChangesGuard";

// The prompt's words for every combination of what is at stake (DEL-07-11 REQ-006), the empty one
// included (work that was at stake went away while it was open): one short paragraph per kind and per
// reason the reopen will refuse a record (in the requeue rule's own words), a paragraph saying what the
// third button gives up where a save is offered, and the three choices with short labels in one row.

const KINDS = ["edited", "queued", "refused", "refusedTwoReasons", "rows", "editedRows"] as const;
const PERSON = "This stored record writes a value only you enter (a flexibility factor k, a SIF or another component modifier), and its author cannot be verified after reopening. Enter the value again in the component inspector.";
const SELF_WEIGHT = "This stored record is a self-weight refresh that carries an after value too large to check. It was not queued for review; the record stays stored and nothing of yours is lost. Refresh the self-weight from the model instead.";

function stake(kinds: readonly string[]): { edited: boolean; unapplied: UnappliedWork } {
  const has = (kind: string) => kinds.includes(kind);
  const refused = [
    ...(has("refused") || has("refusedTwoReasons") ? [{ reason: PERSON, count: 1, standing: "passed" as const }] : []),
    ...(has("refusedTwoReasons") ? [{ reason: SELF_WEIGHT, count: 2, standing: "passed" as const }] : [])
  ];
  return {
    edited: has("edited"),
    unapplied: {
      runSheetRows: has("rows") ? 2 : 0,
      runSheetEditedRows: has("editedRows") ? 1 : 0,
      queuedChanges: has("queued") ? 2 : 0,
      enterAgainChanges: refused.reduce((sum, group) => sum + group.count, 0),
      refused
    }
  };
}

const show = (edited: boolean, unapplied: UnappliedWork, verb = "quit") => render(<UnsavedChangesPrompt prompt={{ action: "Quitting SWBPIPE", verb, consequence: "Quitting SWBPIPE closes the working model.", edited, unapplied, opener: null, choose: vi.fn() }} />);
const buttons = () => within(screen.getByTestId("unsaved-changes-actions")).getAllByRole("button").map((button) => button.textContent);

describe("the unsaved-changes prompt's words, in every combination", () => {
  const combinations: string[][] = Array.from({ length: 2 ** KINDS.length - 1 }, (_, mask) => KINDS.filter((_, bit) => ((mask + 1) >> bit) & 1))
    .filter((kinds) => !(kinds.includes("refused") && kinds.includes("refusedTwoReasons")));
  it.each(combinations.map((kinds) => [kinds.join(" + "), kinds] as const))("%s", (_label, kinds) => {
    const { edited, unapplied } = stake(kinds);
    const view = show(edited, unapplied);
    const detail = screen.getByTestId("unsaved-changes-detail");
    const saves = edited || kinds.includes("queued") || unapplied.refused.length > 0;
    const paragraphs = within(detail).getAllByRole("paragraph", { hidden: true });
    const expected = 1 + (kinds.includes("queued") ? 1 : 0) + unapplied.refused.length + (kinds.includes("rows") ? 1 : 0) + (kinds.includes("editedRows") ? 1 : 0) + (saves ? 1 : 0);
    expect(paragraphs).toHaveLength(expected);
    // Each reason the reopen will give is its own paragraph, in the rule's own words.
    for (const group of unapplied.refused) expect(within(detail).getByText((text) => text.includes(group.reason))).toBeInTheDocument();
    if (kinds.includes("queued")) expect(screen.getByTestId("unsaved-changes-queued")).toHaveTextContent("2 queued changes are not in the model. A save keeps them with the project as records to queue again after reopening.");
    // Where a save is offered the third button is "Quit without saving", and what it gives up is said.
    expect(buttons()).toEqual(saves
      ? ["Cancel", "Save Local Project, then quit", "Quit without saving"]
      : ["Cancel", expect.stringMatching(/^Discard (it|them) and quit$/)]);
    if (saves) {
      const without = screen.getByTestId("unsaved-changes-without");
      expect(without).toHaveTextContent(/^Without saving, /);
      expect(without.textContent!.includes("the model's unsaved edits")).toBe(edited);
      expect(without.textContent!.includes("the run sheet's work")).toBe(kinds.includes("rows") || kinds.includes("editedRows"));
      expect(without.textContent!.includes("queued changes are kept only as far as an earlier save wrote them")).toBe(kinds.includes("queued") || unapplied.refused.length > 0);
    } else {
      expect(screen.queryByTestId("unsaved-changes-without")).not.toBeInTheDocument();
    }
    for (const paragraph of screen.queryAllByTestId("unsaved-changes-enter-again")) expect(paragraph).toHaveTextContent(/Cancel to go back and apply (it|them)\.$/);
    view.unmount();
  });

  // Rule b (A11): what Cancel offers follows what the records can do. Only records the operation engine
  // passed are offered to apply; refused ones are to be corrected or removed; unchecked ones validated.
  it.each([
    ["passed", /Cancel to go back and apply it\.$/],
    ["refused", /Cancel to go back to it in the review queue; the operation engine refuses it as it stands, so correct or remove it there\.$/],
    ["unknown", /Cancel to go back to it in the review queue and validate it there\.$/]
  ] as const)("a refused record whose engine standing is %s is offered the remedy it allows", (standing, remedy) => {
    const view = show(false, { ...NO_UNAPPLIED_WORK, enterAgainChanges: 1, refused: [{ reason: PERSON, count: 1, standing }] });
    expect(screen.getByTestId("unsaved-changes-enter-again")).toHaveTextContent(remedy);
    if (standing !== "passed") expect(screen.getByTestId("unsaved-changes-enter-again")).not.toHaveTextContent(/apply/);
    view.unmount();
  });

  it.each([["quit", "Quit without saving"], ["open it", "Open without saving"], ["create it", "Create without saving"], ["close it", "Close without saving"]])("the third button for %s reads %s", (verb, label) => {
    show(false, { ...NO_UNAPPLIED_WORK, queuedChanges: 1 }, verb);
    expect(buttons()[2]).toBe(label);
  });

  it("with nothing at stake any longer it says so, offers no save and nothing to discard, and does not claim unsaved edits", () => {
    show(false, NO_UNAPPLIED_WORK);
    expect(screen.getByRole("alertdialog")).toHaveAccessibleName("Nothing is at stake now");
    expect(screen.getByTestId("unsaved-changes-detail")).toHaveTextContent("Quitting SWBPIPE closes the working model. Nothing entered would be lost.");
    expect(screen.getByTestId("unsaved-changes-detail")).not.toHaveTextContent(/unsaved edits/);
    expect(buttons()).toEqual(["Cancel", "Quit"]);
  });
});
