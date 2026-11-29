// PR 626 third-round review item 1: a headline's Show focus belongs to the result that supplied it.
// Two solves through the App, whose rows share ids (the same replayed model); the second's displacement
// extremes are changed so that the node first shown is no longer the largest (the reviewer's
// reproduction). After the second solve neither summary marks a cell until Show is chosen again, and
// then only the new headline's own value.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("./test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { App } from "./App";
import { getLocalStorageCapability } from "./services/projectService";
import { loadDesignKnowledge } from "./services/previewService";
import { createNativeMechanicsReplay, REPLAY_COMMANDS } from "./test/nativeMechanicsReplay";
import * as native from "./services/nativeResult";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

const marked = () => [...document.querySelectorAll('.displacement-extremes-table-scroll [data-focused="true"], .support-load-table-scroll [data-focused="true"]')];

it("drops the Show focus of one result when another is shown, in both summaries", async () => {
  const storage = await getLocalStorageCapability();
  const knowledge = await loadDesignKnowledge();
  const mechanics = createNativeMechanicsReplay({ profile: "preview" });
  // The second solve's displacement extremes: the node first shown holds 1 mm, every other 40 mm.
  const summaryOf = native.boundSummary;
  const changed = new Map<unknown, unknown>();
  let firstJob = "";
  let firstNode = "";
  vi.spyOn(native, "boundSummary").mockImplementation((result, model) => {
    const summary = summaryOf(result, model);
    if (!summary || !result || !native.isNativeResult(result)) return summary;
    const job = native.nativeCustody(result).jobId;
    if (!firstJob) firstJob = job;
    if (job === firstJob || !firstNode) return summary;
    if (changed.has(summary)) return changed.get(summary) as typeof summary;
    const extremes = structuredClone(summary.header.tables.displacement_extremes) as { nodes: { nodeId: string; values: Record<string, ({ value: number } | null)[]> }[] };
    for (const node of extremes.nodes) for (const column of ["ux", "uy", "uz"]) for (const slot of node.values[column]) if (slot) slot.value = node.nodeId === firstNode ? 1 : 40;
    const newer = { ...summary, header: { ...summary.header, tables: { ...summary.header.tables, displacement_extremes: extremes } } };
    changed.set(summary, newer);
    return newer;
  });
  invokeMock.mockImplementation((command: string, args?: unknown, options?: unknown) =>
    command === "get_local_storage_capability" ? Promise.resolve(storage)
      : command === "load_design_knowledge" ? Promise.resolve(knowledge)
        : command === "sync_native_shell_state" ? Promise.resolve(null)
          : REPLAY_COMMANDS.includes(command) ? mechanics.invoke(command, args, options)
            : Promise.reject(new Error(`not replayed: ${command}`)));
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  const go = (name: string) => act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: `view.section.${name}` })); });
  const solve = async () => {
    go("solve");
    const run = within(screen.getByTestId("workspace-section-solve")).getByTestId("run-mechanics-preview");
    await waitFor(() => expect(run).toBeEnabled());
    fireEvent.click(run);
  };

  render(<App />);
  await screen.findByTestId("workspace-toolbar");
  await solve();
  const key = await screen.findByTestId("key-results-panel", {}, { timeout: 20000 });
  fireEvent.keyDown(within(key).getByTestId("key-results-results-table"), { key: "Escape" });
  go("results");
  fireEvent.click(await screen.findByTestId("results-headline-displacement-show"));
  fireEvent.click(await screen.findByTestId("results-headline-support-force-show"));
  await waitFor(() => expect(marked()).toHaveLength(2));
  const first = marked().find((cell) => cell.closest(".displacement-extremes-table-scroll"))!.getAttribute("data-testid")!;
  firstNode = /^displacement-extremes-cell-(.*)-(ux|uy|uz)-(max|min)$/.exec(first)![1];

  await solve();
  await waitFor(() => expect(mechanics.disposed()).toHaveLength(1), { timeout: 20000 });
  go("results");
  await waitFor(() => expect(screen.getByTestId("results-headline-displacement-value")).toHaveTextContent("40 mm"), { timeout: 20000 });
  expect(marked()).toEqual([]);

  fireEvent.click(screen.getByTestId("results-headline-displacement-show"));
  await waitFor(() => expect(marked()).toHaveLength(1));
  expect(marked()[0].getAttribute("data-testid")).not.toBe(first);
  expect(marked()[0].textContent).toMatch(/^40 mm/);
}, 60000);
