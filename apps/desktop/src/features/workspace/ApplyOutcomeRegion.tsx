import { type DependencyList, type KeyboardEvent, type MouseEvent, useId, useLayoutEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import type { Said } from "./outcomeWords";

/** One outcome said at a control: its words, whether it is an alert (an outcome that did not apply) or a status, and a
 * sequence that is new for each press, so the same words said twice are said again and focus is placed again. */
export type ShownOutcome = Readonly<{ said: Said; alert: boolean; seq: number }>;

let nextSeq = 0;

/** The nearest ancestor of `element` that scrolls its content (overflow-y auto or scroll), or null. */
export function scrollParent(element: HTMLElement): HTMLElement | null {
  for (let node = element.parentElement; node; node = node.parentElement) {
    if (/(auto|scroll)/.test(getComputedStyle(node).overflowY)) return node;
  }
  return null;
}

/**
 * Agent 0's ruling after journey 36's fourth launch (F1, F2): the control that was pressed and the thing being edited
 * stay in view, and the region yields and scrolls inside itself. A place whose region sits with its control in a bounded
 * pane measures what the pane leaves the region (`available`, in px, or null for no measure) and writes it to the CSS
 * custom property `property` on `host`; the stylesheet's max-height takes the least of it and the region's own cap. It is
 * measured when `active` turns on and on each change of `deps`, and again whenever `observe()` is resized or the window is.
 */
export function useMeasuredCap(active: boolean, host: () => HTMLElement | null, property: string, available: () => number | null,
  observe: () => Element | null, deps: DependencyList) {
  useLayoutEffect(() => {
    const target = host();
    if (!active || !target) return;
    const measure = () => {
      const value = available();
      if (value === null) target.style.removeProperty(property);
      else target.style.setProperty(property, `${Math.max(0, Math.floor(value))}px`);
    };
    measure();
    const watched = observe();
    const observer = watched && typeof ResizeObserver !== "undefined" ? new ResizeObserver(measure) : null;
    if (watched) observer?.observe(watched);
    window.addEventListener("resize", measure);
    return () => { observer?.disconnect(); window.removeEventListener("resize", measure); target.style.removeProperty(property); };
    // Measured again on the region's own changes, given by `deps`; the callbacks read refs.
  }, [active, ...deps]);
}
/**
 * Agent 0's ruling after the stopped last launch, (a): a capped region is never capped below its floor, what it needs
 * before any finding: its first line, the Details control and Close, with its own padding, borders and gaps. `closeBeside`
 * measures the form where Close sits at the end of Details' row (the Inspector, where the floor does not fit otherwise).
 */
export function outcomeFloor(region: HTMLElement, closeBeside = false): number {
  const style = getComputedStyle(region);
  const edges = [style.paddingTop, style.paddingBottom, style.borderTopWidth, style.borderBottomWidth].reduce((sum, value) => sum + (parseFloat(value) || 0), 0);
  const height = (element: Element | null) => element?.getBoundingClientRect().height ?? 0;
  const line = height(region.querySelector(":scope > .apply-outcome-text"));
  const summary = height(region.querySelector(":scope > .apply-outcome-details > summary"));
  const close = height(region.querySelector(":scope > .apply-outcome-close"));
  const rows = (closeBeside ? [line, Math.max(summary, close)] : [line, summary, close]).filter((value) => value > 0);
  return edges + rows.reduce((sum, value) => sum + value, 0) + (parseFloat(style.rowGap) || 0) * Math.max(0, rows.length - 1);
}

/**
 * The floor as the region is drawn now (Agent 0's ruling after the Inspector-step launch at ef03fe1683): never summed from
 * its parts, which a layout does not always stack as they add up. With Details closed, the region's own content height
 * (its scrollHeight) and borders; with Details open, down to the lowest of its first line, Details' button and Close.
 * The caller lifts the region's cap first, so nothing of the floor is clipped while it is read.
 */
export function drawnFloor(region: HTMLElement): number {
  const style = getComputedStyle(region);
  const borders = (parseFloat(style.borderTopWidth) || 0) + (parseFloat(style.borderBottomWidth) || 0);
  const details = region.querySelector<HTMLDetailsElement>(":scope > .apply-outcome-details");
  if (!details?.open) return region.scrollHeight + borders;
  const top = region.getBoundingClientRect().top - region.scrollTop;
  const parts = [region.querySelector(":scope > .apply-outcome-text"), details.querySelector(":scope > summary"), region.querySelector(":scope > .apply-outcome-close")];
  const lowest = Math.max(0, ...parts.filter((part): part is Element => part !== null).map((part) => part.getBoundingClientRect().bottom - top));
  return lowest + (parseFloat(style.paddingBottom) || 0) + (parseFloat(style.borderBottomWidth) || 0);
}

type Box = Readonly<{ top: number; left: number; bottom: number; right: number }>;
const overlap = (a: Box, b: Box) => Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left)) * Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));

/**
 * Where the findings' popover goes (Agent 0's ruling, (b)): above the region, moved up past anything it must not cover
 * (the pressed Apply, the edited row, which in the compact grid lie directly above the region); otherwise below it, moved
 * down past them; where neither fits the window, beside the region, right then left; where nothing clears, the place
 * that covers least. Every place is kept `margin` px inside the window.
 */
export function placeOutcomePopover(region: Box, size: Readonly<{ width: number; height: number }>, avoid: readonly Box[],
  view: Readonly<{ width: number; height: number }>, gap = 6, margin = 8): { top: number; left: number } {
  const { width, height } = size;
  const boxOf = ({ top, left }: { top: number; left: number }) => ({ top, left, bottom: top + height, right: left + width });
  const covered = (place: { top: number; left: number }) => avoid.reduce((sum, box) => sum + overlap(boxOf(place), box), 0);
  // Moved past each thing it would cover, in the one direction, until it covers none (or has passed them all).
  const slide = (start: { top: number; left: number }, up: boolean) => {
    let place = start;
    for (let step = 0; step < avoid.length; step += 1) {
      const hit = avoid.find((box) => overlap(boxOf(place), box) > 0);
      if (!hit) break;
      place = { ...place, top: up ? hit.top - gap - height : hit.bottom + gap };
    }
    return place;
  };
  // Above and below keep the region's left edge, moved in where it would run past the window's side.
  const across = Math.max(margin, Math.min(region.left, view.width - margin - width));
  const candidates = [
    slide({ top: region.top - gap - height, left: across }, true),
    slide({ top: region.bottom + gap, left: across }, false),
    { top: region.bottom - height, left: region.right + gap },
    { top: region.bottom - height, left: region.left - gap - width }
  ];
  const clamp = ({ top, left }: { top: number; left: number }) => ({
    top: Math.max(margin, Math.min(top, view.height - margin - height)),
    left: Math.max(margin, Math.min(left, view.width - margin - width))
  });
  const fits = ({ top, left }: { top: number; left: number }) => top >= margin && left >= margin && top + height <= view.height - margin && left + width <= view.width - margin;
  const clear = candidates.find((place) => fits(place) && covered(place) === 0);
  if (clear) return clear;
  return candidates.map(clamp).reduce((best, place) => (covered(place) < covered(best) ? place : best));
}

/** A new shown outcome (each press's own sequence). */
export const shownOutcome = (said: Said, alert: boolean): ShownOutcome => ({ said, alert, seq: ++nextSeq });

/**
 * DEL-07-11 REQ-002 (the silent Apply, Agent 0's decisions): the region at the control that was pressed. It takes the
 * band's form (ProjectOutcomeBand.tsx), so a person reads a refusal one way everywhere: the first line in a person's
 * words with the code as its last text, and the engine's findings word for word behind Details in the same region. It is
 * an alert for an outcome that did not apply and a status for one that applied.
 *
 * Focus stays on the pressed control, or goes to this region if that control is gone or cannot take it; it never drops
 * to the body. While the request ran the control was disabled, and a disabled control loses focus to the body, so focus
 * is put back once: on the control as soon as it can take it, meanwhile on the region. A focus the person moved
 * elsewhere is left where it is. Close closes the region and returns focus to the control, or to `fallback`.
 *
 * Once focus is placed for a new outcome, the region is brought into view by the smallest scroll (block and inline
 * nearest), focus untouched, once for each press and never on a re-render (Agent 0's ruling on the region in view): a
 * region beneath a control at the bottom edge of its panel would otherwise land out of sight.
 */
export function ApplyOutcomeRegion({ shown, control, fallback, onClose, testId, label = "Outcome of Apply", onKeyDown, keepFocusOnPointer = false, capProperty, avoid }: {
  shown: ShownOutcome;
  /** The control that was pressed, as it now is (null when it is no longer rendered). */
  control: () => HTMLElement | null;
  /** Where Close returns focus when the control is gone. */
  fallback?: () => HTMLElement | null;
  onClose?: () => void;
  testId: string;
  label?: string;
  /** Keys pressed inside the region, for a place that owns how its keyboard moves through it (the table cell's edit). */
  onKeyDown?: (event: KeyboardEvent<HTMLElement>) => void;
  /** A pointer on Close does not move focus (the table footer's own guard), so an open edit is not left by it. */
  keepFocusOnPointer?: boolean;
  /** A capped region's measured cap (the custom property its place writes on an ancestor): where the findings would have
   * too little room inline, Details opens them in a popover (Agent 0's ruling after the stopped last launch, (b)). */
  capProperty?: string;
  /** What the popover must not cover where it can avoid it: the pressed Apply, the edited row. */
  avoid?: () => readonly (Element | null)[];
}) {
  const region = useRef<HTMLElement>(null);
  // The press whose focus is still to be placed.
  const placing = useRef<number | null>(null);
  const placed = useRef<number | null>(null);
  const scrolled = useRef<number | null>(null);
  if (placed.current !== shown.seq && placing.current !== shown.seq) placing.current = shown.seq;
  useLayoutEffect(() => {
    if (placing.current !== shown.seq) return;
    const active = document.activeElement;
    const ours = active === null || active === document.body || active === region.current;
    const target = control();
    const usable = target !== null && target.isConnected && !(target as HTMLButtonElement).disabled && !target.closest("[hidden], [inert]");
    if (usable) {
      // The person's own move during the wait is left alone; the pressed control itself still holding focus is fine.
      if (ours) target.focus();
      placing.current = null;
      placed.current = shown.seq;
      return;
    }
    if (ours && region.current && active !== region.current) region.current.focus();
    if (target === null || !target.isConnected) {
      placing.current = null;
      placed.current = shown.seq;
    }
  });
  useLayoutEffect(() => {
    if (scrolled.current === shown.seq || !region.current) return;
    scrolled.current = shown.seq;
    region.current.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  });
  // (b) The findings' popover: the native one the table's Info uses, manual (no light dismiss), in the top layer so no
  // clipping ancestor cuts it. Where the popover API is absent, Details opens inline with its own scroll.
  const details = useRef<HTMLDetailsElement>(null);
  const popover = useRef<HTMLDivElement>(null);
  const popoverId = useId();
  const [popoverSeq, setPopoverSeq] = useState<number | null>(null);
  const popoverOpen = popoverSeq !== null && popoverSeq === shown.seq;
  const hidePopover = () => {
    const element = popover.current;
    if (element && typeof element.hidePopover === "function") { try { element.hidePopover(); } catch { /* already hidden */ } }
  };
  const closePopover = (returnFocus: boolean) => {
    hidePopover();
    setPopoverSeq(null);
    if (returnFocus) details.current?.querySelector<HTMLElement>(":scope > summary")?.focus();
  };
  useLayoutEffect(() => {
    const element = popover.current;
    const owner = region.current;
    if (!popoverOpen || !element || !owner || typeof element.showPopover !== "function") return;
    try { element.showPopover(); } catch { /* already shown */ }
    const place = () => {
      const box = owner.getBoundingClientRect();
      element.style.width = `${Math.min(Math.max(box.width, 280), 480, Math.max(0, window.innerWidth - 16))}px`;
      const size = element.getBoundingClientRect();
      const keep = [...(avoid?.() ?? []), owner.querySelector(":scope > .apply-outcome-text"), owner.querySelector(":scope > .apply-outcome-details > summary")]
        .filter((item): item is Element => item !== null).map((item) => item.getBoundingClientRect());
      const { top, left } = placeOutcomePopover(box, { width: size.width, height: size.height }, keep, { width: window.innerWidth, height: window.innerHeight });
      element.style.top = `${Math.round(top)}px`;
      element.style.left = `${Math.round(left)}px`;
    };
    place();
    element.focus();
    window.addEventListener("resize", place);
    return () => { window.removeEventListener("resize", place); hidePopover(); };
  }, [popoverOpen]);
  // Pressing Details: inline where the room left under the cap holds all the findings or at least three of their lines
  // (the threshold, Agent 0's ruling), otherwise the popover. Measured at the press, from the region as drawn.
  const findingsRoom = (): number | null => {
    const owner = region.current;
    if (!capProperty || !owner) return null;
    let cap = NaN;
    for (let node: HTMLElement | null = owner; node && Number.isNaN(cap); node = node.parentElement) cap = parseFloat(node.style.getPropertyValue(capProperty));
    if (Number.isNaN(cap)) return null;
    // styles.css: max-height: min(12rem, 30vh, the measured cap).
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
    const style = getComputedStyle(owner);
    const borders = (parseFloat(style.borderTopWidth) || 0) + (parseFloat(style.borderBottomWidth) || 0);
    return Math.min(cap, 12 * rem, 0.3 * window.innerHeight) - owner.scrollHeight - borders;
  };
  const pressDetails = (event: MouseEvent<HTMLElement>) => {
    const element = details.current;
    if (popoverOpen) { event.preventDefault(); closePopover(true); return; }
    if (!element || element.open || typeof popover.current?.showPopover !== "function") return;
    const room = findingsRoom();
    if (room === null) return;
    element.open = true;
    const paragraphs = Array.from(element.querySelectorAll<HTMLElement>(":scope > p"));
    const needed = paragraphs.reduce((sum, item) => sum + item.getBoundingClientRect().height + (parseFloat(getComputedStyle(item).marginTop) || 0), 0);
    const first = paragraphs[0] ? getComputedStyle(paragraphs[0]) : null;
    const lineHeight = parseFloat(first?.lineHeight ?? "") || (parseFloat(first?.fontSize ?? "") || 13) * 1.2;
    element.open = false;
    if (room >= Math.min(needed, 3 * lineHeight)) return;
    event.preventDefault();
    setPopoverSeq(shown.seq);
  };
  const popoverKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== "Escape") return;
    // Escape here closes the findings only; it is not the place's own Escape (the cell's Cancel).
    event.preventDefault();
    event.stopPropagation();
    closePopover(true);
  };
  const close = () => {
    hidePopover();
    const target = control();
    onClose?.();
    const usable = target && target.isConnected && !(target as HTMLButtonElement).disabled ? target : fallback?.() ?? null;
    usable?.focus();
  };
  const { said, alert } = shown;
  return (
    <section className="apply-outcome" data-alert={alert ? "true" : undefined} data-testid={testId} aria-label={label} ref={region} tabIndex={-1} onKeyDown={onKeyDown}>
      <p className="apply-outcome-text" role={alert ? "alert" : "status"}>
        <span data-testid={`${testId}-line`}>{said.line}</span>
        {said.code ? <> <span className="apply-outcome-code" data-testid={`${testId}-code`}>{said.code}</span></> : null}
      </p>
      {said.details.length > 0 ? (
        <details className="apply-outcome-details" data-testid={`${testId}-details`} ref={details}>
          <summary onClick={capProperty ? pressDetails : undefined} aria-expanded={popoverOpen ? true : undefined}
            aria-controls={popoverOpen ? popoverId : undefined}>Details</summary>
          {said.details.map((paragraph, index) => <p key={index}>{paragraph}</p>)}
        </details>
      ) : null}
      {said.details.length > 0 && capProperty ? (
        <div className="apply-outcome-popover" popover="manual" id={popoverId} ref={popover} role="dialog" aria-label="Details"
          tabIndex={-1} data-testid={`${testId}-popover`} data-open={popoverOpen ? "true" : undefined} onKeyDown={popoverKeyDown}>
          {popoverOpen ? <>
            {said.details.map((paragraph, index) => <p key={index}>{paragraph}</p>)}
            <button type="button" className="apply-outcome-close" data-testid={`${testId}-popover-close`} onClick={() => closePopover(true)}>
              <X size={14} aria-hidden="true" />
              <span>Close</span>
            </button>
          </> : null}
        </div>
      ) : null}
      {onClose ? (
        <button type="button" className="apply-outcome-close" data-testid={`${testId}-close`} aria-label="Close message" onClick={close}
          onPointerDown={keepFocusOnPointer ? (event) => event.preventDefault() : undefined}>
          <X size={14} aria-hidden="true" />
          <span>Close</span>
        </button>
      ) : null}
    </section>
  );
}
