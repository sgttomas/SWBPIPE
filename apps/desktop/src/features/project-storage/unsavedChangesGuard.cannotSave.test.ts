// DEL-07-07, PR 689 round one's B1 (Agent 0's step-0 answer 2): the unsaved-edits prompt's sentences in a window that can
// no longer write. No save is offered there, and no check or apply can be carried out, so nothing is said of what a save
// would keep, and no remedy is named that the window cannot carry out. Outside that state each sentence is as before.
import { describe, expect, it } from "vitest";
import { atStakeSentences, draftedRowsSentence, editedRowsSentence, queuedChangesSentence, queuedStakeSentences, refusedSentence, withdrawnSentence } from "./unsavedChangesGuard";

const group = { count: 2, reason: "Queued change targets a missing pipe.", standing: "passed" as const };

describe("the unsaved-edits prompt's sentences in a window that can no longer save (round one, B1)", () => {
  it("queued changes: the first sentence only", () => {
    expect(queuedChangesSentence(2, true)).toBe("2 queued changes are not in the model.");
    expect(queuedChangesSentence(1, true)).toBe("1 queued change is not in the model.");
    expect(queuedChangesSentence(2)).toContain("A save keeps them");
  });

  // Round two's S3 (Agent 0): the refused groups' paragraph is not said in this state; the queued sentence's count
  // includes their changes, which `queuedChanges` counts apart.
  it("refused groups: no paragraph of their own; the queued sentence counts their changes", () => {
    const work = { runSheetRows: 0, runSheetEditedRows: 0, queuedChanges: 1, enterAgainChanges: 3, refused: [group, { ...group, count: 1, reason: "Another reason." }] };
    expect(queuedStakeSentences(work, true, true)).toEqual({ queued: "4 queued changes are not in the model.", refused: [] });
    expect(queuedStakeSentences({ ...work, queuedChanges: 0 }, true, true)).toEqual({ queued: "3 queued changes are not in the model.", refused: [] });
    expect(atStakeSentences(work, false, true)).toEqual(["4 queued changes are not in the model."]);
    expect(queuedStakeSentences(work).refused).toHaveLength(2);
    expect(queuedStakeSentences({ ...work, queuedChanges: 0 }).queued).toBe("");
    expect(refusedSentence(group)).toContain("A save keeps only their records. Cancel to go back and apply them.");
  });

  // Round two (Gemini's NIT 3, Agent 0): the toolbar's withdrawn sentence names no preparing again in this state.
  it("withdrawn batches: no \"prepare it again\"", () => {
    expect(withdrawnSentence(["batch:a"], true)).toBe("Withdrawn when the project was saved as a new project: queued batch batch:a, prepared on the old project's model.");
    expect(withdrawnSentence(["batch:a"])).toBe("Withdrawn when the project was saved as a new project: queued batch batch:a, prepared on the old project's model; prepare it again.");
  });

  it("drafted rows: not queued, and cannot be queued in this window", () => {
    expect(draftedRowsSentence(2, true, true)).toBe("2 drafted run sheet rows are not queued, and cannot be queued in this window.");
    expect(draftedRowsSentence(1, true, true)).toBe("1 drafted run sheet row is not queued, and cannot be queued in this window.");
    expect(draftedRowsSentence(2)).toContain("Cancel to go back and queue them.");
  });

  it("applied rows with edits: ending at \"The sheet cannot queue them.\"", () => {
    expect(editedRowsSentence(2, true)).toBe("2 applied run sheet rows have edits not applied. The sheet cannot queue them.");
    expect(editedRowsSentence(2)).toBe("2 applied run sheet rows have edits not applied. The sheet cannot queue them, so no save keeps them.");
  });
});
