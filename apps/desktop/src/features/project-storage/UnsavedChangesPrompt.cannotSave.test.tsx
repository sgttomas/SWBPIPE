// DEL-07-07, PR 689 round two's S3 (Agent 0): in a window that can no longer save, the unsaved-edits prompt says no
// paragraph of the queued changes the reopen will refuse; the queued sentence's count includes them. Gemini's NIT 2: two
// refused groups whose sentences match no longer share a React key. The native host is mocked at the invoke boundary.
import { render, screen } from "@testing-library/react";
import { act } from "react";
import { afterEach, expect, it, vi } from "vitest";

const host = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: host }));

import { invokeWithIngress } from "../../services/nativeIngress";
import { UnsavedChangesPrompt } from "./UnsavedChangesPrompt";
import type { UnappliedWork } from "./unsavedChangesGuard";

afterEach(() => host.mockReset());

const reason = "Queued change targets a missing pipe.";
const work: UnappliedWork = { runSheetRows: 0, runSheetEditedRows: 0, queuedChanges: 1, enterAgainChanges: 3, refused: [{ reason, count: 2, standing: "passed" }, { reason, count: 1, standing: "refused" }] };
const show = () => render(<UnsavedChangesPrompt prompt={{ action: "Quitting SWBPIPE", verb: "quit", consequence: "Quitting SWBPIPE closes the working model.", edited: true, unapplied: work, opener: null, choose: vi.fn() }} />);

it("S3: no refused-group paragraph in a window that can no longer save; the queued count includes them", async () => {
  const warn = vi.spyOn(console, "error").mockImplementation(() => undefined);
  show();
  expect(screen.getAllByTestId("unsaved-changes-enter-again")).toHaveLength(2);
  expect(screen.getByTestId("unsaved-changes-queued").textContent).toBe("1 queued change is not in the model. A save keeps it with the project as a record to queue again after reopening.");
  host.mockImplementation(async (command: string) => { throw { code: "INVALID_REQUEST", message: `INGRESS-RAW-BODY-REQUIRED: send \`${command}\`'s arguments as raw UTF-8 JSON bytes.` }; });
  await act(async () => { await invokeWithIngress("write_project_autosave", { canonicalText: "{}", claimedModelHash: "h" }).catch(() => undefined); });
  expect(screen.queryAllByTestId("unsaved-changes-enter-again")).toHaveLength(0);
  expect(screen.getByTestId("unsaved-changes-queued").textContent).toBe("4 queued changes are not in the model.");
  expect(screen.getByTestId("unsaved-changes-detail").textContent).not.toContain(reason);
  expect(warn.mock.calls.flat().join(" ")).not.toMatch(/same key/);
  warn.mockRestore();
});
