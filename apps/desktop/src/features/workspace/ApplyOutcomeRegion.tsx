import { type DependencyList, type KeyboardEvent, useLayoutEffect, useRef } from "react";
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
export function ApplyOutcomeRegion({ shown, control, fallback, onClose, testId, label = "Outcome of Apply", onKeyDown, keepFocusOnPointer = false }: {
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
  const close = () => {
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
        <details className="apply-outcome-details" data-testid={`${testId}-details`}>
          <summary>Details</summary>
          {said.details.map((paragraph, index) => <p key={index}>{paragraph}</p>)}
        </details>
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
