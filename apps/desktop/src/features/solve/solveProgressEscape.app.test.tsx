import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { App } from "../../App";
import { getLocalStorageCapability } from "../../services/projectService";
import { loadDesignKnowledge } from "../../services/previewService";
import { createNativeMechanicsReplay, REPLAY_COMMANDS } from "../../test/nativeMechanicsReplay";

// DEL-07-07 REQ-014 in the whole window (review of #625, finding 3): the ended solve card stays open
// until the person dismisses it. One Escape does one thing, and the card is last in line: an Escape
// that closes a page or the Issues drawer does not also close the card; one that nothing else takes
// does. Closing it keeps keyboard focus on something a person can continue from.
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  invokeMock.mockReset();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

async function solvedApp() {
  const storage = await getLocalStorageCapability();
  const knowledge = await loadDesignKnowledge();
  const mechanics = createNativeMechanicsReplay({ profile: "preview" });
  invokeMock.mockImplementation((command: string, args?: unknown, options?: unknown) => {
    if (command === "get_local_storage_capability") return Promise.resolve(storage);
    if (command === "load_design_knowledge") return Promise.resolve(knowledge);
    if (command === "sync_native_shell_state") return Promise.resolve(null);
    if (REPLAY_COMMANDS.includes(command)) return mechanics.invoke(command, args, options);
    return Promise.reject(new Error(`NATIVE_APP_REPLAY_COMMAND_UNSUPPORTED: ${command}`));
  });
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  render(<App />);
  await screen.findByTestId("workspace-toolbar");
  const solve = screen.getByTestId("workspace-section-solve");
  if (solve.classList.contains("inactive")) {
    act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: "view.section.solve" })); });
  }
  const run = within(screen.getByTestId("workspace-section-solve")).getByTestId("run-mechanics-preview");
  await waitFor(() => expect(run).toBeEnabled());
  fireEvent.click(run);
  await waitFor(() => expect(screen.getByTestId("solve-progress-panel")).toHaveAttribute("data-state", "completed"), { timeout: 30_000 });
}

describe("the ended solve card in the window's Escape order", () => {
  it("leaves the card open while an Escape closes the Analyze page and the Issues drawer, then closes it on an Escape nothing else takes", async () => {
    await solvedApp();
    expect(screen.getByTestId("workspace-section-solve")).not.toHaveClass("inactive");
    fireEvent.click(screen.getByTestId("rail-issues"));
    expect(screen.getByTestId("issues-home")).toBeInTheDocument();

    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(screen.queryByTestId("issues-home")).toBeNull();
    expect(screen.getByTestId("workspace-section-solve")).toHaveClass("inactive");
    expect(screen.getByTestId("solve-progress-panel")).toBeInTheDocument();

    // Nothing else is open now, so the card takes the next Escape, as its Close advertises.
    expect(screen.getByTestId("solve-progress-close")).toHaveAttribute("aria-keyshortcuts", "Escape");
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(screen.queryByTestId("solve-progress-panel")).toBeNull();
  });

  it("returns focus from the card's Close to something a keyboard user can continue from, never the page's body", async () => {
    await solvedApp();
    const close = screen.getByTestId("solve-progress-close");
    close.focus();
    fireEvent.keyDown(close, { key: "Escape" });
    expect(screen.queryByTestId("solve-progress-panel")).toBeNull();
    expect(document.activeElement).not.toBe(document.body);
    expect(document.activeElement?.isConnected).toBe(true);
  });
});
