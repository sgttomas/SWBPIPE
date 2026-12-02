// DEL-07-11 REQ-011 (Agent 0): with a band of each height standing, each control of the band (the statement's Close, the
// notice's Close, and Details where present) is not covered by any overlay. The band sits in the page's flow directly under
// the toolbar (and, in the browser preview, under the in-window menu above it); it publishes its measured foot on the shell
// (`--layout-outcome-band-bottom`, its bottom edge in the window), and every overlay placed from the toolbar's foot starts
// below it (styles.css): the Key results card's top, and the tallest the Issues drawer and the Solve progress card (running
// or finished) may grow from the window's foot.
//
// The method: jsdom lays nothing out, so each element's rectangle is given, as the launched window draws them (the
// in-window menu, the toolbar, and the band's slots: one line at 1280; both slots at 1024 and at 1280; both with Details
// opened at the narrow width and the 800-high minimum window); the band's own measurement publishes its foot, and each
// overlay's extent is computed from the stylesheet's declared values (the tokens and styles.css loaded, read through
// getComputedStyle) against that foot and the window's height. A control of the band lies between the toolbar's foot and
// the band's foot; an overlay covers none of them when its top is at or below the band's foot. A resize is driven as the
// browser drives it: the slot grows (Details opened after mount) and the ResizeObserver reports it. The launched
// walkthrough's pictures are the check of the drawn window.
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
import { INITIAL_PROJECT_STATUS, noticeSaid, published, type ProjectStatus } from "../projectStatus";
import { notDone } from "../projectOutcome";
import { asSaid } from "../outcomeWords";
import { ProjectOutcomeBand } from "./ProjectOutcomeBand";

const TOKENS = readFileSync(resolve(process.cwd(), "src/tokens.css"), "utf8");
const STYLES = readFileSync(resolve(process.cwd(), "src/styles.css"), "utf8");
const sheets: HTMLStyleElement[] = [];
/** The ResizeObservers the band makes, as the browser would hold them. */
const observers: Array<{ callback: () => void; observed: Element[] }> = [];
class FakeResizeObserver {
  private entry: { callback: () => void; observed: Element[] };
  constructor(callback: () => void) { this.entry = { callback, observed: [] }; observers.push(this.entry); }
  observe(element: Element) { this.entry.observed.push(element); }
  unobserve() {}
  disconnect() { this.entry.observed = []; }
}
beforeEach(() => {
  for (const text of [TOKENS, STYLES]) {
    const sheet = document.createElement("style");
    sheet.textContent = text;
    document.head.appendChild(sheet);
    sheets.push(sheet);
  }
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
});
afterEach(() => {
  for (const sheet of sheets.splice(0)) sheet.remove();
  observers.splice(0);
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

/** The layout tokens, as tokens.css declares them on :root. */
const TOKEN = Object.fromEntries([...TOKENS.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((match) => [match[1], match[2].trim()]));
const TOOLBAR = Number.parseFloat(TOKEN["layout-toolbar"]);
/** The browser preview's in-window menu bar above the toolbar, as the launched preview draws it. */
const MENU = 29;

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

type Layout = { menu: boolean; statement: number; notice: number | null; details?: boolean };

function Shell({ layout }: { layout: Layout }) {
  const [status, setStatus] = useState<ProjectStatus>(() => {
    let next = published(INITIAL_PROJECT_STATUS, "save_failed", notDone("Save failed: invented.", asSaid("Save failed: invented.", layout.details ? "INVENTED-CODE: invented detail." : null)), layout.details ? "INVENTED-CODE: invented detail." : null, 1, null, 0);
    if (layout.notice !== null) next = noticeSaid(next, "The stored run was not opened: invented.", asSaid("The stored run was not opened: invented.", layout.details ? "Invented detail." : null), layout.details ? "Invented detail." : null, "withheld-run", 2, 0, false);
    return next;
  });
  const session = {
    project: {
      projectStatus: status, projectNotice: status.notice,
      closeProjectStatement: () => setStatus((prev) => ({ ...prev, statement: null })),
      closeProjectNotice: () => setStatus((prev) => ({ ...prev, notice: null }))
    }
  } as unknown as WorkspaceSession;
  return (
    <WorkspaceSessionProvider session={session}>
      <section className="app-shell" data-testid="shell">
        {layout.menu ? <nav className="app-menu-bar" data-testid="menu" /> : null}
        <header className="shell-toolbar" data-testid="toolbar" />
        <ProjectOutcomeBand promptOpen={false} />
        <div className="shell-body" />
        <div className="key-results-panel" data-testid="overlay-key-results" />
        <div className="workspace-drawer issues-drawer" data-testid="overlay-issues-drawer" />
        <div className="solve-progress-panel" data-testid="overlay-solve-progress" />
        <div className="solve-progress-panel finished" data-testid="overlay-solve-progress-finished" />
      </section>
    </WorkspaceSessionProvider>
  );
}

/** Each element drawn at its rectangle, top to bottom: the menu, the toolbar, the statement, the notice. */
function draw(layout: Layout) {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const toolbarTop = layout.menu ? MENU : 0;
    const statementTop = toolbarTop + TOOLBAR;
    const noticeTop = statementTop + layout.statement;
    const span: Record<string, [number, number]> = {
      menu: [0, MENU],
      toolbar: [toolbarTop, TOOLBAR],
      "project-outcome-band": [statementTop, layout.statement],
      "project-notice-band": [noticeTop, layout.notice ?? 0]
    };
    const [top, height] = span[this.dataset.testid ?? ""] ?? [0, 0];
    return { x: 0, y: top, top, left: 0, right: 0, bottom: top + height, width: 0, height, toJSON: () => ({}) } as DOMRect;
  });
}
const bandFoot = (layout: Layout) => (layout.menu ? MENU : 0) + TOOLBAR + layout.statement + (layout.notice ?? 0);

/** Each overlay's top, in a window `vh` high: placed from the toolbar's foot, or the tallest it may grow from the window's foot. */
function overlayTops(vh: number) {
  const shell = screen.getByTestId("shell");
  const published = shell.style.getPropertyValue("--layout-outcome-band-bottom");
  const vars: Record<string, string> = published ? { "layout-outcome-band-bottom": published } : {};
  const style = (id: string) => getComputedStyle(screen.getByTestId(id));
  const keyResults = style("overlay-key-results");
  const drawer = style("overlay-issues-drawer");
  const progress = style("overlay-solve-progress");
  const finished = style("overlay-solve-progress-finished");
  for (const declared of [keyResults.top, drawer.bottom, drawer.maxHeight, progress.bottom, progress.maxHeight, finished.maxHeight]) expect(declared).not.toBe("");
  return {
    "Key results card": pixels(keyResults.top, vars, vh),
    "Issues drawer at its tallest": vh - pixels(drawer.bottom, vars, vh) - pixels(drawer.maxHeight, vars, vh),
    "Solve progress card at its tallest": vh - pixels(progress.bottom, vars, vh) - pixels(progress.maxHeight, vars, vh),
    "finished Solve progress card at its tallest": vh - pixels(finished.bottom, vars, vh) - pixels(finished.maxHeight, vars, vh)
  };
}
function expectNoneCovers(foot: number, vh: number) {
  for (const [overlay, top] of Object.entries(overlayTops(vh))) {
    expect({ overlay, coversTheBand: top < foot }).toEqual({ overlay, coversTheBand: false });
  }
}

const CASES: ReadonlyArray<{ name: string; layout: Layout; width: number; height: number }> = [
  { name: "a one-line statement alone, at 1280", layout: { menu: false, statement: 37, notice: null }, width: 1280, height: 790 },
  { name: "a one-line statement alone, under the browser preview's in-window menu", layout: { menu: true, statement: 37, notice: null }, width: 1280, height: 790 },
  { name: "the statement and the notice together at the narrow width (1024), with Details", layout: { menu: false, statement: 82, notice: 61, details: true }, width: 1024, height: 768 },
  { name: "the statement and the notice together at 1280, six lines", layout: { menu: false, statement: 92, notice: 60 }, width: 1280, height: 790 },
  { name: "the statement and the notice together at 1024, under the in-window menu, in a short window", layout: { menu: true, statement: 82, notice: 61 }, width: 1024, height: 600 },
  // The tallest bands: both slots with Details opened at the narrow width, in a window at the desktop's minimum height
  // (tauri.conf.json: 800). Here the Solve progress card's tallest, running or finished, reaches up to the band.
  { name: "both slots with Details opened, at the narrow width and the minimum height", layout: { menu: false, statement: 180, notice: 90, details: true }, width: 1024, height: 800 },
  { name: "both slots with Details opened and long, under the in-window menu, at the minimum height", layout: { menu: true, statement: 180, notice: 290, details: true }, width: 1024, height: 800 }
];

describe("no overlay covers a control of the band (DEL-07-11 REQ-011, Agent 0)", () => {
  it.each(CASES)("$name", ({ layout, width, height }) => {
    Object.defineProperty(window, "innerWidth", { configurable: true, value: width });
    Object.defineProperty(window, "innerHeight", { configurable: true, value: height });
    draw(layout);
    render(<Shell layout={layout} />);
    // The band publishes where it ends.
    expect(screen.getByTestId("shell").style.getPropertyValue("--layout-outcome-band-bottom")).toBe(`${bandFoot(layout)}px`);
    // Its controls, all of them between the toolbar's foot and the band's foot.
    const controls = [screen.getByTestId("project-outcome-band-close"), ...(layout.notice !== null ? [screen.getByTestId("project-notice-band-close")] : []),
      ...[...document.querySelectorAll<HTMLElement>(".shell-outcome-band-details > summary")]];
    expect(controls.length).toBe(1 + (layout.notice !== null ? 1 : 0) + (layout.details ? 1 + (layout.notice !== null ? 1 : 0) : 0));
    expectNoneCovers(bandFoot(layout), height);
  });

  it("a slot that grows after it is shown (Details opened) moves every overlay below its new foot, through the ResizeObserver", () => {
    const layout: Layout = { menu: false, statement: 82, notice: 61, details: true };
    draw(layout);
    render(<Shell layout={layout} />);
    expect(screen.getByTestId("shell").style.getPropertyValue("--layout-outcome-band-bottom")).toBe(`${bandFoot(layout)}px`);
    // Details opened: the statement is 120px taller, and the browser reports the resize.
    const grown: Layout = { ...layout, statement: layout.statement + 120 };
    vi.restoreAllMocks();
    draw(grown);
    const watching = observers.filter((entry) => entry.observed.length > 0);
    expect(watching.length).toBeGreaterThan(0);
    act(() => { for (const entry of watching) entry.callback(); });
    expect(screen.getByTestId("shell").style.getPropertyValue("--layout-outcome-band-bottom")).toBe(`${bandFoot(grown)}px`);
    expectNoneCovers(bandFoot(grown), 800);
  });

  it("closed, the band publishes nothing, and each overlay returns to its place under the toolbar", () => {
    const layout: Layout = { menu: false, statement: 92, notice: 60 };
    draw(layout);
    render(<Shell layout={layout} />);
    expect(overlayTops(790)["Key results card"]).toBe(bandFoot(layout) + 12);
    act(() => { screen.getByTestId("project-outcome-band-close").click(); });
    act(() => { screen.getByTestId("project-notice-band-close").click(); });
    expect(screen.queryByTestId("project-outcome-band")).toBeNull();
    expect(screen.queryByTestId("project-notice-band")).toBeNull();
    expect(screen.getByTestId("shell").style.getPropertyValue("--layout-outcome-band-bottom")).toBe("");
    expect(overlayTops(790)["Key results card"]).toBe(TOOLBAR + 12);
  });
});
