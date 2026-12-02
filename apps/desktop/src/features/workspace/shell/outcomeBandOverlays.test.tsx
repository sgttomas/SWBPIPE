// DEL-07-11 REQ-011 (Agent 0): with a band of each height standing, each control of the band (the statement's Close, the
// notice's Close, and Details where present) is not covered by any overlay. The band sits in the page's flow directly under
// the toolbar; it publishes its rendered height on the shell (`--layout-outcome-band`), and every overlay placed from the
// toolbar's foot adds it (styles.css): the Key results card's top, and the tallest the Issues drawer and the Solve progress
// card may grow from the window's foot.
//
// The method: jsdom lays nothing out, so each band slot's height is given (the heights the launched window draws: one line
// at 1280; the statement and the notice together at 1024 and at 1280, about six lines), the band's own measurement
// publishes their sum on the shell, and each overlay's extent is computed from the stylesheet's declared values (the
// tokens and styles.css loaded, read through getComputedStyle) against that published height and the window's height. A
// control of the band lies between the toolbar's foot and the band's foot; an overlay covers none of them when its top is
// at or below the band's foot. The launched walkthrough's pictures are the check of the drawn window.
//
// Overlays left alone, with the reason: the full-window modals (the app menu's, the status chip's, the replace prompt's and
// the toolkit's backdrops, and the toolkit's command dialog on its backdrop) hold the window, and the band is not
// operable under them; the context menu and the select and enum listboxes are placed at the pointer or their own control
// and close on the next interaction; the agent strip and the report output status are in the flow, below the band.
import { act, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { WorkspaceSessionProvider } from "../WorkspaceSessionContext";
import type { WorkspaceSession } from "../workspaceSession";
import { INITIAL_PROJECT_STATUS, commandBegun, noticeSaid, published, type ProjectStatus } from "../projectStatus";
import { notDone } from "../projectOutcome";
import { ProjectOutcomeBand } from "./ProjectOutcomeBand";

const TOKENS = readFileSync(resolve(process.cwd(), "src/tokens.css"), "utf8");
const STYLES = readFileSync(resolve(process.cwd(), "src/styles.css"), "utf8");
const sheets: HTMLStyleElement[] = [];
beforeEach(() => {
  for (const text of [TOKENS, STYLES]) {
    const sheet = document.createElement("style");
    sheet.textContent = text;
    document.head.appendChild(sheet);
    sheets.push(sheet);
  }
});
afterEach(() => {
  for (const sheet of sheets.splice(0)) sheet.remove();
  vi.restoreAllMocks();
});

/** The layout tokens, as tokens.css declares them on :root. */
const TOKEN = Object.fromEntries([...TOKENS.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((match) => [match[1], match[2].trim()]));

/** A declared length (`calc`, `min`, `var` with its fallback, px and vh) as a number of pixels in a window `vh` high. */
function pixels(expression: string, vars: Record<string, string>, vh: number): number {
  let text = expression;
  for (let guard = 0; /var\(/.test(text) && guard < 20; guard += 1) {
    text = text.replace(/var\(--([\w-]+)(?:,\s*([^()]*))?\)/g, (_all, name: string, fallback?: string) => vars[name] ?? TOKEN[name] ?? fallback ?? "NaN");
  }
  const arithmetic = text
    .replace(/(-?\d*\.?\d+)d?vh/g, (_all, n: string) => String((Number(n) * vh) / 100))
    .replace(/(-?\d*\.?\d+)px/g, "$1")
    .replace(/calc\(/g, "(")
    .replace(/min\(/g, "Math.min(")
    .replace(/max\(/g, "Math.max(");
  if (!/^[\d.\s+\-*/(),]+$/.test(arithmetic.replace(/Math\.(min|max)/g, ""))) throw new Error(`not a length this test reads: ${expression} -> ${arithmetic}`);
  return Function(`"use strict"; return (${arithmetic});`)() as number;
}

type Slots = { statement: number; notice: number | null; details?: boolean };

function Shell({ slots }: { slots: Slots }) {
  const [status, setStatus] = useState<ProjectStatus>(() => {
    let next = published(INITIAL_PROJECT_STATUS, "save_failed", notDone("Save failed: invented."), slots.details ? "INVENTED-CODE: invented detail." : null, 1, null, 0);
    if (slots.notice !== null) next = noticeSaid(next, "The stored run was not opened: invented.", slots.details ? "Invented detail." : null, "withheld-run", 2, 0, false);
    return next;
  });
  const session = {
    project: {
      projectStatus: status, projectNotice: status.notice,
      closeProjectStatement: () => setStatus((prev) => ({ ...prev, statement: null })),
      closeProjectNotice: () => setStatus((prev) => ({ ...prev, notice: null })),
      beginProjectCommand: () => setStatus(commandBegun)
    }
  } as unknown as WorkspaceSession;
  return (
    <WorkspaceSessionProvider session={session}>
      <section className="app-shell" data-testid="shell">
        <header className="shell-toolbar" />
        <ProjectOutcomeBand promptOpen={false} />
        <div className="shell-body" />
        <div className="key-results-panel" data-testid="overlay-key-results" />
        <div className="workspace-drawer issues-drawer" data-testid="overlay-issues-drawer" />
        <div className="solve-progress-panel" data-testid="overlay-solve-progress" />
      </section>
      <button type="button" data-testid="next-command" onClick={() => setStatus(commandBegun)}>Next</button>
    </WorkspaceSessionProvider>
  );
}

/** The band's slots drawn at the given heights. */
function drawSlots(slots: Slots) {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const height = this.dataset.testid === "project-outcome-band" ? slots.statement : this.dataset.testid === "project-notice-band" ? slots.notice ?? 0 : 0;
    return { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: height, width: 0, height, toJSON: () => ({}) } as DOMRect;
  });
}

/** Each overlay's top, in a window `vh` high: placed from the toolbar's foot, or the tallest it may grow from the window's foot. */
function overlayTops(vh: number) {
  const shell = screen.getByTestId("shell");
  const vars = { "layout-outcome-band": shell.style.getPropertyValue("--layout-outcome-band") || "0px" };
  const style = (id: string) => getComputedStyle(screen.getByTestId(id));
  const keyResults = style("overlay-key-results");
  const drawer = style("overlay-issues-drawer");
  const progress = style("overlay-solve-progress");
  for (const declared of [keyResults.top, drawer.bottom, drawer.maxHeight, progress.bottom, progress.maxHeight]) expect(declared).not.toBe("");
  return {
    "Key results card": pixels(keyResults.top, vars, vh),
    "Issues drawer at its tallest": vh - pixels(drawer.bottom, vars, vh) - pixels(drawer.maxHeight, vars, vh),
    "Solve progress card at its tallest": vh - pixels(progress.bottom, vars, vh) - pixels(progress.maxHeight, vars, vh)
  };
}

const TOOLBAR = Number.parseFloat(TOKEN["layout-toolbar"]);

const CASES: ReadonlyArray<{ name: string; slots: Slots; width: number; height: number }> = [
  { name: "a one-line statement alone, at 1280", slots: { statement: 37, notice: null }, width: 1280, height: 790 },
  { name: "the statement and the notice together at the narrow width (1024), with Details", slots: { statement: 82, notice: 61, details: true }, width: 1024, height: 768 },
  { name: "the statement and the notice together at 1280, six lines", slots: { statement: 92, notice: 60 }, width: 1280, height: 790 },
  { name: "the statement and the notice together at 1024 in a short window", slots: { statement: 82, notice: 61 }, width: 1024, height: 600 },
  // The tallest band: both slots with Details opened at the narrow width, in a window at the desktop's minimum height
  // (tauri.conf.json: 800). Only here does the Solve progress card's tallest reach up to the band.
  { name: "both slots with Details opened, at the narrow width and the minimum height", slots: { statement: 180, notice: 90, details: true }, width: 1024, height: 800 }
];

describe("no overlay covers a control of the band (DEL-07-11 REQ-011, Agent 0)", () => {
  it.each(CASES)("$name", ({ slots, width, height }) => {
    Object.defineProperty(window, "innerWidth", { configurable: true, value: width });
    Object.defineProperty(window, "innerHeight", { configurable: true, value: height });
    drawSlots(slots);
    render(<Shell slots={slots} />);
    const band = slots.statement + (slots.notice ?? 0);
    // The band publishes what it draws.
    expect(screen.getByTestId("shell").style.getPropertyValue("--layout-outcome-band")).toBe(`${band}px`);
    // Its controls, all of them between the toolbar's foot and the band's foot.
    const controls = [screen.getByTestId("project-outcome-band-close"), ...(slots.notice !== null ? [screen.getByTestId("project-notice-band-close")] : []),
      ...[...document.querySelectorAll<HTMLElement>(".shell-outcome-band-details > summary")]];
    expect(controls.length).toBe(1 + (slots.notice !== null ? 1 : 0) + (slots.details ? 1 + (slots.notice !== null ? 1 : 0) : 0));
    const bandFoot = TOOLBAR + band;
    for (const [overlay, top] of Object.entries(overlayTops(height))) {
      expect({ overlay, coversTheBand: top < bandFoot }).toEqual({ overlay, coversTheBand: false });
    }
  });

  it("closed, the band publishes nothing, and each overlay returns to its place under the toolbar", () => {
    const slots = { statement: 92, notice: 60 };
    drawSlots(slots);
    render(<Shell slots={slots} />);
    expect(overlayTops(790)["Key results card"]).toBe(TOOLBAR + 152 + 12);
    act(() => { screen.getByTestId("project-outcome-band-close").click(); });
    act(() => { screen.getByTestId("project-notice-band-close").click(); });
    expect(screen.queryByTestId("project-outcome-band")).toBeNull();
    expect(screen.queryByTestId("project-notice-band")).toBeNull();
    expect(screen.getByTestId("shell").style.getPropertyValue("--layout-outcome-band")).toBe("");
    expect(overlayTops(790)["Key results card"]).toBe(TOOLBAR + 12);
  });
});
