// Outcomes of a person's Apply, as the session returns them to the control (applyOutcome.ts), for tests of the places.
import { act, createEvent, fireEvent, screen } from "@testing-library/react";
import { expect } from "vitest";
import type { ApplyFinding, ApplyOutcome } from "../features/workspace/applyOutcome";

export const APPLIED: ApplyOutcome = Object.freeze({ kind: "applied", warnings: [], resultsCleared: false, notice: null });
export const finding = (code: string, message: string, remediation = "", severity = "blocking", affected_refs: string[] = []): ApplyFinding =>
  ({ code, severity, message, remediation, affected_refs });
export const refusedWith = (...findings: ApplyFinding[]): ApplyOutcome => ({ kind: "refused", findings, step: null, ranStep: false });

/** The window's state as the session returns it for a thrown `Error` with this message: `failure` its native text,
 * `sentence` the edit's own native sentence (the error's message, as PR 689's panel line takes it). */
export const WINDOW_SENTENCE = "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send the arguments as raw bytes";
export const WINDOW: ApplyOutcome = Object.freeze({ kind: "window", failure: `Error: ${WINDOW_SENTENCE}`, sentence: WINDOW_SENTENCE });

/**
 * The window's state at a place (Agent 0's ruling on commit 17): the ruled short form with no code element; Details, in
 * the band's form (ProjectOutcomeBand.tsx), is in the keyboard's order and opens by Enter and by Space, and the text it
 * reveals is the edit's own native sentence word for word and nothing else; no title or description attribute carries it;
 * the region itself keeps tabIndex -1 (programmatic focus only).
 *
 * What this shows, and what it does not (round one's second reader, SF5): jsdom does not move focus on Tab and performs no
 * key's default action (a summary's Enter and Space open nothing in it), and no keyboard emulator is a dependency here.
 * So the order is read from the document as a browser's sequential navigation takes it, as ProjectOutcomeBand.test.tsx
 * does; each key is sent and must reach the summary with its default action not prevented, by the product or anything
 * above it; and the opening itself is then made by the click a browser's summary makes of that key (Enter on its keydown,
 * Space on its keyup). Opening by the key rests on the summary element's native behaviour, which jsdom cannot show.
 */
export function expectWindowDetailsByKeyboard(testId: string, sentence = WINDOW_SENTENCE) {
  const region = screen.getByTestId(testId);
  expect(region.tabIndex).toBe(-1);
  expect(screen.queryByTestId(`${testId}-code`)).toBeNull();
  expect(region.hasAttribute("title") || region.hasAttribute("aria-description")).toBe(false);
  expect(region.querySelector("[title], [aria-description]")).toBeNull();
  const details = screen.getByTestId(`${testId}-details`) as HTMLDetailsElement;
  const summary = details.querySelector("summary")!;
  expect(summary.textContent).toBe("Details");
  // A summary is focusable, and its details' toggle, where it is its details element's first child.
  expect(details.firstElementChild).toBe(summary);
  const sequential = [...document.querySelectorAll<HTMLElement>("a[href], button, input, select, textarea, summary, [tabindex]")]
    .filter((element) => element.getAttribute("tabindex") !== "-1" && !(element as HTMLButtonElement).disabled && !element.closest("[hidden], [inert]"));
  expect(sequential).toContain(summary);
  expect(sequential).not.toContain(region);
  const revealed = () => [...details.children].filter((child) => child !== summary).map((child) => child.textContent);
  for (const key of ["Enter", " "]) {
    if (details.open) fireEvent.click(summary);
    expect(details.open).toBe(false);
    act(() => summary.focus());
    expect(document.activeElement).toBe(summary);
    const down = createEvent.keyDown(summary, { key });
    fireEvent(summary, down);
    expect(down.defaultPrevented).toBe(false);
    if (key !== "Enter") {
      const up = createEvent.keyUp(summary, { key });
      fireEvent(summary, up);
      expect(up.defaultPrevented).toBe(false);
    }
    fireEvent.click(summary);
    expect(details.open).toBe(true);
    expect(revealed()).toEqual([sentence]);
    expect(details.textContent).toBe(`Details${sentence}`);
  }
}

/** jsdom has no layout and no `scrollIntoView`: a stand-in on Element's prototype that records, for each call, the
 * element, its options and where focus was at that moment. `restore` puts the prototype back as it was. */
export function watchScrollIntoView() {
  const calls: { element: Element; options: unknown; focused: Element | null }[] = [];
  const prototype = Element.prototype as { scrollIntoView?: unknown };
  const had = Object.prototype.hasOwnProperty.call(prototype, "scrollIntoView");
  const before = prototype.scrollIntoView;
  prototype.scrollIntoView = function (this: Element, options?: unknown) { calls.push({ element: this, options, focused: document.activeElement }); };
  return {
    of: (element: Element) => calls.filter((call) => call.element === element),
    restore: () => { if (had) prototype.scrollIntoView = before; else delete prototype.scrollIntoView; }
  };
}

/** Agent 0's ruling on the region in view: after a press, the region is brought into view once, by the smallest scroll
 * (block and inline nearest), after focus was placed on the pressed control, and focus is left there. */
export function expectBroughtIntoViewOnce(watch: ReturnType<typeof watchScrollIntoView>, testId: string, control: Element) {
  const calls = watch.of(screen.getByTestId(testId));
  expect(calls.map((call) => call.options)).toEqual([{ block: "nearest", inline: "nearest" }]);
  expect(calls[0].focused).toBe(control);
  expect(document.activeElement).toBe(control);
}
