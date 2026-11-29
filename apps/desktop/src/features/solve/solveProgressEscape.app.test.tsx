import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));

import { App } from "../../App";
import { getLocalStorageCapability } from "../../services/projectService";
import { loadDesignKnowledge } from "../../services/previewService";
import { createNativeMechanicsReplay, REPLAY_COMMANDS } from "../../test/nativeMechanicsReplay";

// DEL-07-07 REQ-014 in the whole window (review of #625, finding 3, and the lane's decision): the
// ended solve card stays open until the person dismisses it. Escape closes it only with focus in the
// card, and that Escape closes the card and nothing else; an Escape pressed anywhere else, whatever
// else is open, never closes the card. (An open in-app menu cannot be shown with an ended card: the
// desktop application uses the system's menus and draws no in-app menu, and the browser build, which
// draws one, cannot solve.)
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  invokeMock.mockReset();
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
});

function menuCommand(command: string) {
  act(() => { window.dispatchEvent(new CustomEvent("openpipestress-native-menu-command", { detail: command })); });
}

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
  if (screen.getByTestId("workspace-section-solve").classList.contains("inactive")) menuCommand("view.section.solve");
  const run = within(screen.getByTestId("workspace-section-solve")).getByTestId("run-mechanics-preview");
  await waitFor(() => expect(run).toBeEnabled());
  fireEvent.click(run);
  await waitFor(() => expect(screen.getByTestId("solve-progress-panel")).toHaveAttribute("data-state", "completed"), { timeout: 30_000 });
}

const cardOpen = () => screen.queryByTestId("solve-progress-panel") !== null;
const analyzeOpen = () => !screen.getByTestId("workspace-section-solve").classList.contains("inactive");

describe("the ended solve card and Escape", () => {
  it("never closes on an Escape pressed outside it: with nothing else open, Analyze, the Issues drawer, a status popover, or Box Select armed", async () => {
    await solvedApp();

    // Analyze open: the Escape closes the page, not the card.
    expect(analyzeOpen()).toBe(true);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(analyzeOpen()).toBe(false);
    expect(cardOpen()).toBe(true);

    // Nothing else open.
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(cardOpen()).toBe(true);

    // The Issues drawer open, the Escape pressed on its own Close control.
    fireEvent.click(screen.getByTestId("rail-issues"));
    const drawer = screen.getByTestId("issues-home");
    const drawerControl = within(drawer).queryAllByRole("button")[0] ?? drawer;
    drawerControl.focus();
    fireEvent.keyDown(drawerControl, { key: "Escape" });
    expect(screen.queryByTestId("issues-home")).toBeNull();
    expect(cardOpen()).toBe(true);

    // A status chip's popover open, the Escape pressed on the chip and then with focus moved off it.
    const chip = screen.getByTestId("status-pill-mechanics");
    fireEvent.click(chip);
    expect(screen.getByTestId("status-pill-mechanics-popover")).toBeInTheDocument();
    chip.focus();
    fireEvent.keyDown(chip, { key: "Escape" });
    expect(cardOpen()).toBe(true);
    fireEvent.click(chip);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(cardOpen()).toBe(true);

    // Box Select armed (jsdom draws no 3D view, so no pointer rectangle can be started here; the
    // card takes no Escape from outside itself in any state, so none is needed to show it).
    const box = screen.queryByTestId("viewport-box-select");
    if (box) {
      fireEvent.click(box);
      fireEvent.keyDown(document.body, { key: "Escape" });
      expect(cardOpen()).toBe(true);
    }
  });

  // The loads templates menu marks the Escape that closes it as handled: its focus goes back to its
  // own button, and the workspace's Escape (which would move focus elsewhere) does not act as well.
  it("leaves the card open and focus on Templates when an Escape closes the loads templates menu", async () => {
    await solvedApp();
    fireEvent.click(screen.getByTestId("rail-stage-loads"));
    const templates = await screen.findByTestId("load-manager-templates");
    fireEvent.click(templates);
    expect(templates).toHaveAttribute("aria-expanded", "true");
    const item = screen.getByTestId("load-manager-template-seismic");
    item.focus();
    fireEvent.keyDown(item, { key: "Escape" });
    expect(templates).toHaveAttribute("aria-expanded", "false");
    expect(document.activeElement).toBe(templates);
    expect(cardOpen()).toBe(true);
  });

  it("closes, with focus in it, on Escape, and nothing else closes with it; focus lands on something a keyboard user can use", async () => {
    await solvedApp();
    fireEvent.click(screen.getByTestId("rail-issues"));
    expect(analyzeOpen()).toBe(true);
    // jsdom draws nothing; give every element a box so the card's "can take focus now" test can pass.
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({ x: 0, y: 0, width: 40, height: 20, top: 0, left: 0, right: 40, bottom: 20, toJSON: () => ({}) } as DOMRect);
    const close = screen.getByTestId("solve-progress-close");
    close.focus();
    fireEvent.keyDown(close, { key: "Escape" });
    expect(cardOpen()).toBe(false);
    expect(analyzeOpen()).toBe(true);
    expect(screen.getByTestId("issues-home")).toBeInTheDocument();
    // Focus came to the card from nowhere in particular, so it goes to the current stage's rail button.
    expect(document.activeElement?.getAttribute("data-testid")).toMatch(/^rail-stage-/);
  });
});
